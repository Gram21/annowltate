use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::HashSet;

/// REQ-PGE-40, REQ-PGE-80, REQ-PGE-270
/// Deletes the objects in `gone` and everything that belongs to them, and removes every reference to them.
/// An object belongs to a deleted one through `/Parent` (popups, widgets), `/IRT` (replies), `/Obj`
/// (structure references), `/Pg` (structure elements without kept children), `/P` to a page in `pages`,
/// a destination to a page in `pages`, or `/Kids` that are all deleted (fields).
pub(crate) fn purge(doc: &mut Document, mut gone: HashSet<ObjectId>, pages: &HashSet<ObjectId>) {
    loop {
        let more: Vec<ObjectId> = doc
            .objects
            .iter()
            .filter(|(id, o)| !gone.contains(id) && doomed(o, &gone, pages))
            .map(|(id, _)| *id)
            .collect();
        if more.is_empty() {
            break;
        }
        gone.extend(more);
    }
    doc.objects.retain(|id, _| !gone.contains(id));
    for o in doc.objects.values_mut() {
        scrub(o, &gone, pages);
    }
}

fn is_gone(o: &Object, gone: &HashSet<ObjectId>) -> bool {
    o.as_reference().is_ok_and(|r| gone.contains(&r))
}

fn doomed(o: &Object, gone: &HashSet<ObjectId>, pages: &HashSet<ObjectId>) -> bool {
    let d = match o {
        Object::Reference(r) => return gone.contains(r),
        Object::Array(a) => {
            return matches!(a.as_slice(), [Object::Reference(p), Object::Name(_), ..] if pages.contains(p))
        }
        Object::Dictionary(d) => d,
        Object::Stream(s) => &s.dict,
        _ => return false,
    };
    let at = |k: &[u8]| d.get(k).ok();
    fn kept_kid(o: &Object, gone: &HashSet<ObjectId>) -> bool {
        match o {
            Object::Reference(r) => !gone.contains(r),
            Object::Dictionary(d) => d
                .get(b"Pg")
                .and_then(Object::as_reference)
                .is_ok_and(|p| !gone.contains(&p)),
            Object::Array(a) => a.iter().any(|k| kept_kid(k, gone)),
            _ => false,
        }
    }
    [&b"Parent"[..], b"IRT", b"Obj"]
        .iter()
        .any(|k| at(k).is_some_and(|o| is_gone(o, gone)))
        || at(b"Pg").is_some_and(|o| is_gone(o, gone))
            && !at(b"K").is_some_and(|k| kept_kid(k, gone))
        || at(b"P")
            .and_then(|o| o.as_reference().ok())
            .is_some_and(|p| pages.contains(&p))
        || at(b"D").is_some_and(|o| doomed(o, gone, pages))
        || matches!(at(b"Kids"), Some(Object::Array(k)) if !k.is_empty() && k.iter().all(|o| is_gone(o, gone)))
}

fn scrub(o: &mut Object, gone: &HashSet<ObjectId>, pages: &HashSet<ObjectId>) {
    match o {
        Object::Array(a) => {
            a.retain(|i| !doomed(i, gone, pages));
            a.iter_mut().for_each(|i| scrub(i, gone, pages));
        }
        Object::Dictionary(d) => scrub_dict(d, gone, pages),
        Object::Stream(s) => scrub_dict(&mut s.dict, gone, pages),
        _ => {}
    }
}

fn scrub_dict(d: &mut Dictionary, gone: &HashSet<ObjectId>, pages: &HashSet<ObjectId>) {
    for key in [&b"Names"[..], b"Nums"] {
        if let Ok(Object::Array(pairs)) = d.get_mut(key) {
            if pairs
                .chunks(2)
                .any(|kv| kv.get(1).is_some_and(|v| doomed(v, gone, pages)))
            {
                *pairs = pairs
                    .chunks(2)
                    .filter(|kv| !kv.get(1).is_some_and(|v| doomed(v, gone, pages)))
                    .flatten()
                    .cloned()
                    .collect();
            }
            // ParentTree arrays are indexed by MCID, so a deleted element becomes null to keep the others in place.
            for v in pairs.iter_mut() {
                if let Object::Array(items) = v {
                    for i in items.iter_mut().filter(|i| doomed(i, gone, pages)) {
                        *i = Object::Null;
                    }
                }
            }
        }
    }
    let dead: Vec<Vec<u8>> = d
        .iter()
        .filter(|(_, v)| doomed(v, gone, pages))
        .map(|(k, _)| k.clone())
        .collect();
    for k in dead {
        d.remove(&k);
    }
    d.iter_mut().for_each(|(_, v)| scrub(v, gone, pages));
}
