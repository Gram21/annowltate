use annowltate_domain::{DomainError, Result};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId};
use std::collections::HashSet;

const INHERITED: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];
const MAX_NODES: usize = 100_000;

fn bad(e: impl ToString) -> DomainError {
    DomainError::PdfInvalid(e.to_string())
}

fn load(bytes: &[u8]) -> Result<Document> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    Ok(doc)
}

/// REQ-PGE-50
fn blank_like(doc: &mut Document, model: ObjectId) -> Result<ObjectId> {
    let size = inherited(doc, model, b"MediaBox").ok_or_else(|| bad("no page size"))?;
    Ok(doc.add_object(dictionary! {
        "Type" => "Page",
        "MediaBox" => size,
        "Resources" => Dictionary::new(),
    }))
}

fn finish(mut doc: Document, keep: &[ObjectId]) -> Result<Vec<u8>> {
    let live: HashSet<ObjectId> = keep.iter().copied().collect();
    if keep.is_empty() || live.len() != keep.len() {
        return Err(DomainError::PageOutOfRange);
    }
    let dead: HashSet<ObjectId> = doc
        .objects
        .iter()
        .filter(|(id, o)| {
            !live.contains(id)
                && o.as_dict()
                    .is_ok_and(|d| d.get(b"Type").and_then(Object::as_name).ok() == Some(b"Page"))
        })
        .map(|(id, _)| *id)
        .collect();
    let annots = |pages: &HashSet<ObjectId>| -> HashSet<ObjectId> {
        pages
            .iter()
            .filter_map(|&p| doc.get_dictionary(p).ok()?.get(b"Annots").ok())
            .filter_map(|a| doc.dereference(a).ok()?.1.as_array().ok())
            .flatten()
            .filter_map(|a| a.as_reference().ok())
            .collect()
    };
    let shared = annots(&live);
    let mut gone: HashSet<ObjectId> = &annots(&dead) - &shared;
    gone.extend(&dead);
    flatten(&mut doc, keep)?;
    drop_dead_links(&mut doc, keep, &live)?;
    drop_dead_outline(&mut doc, &live)?;
    purge(&mut doc, gone, &dead);
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}

/// REQ-PGE-40, REQ-PGE-120
/// Keep the pages `order(page_count)` returns (0-based, in that order) and drop links and outline
/// entries that pointed at removed pages. An empty `order` leaves one blank page,
/// because a PDF needs at least one.
pub fn rebuild(bytes: &[u8], order: impl FnOnce(u32) -> Vec<u32>) -> Result<Vec<u8>> {
    let mut doc = load(bytes)?;
    let all: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let mut keep = order(all.len() as u32)
        .iter()
        .map(|&i| {
            all.get(i as usize)
                .copied()
                .ok_or(DomainError::PageOutOfRange)
        })
        .collect::<Result<Vec<_>>>()?;
    if keep.is_empty() {
        keep.push(blank_like(
            &mut doc,
            *all.first().ok_or(DomainError::PageOutOfRange)?,
        )?);
    }
    finish(doc, &keep)
}

/// REQ-PGE-80
/// One document per group of 0-based pages, in the order of `groups`.
pub fn split(bytes: &[u8], groups: &[Vec<u32>]) -> Result<Vec<Vec<u8>>> {
    groups
        .iter()
        .map(|g| rebuild(bytes, |_| g.clone()))
        .collect()
}

/// REQ-PGE-50, REQ-PGE-60
/// Insert pages `pages` of `other` (all pages if empty) before page `at`; `other: None` inserts one blank page.
pub fn insert(bytes: &[u8], at: u32, other: Option<(&[u8], &[u32])>) -> Result<Vec<u8>> {
    let mut doc = load(bytes)?;
    let mut keep: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let at = (at as usize).min(keep.len());
    let add = match other {
        None => {
            let model = *keep
                .get(at.min(keep.len().saturating_sub(1)))
                .ok_or(DomainError::PageOutOfRange)?;
            vec![blank_like(&mut doc, model)?]
        }
        Some((other, pages)) => {
            let mut other = load(other)?;
            other.renumber_objects_with(doc.max_id + 1);
            doc.max_id = other.max_id;
            let theirs: Vec<ObjectId> = other.get_pages().into_values().collect();
            let theirs_form = other
                .catalog()
                .ok()
                .and_then(|c| c.get(b"AcroForm").ok())
                .cloned();
            doc.objects.extend(other.objects);
            let added: Vec<ObjectId> = if pages.is_empty() {
                theirs
            } else {
                pages
                    .iter()
                    .map(|&i| {
                        theirs
                            .get(i as usize)
                            .copied()
                            .ok_or(DomainError::PageOutOfRange)
                    })
                    .collect::<Result<_>>()?
            };
            if let Some(form) = theirs_form {
                adopt_fields(&mut doc, &form, &added)?;
            }
            added
        }
    };
    keep.splice(at..at, add);
    finish(doc, &keep)
}

/// REQ-PGE-70
/// One document with the pages of all `files` in order.
pub fn merge(files: &[&[u8]]) -> Result<Vec<u8>> {
    let (first, rest) = files.split_first().ok_or(DomainError::PageOutOfRange)?;
    rest.iter()
        .try_fold(rebuild(first, |n| (0..n).collect())?, |acc, f| {
            let end = page_count(&acc)?;
            insert(&acc, end, Some((f, &[])))
        })
}

fn root_field(doc: &Document, mut id: ObjectId) -> ObjectId {
    for _ in 0..64 {
        match doc
            .get_dictionary(id)
            .ok()
            .and_then(|d| d.get(b"Parent").ok())
            .and_then(|p| p.as_reference().ok())
        {
            Some(parent) => id = parent,
            None => break,
        }
    }
    id
}

/// REQ-PGE-120
fn adopt_fields(doc: &mut Document, form: &Object, added: &[ObjectId]) -> Result<()> {
    let mut roots: Vec<ObjectId> = Vec::new();
    for &page in added {
        let Ok(annots) = doc.get_dictionary(page).and_then(|d| d.get(b"Annots")) else {
            continue;
        };
        let list = match doc.dereference(annots).map(|x| x.1) {
            Ok(Object::Array(a)) => a.clone(),
            _ => continue,
        };
        for a in list {
            let Ok(id) = a.as_reference() else { continue };
            let is_widget = doc
                .get_dictionary(id)
                .and_then(|d| d.get(b"Subtype"))
                .and_then(Object::as_name)
                .is_ok_and(|n| n == b"Widget");
            let root = root_field(doc, id);
            if is_widget && !roots.contains(&root) {
                roots.push(root);
            }
        }
    }
    if roots.is_empty() {
        return Ok(());
    }
    let base = match doc.catalog().map_err(bad)?.get(b"AcroForm") {
        Ok(Object::Reference(id)) => *id,
        Ok(Object::Dictionary(d)) => {
            let d = d.clone();
            doc.add_object(d)
        }
        _ => {
            let mut d = match doc.dereference(form).map(|x| x.1) {
                Ok(Object::Dictionary(d)) => d.clone(),
                _ => Dictionary::new(),
            };
            d.remove(b"Fields");
            doc.add_object(d)
        }
    };
    doc.catalog_mut()
        .map_err(bad)?
        .set("AcroForm", Object::Reference(base));
    let held = doc
        .get_dictionary(base)
        .map_err(bad)?
        .get(b"Fields")
        .ok()
        .and_then(|f| f.as_reference().ok());
    let mut fields = match held {
        Some(id) => doc
            .get_object(id)
            .map_err(bad)?
            .as_array()
            .map_err(bad)?
            .clone(),
        None => doc
            .get_dictionary(base)
            .map_err(bad)?
            .get(b"Fields")
            .and_then(Object::as_array)
            .cloned()
            .unwrap_or_default(),
    };
    for r in roots {
        if !fields.contains(&Object::Reference(r)) {
            fields.push(Object::Reference(r));
        }
    }
    match held {
        Some(id) => *doc.get_object_mut(id).map_err(bad)? = Object::Array(fields),
        None => {
            doc.get_dictionary_mut(base)
                .map_err(bad)?
                .set("Fields", Object::Array(fields));
        }
    }
    Ok(())
}

pub fn page_count(bytes: &[u8]) -> Result<u32> {
    Ok(load(bytes)?.get_pages().len() as u32)
}

/// REQ-PGE-20
/// Page order after moving `pages` so that they start at slot `to` among the pages that stay.
pub fn moved_order(count: u32, pages: &[u32], to: u32) -> Vec<u32> {
    let moving: Vec<u32> = (0..count).filter(|p| pages.contains(p)).collect();
    let mut rest: Vec<u32> = (0..count).filter(|p| !pages.contains(p)).collect();
    let at = (to as usize).min(rest.len());
    rest.splice(at..at, moving);
    rest
}

fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut cur = page;
    for _ in 0..64 {
        let d = doc.get_dictionary(cur).ok()?;
        if let Ok(v) = d.get(key) {
            return Some(v.clone());
        }
        cur = d.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

fn flatten(doc: &mut Document, keep: &[ObjectId]) -> Result<()> {
    let root = doc
        .catalog()
        .map_err(bad)?
        .get(b"Pages")
        .and_then(Object::as_reference)
        .map_err(bad)?;
    for &page in keep {
        let missing: Vec<(&[u8], Object)> = INHERITED
            .iter()
            .filter(|k| doc.get_dictionary(page).is_ok_and(|d| !d.has(k)))
            .filter_map(|k| Some((*k, inherited(doc, page, k)?)))
            .collect();
        let d = doc.get_dictionary_mut(page).map_err(bad)?;
        for (k, v) in missing {
            d.set(k, v);
        }
        d.set("Parent", Object::Reference(root));
    }
    let d = doc.get_dictionary_mut(root).map_err(bad)?;
    d.set(
        "Kids",
        Object::Array(keep.iter().map(|&p| Object::Reference(p)).collect()),
    );
    d.set("Count", Object::Integer(keep.len() as i64));
    Ok(())
}

fn named(doc: &Document, name: &[u8]) -> Option<Object> {
    let cat = doc.catalog().ok()?;
    if let Some(d) = cat
        .get(b"Dests")
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_dict().ok())
    {
        if let Ok(v) = d.get(name) {
            return doc.dereference(v).ok().map(|(_, o)| o.clone());
        }
    }
    let tree = cat
        .get(b"Names")
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_dict().ok())?
        .get(b"Dests")
        .ok()?;
    name_tree(doc, tree, name, 0)
}

fn name_tree(doc: &Document, node: &Object, name: &[u8], depth: usize) -> Option<Object> {
    let d = doc.dereference(node).ok()?.1.as_dict().ok()?;
    if let Ok(Object::Array(pairs)) = d
        .get(b"Names")
        .and_then(|o| doc.dereference(o).map(|x| x.1))
    {
        for kv in pairs.chunks(2) {
            if let [Object::String(k, _), v] = kv {
                if k == name {
                    return doc.dereference(v).ok().map(|(_, o)| o.clone());
                }
            }
        }
    }
    if depth < 32 {
        if let Ok(Object::Array(kids)) =
            d.get(b"Kids").and_then(|o| doc.dereference(o).map(|x| x.1))
        {
            return kids.iter().find_map(|k| name_tree(doc, k, name, depth + 1));
        }
    }
    None
}

fn target(doc: &Document, dest: &Object) -> Option<ObjectId> {
    match doc.dereference(dest).ok()?.1 {
        Object::Array(a) => a.first()?.as_reference().ok(),
        Object::Dictionary(d) => match doc.dereference(d.get(b"D").ok()?).ok()?.1 {
            Object::Array(a) => a.first()?.as_reference().ok(),
            _ => None,
        },
        Object::Name(n) | Object::String(n, _) => match named(doc, n)? {
            Object::Array(a) => a.first()?.as_reference().ok(),
            Object::Dictionary(d) => match doc.dereference(d.get(b"D").ok()?).ok()?.1 {
                Object::Array(a) => a.first()?.as_reference().ok(),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

fn item_target(doc: &Document, d: &Dictionary) -> Option<ObjectId> {
    if let Ok(dest) = d.get(b"Dest") {
        return target(doc, dest);
    }
    let action = doc.dereference(d.get(b"A").ok()?).ok()?.1.as_dict().ok()?;
    (action.get(b"S").ok()?.as_name().ok()? == b"GoTo")
        .then(|| target(doc, action.get(b"D").ok()?))?
}

fn dead(doc: &Document, d: &Dictionary, live: &HashSet<ObjectId>) -> bool {
    item_target(doc, d).is_some_and(|t| !live.contains(&t))
}

/// REQ-PGE-130
fn drop_dead_links(doc: &mut Document, keep: &[ObjectId], live: &HashSet<ObjectId>) -> Result<()> {
    for &page in keep {
        let Ok(annots) = doc.get_dictionary(page).and_then(|d| d.get(b"Annots")) else {
            continue;
        };
        let (holder, list) = match annots {
            Object::Reference(id) => (Some(*id), doc.get_object(*id).map_err(bad)?),
            other => (None, other),
        };
        let Object::Array(list) = list else { continue };
        let kept: Vec<Object> = list
            .iter()
            .filter(|a| {
                let Some(d) = doc.dereference(a).ok().and_then(|(_, o)| o.as_dict().ok()) else {
                    return true;
                };
                let is_link = d
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|n| n == b"Link");
                !(is_link && dead(doc, d, live))
            })
            .cloned()
            .collect();
        if kept.len() == list.len() {
            continue;
        }
        match holder {
            Some(id) => *doc.get_object_mut(id).map_err(bad)? = Object::Array(kept),
            None => doc
                .get_dictionary_mut(page)
                .map_err(bad)?
                .set("Annots", Object::Array(kept)),
        }
    }
    Ok(())
}

fn siblings(
    doc: &Document,
    first: Option<ObjectId>,
    seen: &mut HashSet<ObjectId>,
) -> Vec<ObjectId> {
    let mut out = Vec::new();
    let mut cur = first;
    while let Some(id) = cur {
        if !seen.insert(id) || seen.len() > MAX_NODES {
            break;
        }
        out.push(id);
        cur = doc
            .get_dictionary(id)
            .ok()
            .and_then(|d| d.get(b"Next").ok())
            .and_then(|o| o.as_reference().ok());
    }
    out
}

fn first_child(doc: &Document, id: ObjectId) -> Option<ObjectId> {
    doc.get_dictionary(id)
        .ok()?
        .get(b"First")
        .ok()?
        .as_reference()
        .ok()
}

fn prune(
    doc: &mut Document,
    parent: ObjectId,
    live: &HashSet<ObjectId>,
    seen: &mut HashSet<ObjectId>,
) -> Result<i64> {
    let items = siblings(doc, first_child(doc, parent), seen);
    let mut kept: Vec<(ObjectId, i64)> = Vec::new();
    for id in items {
        let below = prune(doc, id, live, seen)?;
        let gone = doc
            .get_dictionary(id)
            .map_err(bad)
            .map(|d| dead(doc, d, live))?;
        if gone && below == 0 {
            continue;
        }
        if gone {
            let d = doc.get_dictionary_mut(id).map_err(bad)?;
            d.remove(b"Dest");
            d.remove(b"A");
        }
        kept.push((id, below));
    }
    for (n, &(id, _)) in kept.iter().enumerate() {
        let d = doc.get_dictionary_mut(id).map_err(bad)?;
        d.set("Parent", Object::Reference(parent));
        match n.checked_sub(1) {
            Some(p) => d.set("Prev", Object::Reference(kept[p].0)),
            None => {
                d.remove(b"Prev");
            }
        }
        match kept.get(n + 1) {
            Some(&(next, _)) => d.set("Next", Object::Reference(next)),
            None => {
                d.remove(b"Next");
            }
        }
    }
    let total: i64 = kept.iter().map(|&(_, below)| 1 + below).sum();
    let closed = doc
        .get_dictionary(parent)
        .ok()
        .and_then(|d| d.get(b"Count").ok())
        .and_then(|c| c.as_i64().ok())
        .is_some_and(|c| c < 0);
    let d = doc.get_dictionary_mut(parent).map_err(bad)?;
    if let (Some(&(first, _)), Some(&(last, _))) = (kept.first(), kept.last()) {
        d.set("First", Object::Reference(first));
        d.set("Last", Object::Reference(last));
        d.set(
            "Count",
            Object::Integer(if closed { -total } else { total }),
        );
    } else {
        d.remove(b"First");
        d.remove(b"Last");
        d.remove(b"Count");
    }
    Ok(total)
}

/// REQ-PGE-130
fn drop_dead_outline(doc: &mut Document, live: &HashSet<ObjectId>) -> Result<()> {
    let Some(root) = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"Outlines").ok())
        .and_then(|o| o.as_reference().ok())
    else {
        return Ok(());
    };
    if prune(doc, root, live, &mut HashSet::new())? == 0 {
        doc.catalog_mut().map_err(bad)?.remove(b"Outlines");
    }
    Ok(())
}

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
            *pairs = pairs
                .chunks(2)
                .filter(|kv| !kv.get(1).is_some_and(|v| doomed(v, gone, pages)))
                .flatten()
                .cloned()
                .collect();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn form_pdf(field: &str) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let widget = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx",
            "T" => Object::string_literal(field), "V" => Object::string_literal("v"),
            "Rect" => vec![0.into(), 0.into(), 50.into(), 20.into()],
        });
        let note = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Text",
            "Contents" => Object::string_literal(format!("note-{field}")),
            "Rect" => vec![0.into(), 0.into(), 10.into(), 10.into()],
        });
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
            "Annots" => vec![widget.into(), note.into()],
        });
        doc.objects.insert(
            pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
            }),
        );
        let form = doc.add_object(dictionary! { "Fields" => vec![widget.into()] });
        let root = doc.add_object(dictionary! {
            "Type" => "Catalog", "Pages" => pages, "AcroForm" => form,
        });
        doc.trailer.set("Root", root);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn plain_pdf() -> Vec<u8> {
        let mut doc = Document::load_mem(&form_pdf("x")).unwrap();
        doc.catalog_mut().unwrap().remove(b"AcroForm");
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn field_names(bytes: &[u8]) -> Vec<String> {
        let doc = Document::load_mem(bytes).unwrap();
        let form = doc.catalog().unwrap().get(b"AcroForm").unwrap();
        let form = doc.dereference(form).unwrap().1.as_dict().unwrap();
        let fields = doc.dereference(form.get(b"Fields").unwrap()).unwrap().1;
        fields
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let d = doc.dereference(f).unwrap().1.as_dict().unwrap();
                String::from_utf8_lossy(d.get(b"T").unwrap().as_str().unwrap()).into_owned()
            })
            .collect()
    }

    fn notes(bytes: &[u8]) -> Vec<String> {
        let doc = Document::load_mem(bytes).unwrap();
        doc.get_pages()
            .values()
            .flat_map(|&p| doc.get_page_annotations(p).unwrap())
            .filter_map(|a| {
                let s = a.get(b"Contents").ok()?.as_str().ok()?;
                Some(String::from_utf8_lossy(s).into_owned())
            })
            .collect()
    }

    /// REQ-PGE-120: pages inserted into a document with an AcroForm add their fields to it and keep their annotations.
    #[test]
    fn insert_adds_fields_of_the_inserted_pages_to_an_existing_acroform() {
        let out = insert(&form_pdf("a"), 1, Some((&form_pdf("b"), &[]))).unwrap();
        assert_eq!(page_count(&out).unwrap(), 2);
        assert_eq!(field_names(&out), ["a", "b"]);
        assert_eq!(notes(&out), ["note-a", "note-b"]);
    }

    /// REQ-PGE-120: a document without an AcroForm gets the form of the inserted pages.
    #[test]
    fn insert_creates_the_acroform_when_the_target_has_none() {
        let out = insert(&plain_pdf(), 0, Some((&form_pdf("b"), &[]))).unwrap();
        assert_eq!(field_names(&out), ["b"]);
    }

    /// REQ-PGE-120: moving and splitting pages keep fields and annotations.
    #[test]
    fn move_and_split_keep_fields_and_annotations() {
        let two = insert(&form_pdf("a"), 1, Some((&form_pdf("b"), &[]))).unwrap();
        let moved = rebuild(&two, |n| moved_order(n, &[1], 0)).unwrap();
        assert_eq!(field_names(&moved).len(), 2);
        assert_eq!(notes(&moved), ["note-b", "note-a"]);
        let parts = split(&two, &[vec![1]]).unwrap();
        assert_eq!(notes(&parts[0]), ["note-b"]);
        assert_eq!(field_names(&parts[0]), ["b"]);
    }

    fn has(bytes: &[u8], needle: &str) -> bool {
        bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
    }

    /// REQ-PGE-80, REQ-PGE-40: an extracted part keeps no field, destination, structure element or annotation
    /// of the dropped pages, and keeps those of its own pages.
    #[test]
    fn split_leaves_no_content_of_dropped_pages() {
        let mut doc =
            Document::load_mem(&insert(&form_pdf("a"), 1, Some((&form_pdf("b"), &[]))).unwrap())
                .unwrap();
        let [a, b] = [1, 2].map(|n| doc.get_pages()[&n]);
        let content = doc.add_object(lopdf::Stream::new(dictionary! {}, b"(page-a) Tj".to_vec()));
        doc.get_dictionary_mut(a).unwrap().set("Contents", content);
        let elem = |doc: &mut Document, page: ObjectId, text: &str| {
            doc.add_object(dictionary! {
                "Type" => "StructElem", "S" => "P", "Pg" => page, "K" => 0,
                "ActualText" => Object::string_literal(text),
            })
        };
        let (ea, eb) = (elem(&mut doc, a, "tag-a"), elem(&mut doc, b, "tag-b"));
        let tree = doc.add_object(dictionary! {
            "Type" => "StructTreeRoot", "K" => vec![ea.into(), eb.into()],
            "ParentTree" => dictionary! { "Nums" => vec![0.into(), vec![ea.into()].into(), 1.into(), vec![eb.into()].into()] },
        });
        let fit = |p: ObjectId| Object::Array(vec![p.into(), "Fit".into()]);
        let cat = doc.catalog_mut().unwrap();
        cat.set("StructTreeRoot", tree);
        cat.set(
            "Dests",
            dictionary! { "dest-a" => fit(a), "dest-b" => fit(b) },
        );
        cat.set(
            "Names",
            dictionary! { "Dests" => dictionary! { "Names" => vec![
                Object::string_literal("name-a"), fit(a), Object::string_literal("name-b"), fit(b),
            ] } },
        );
        let mut src = Vec::new();
        doc.save_to(&mut src).unwrap();
        for needle in ["note-a", "tag-a", "dest-a", "name-a", "page-a"] {
            assert!(has(&src, needle), "fixture must contain {needle}");
        }
        let part = &split(&src, &[vec![1]]).unwrap()[0];
        for needle in ["note-a", "tag-a", "dest-a", "name-a", "page-a", "(a)"] {
            assert!(!has(part, needle), "{needle}");
        }
        for needle in ["note-b", "tag-b", "dest-b", "name-b"] {
            assert!(has(part, needle), "{needle}");
        }
        assert_eq!(field_names(part), ["b"]);
    }

    /// REQ-PGE-50: inserting a blank page into a document without pages fails instead of panicking.
    #[test]
    fn blank_insert_into_a_document_without_pages_fails() {
        let mut doc = Document::load_mem(&plain_pdf()).unwrap();
        let pages = doc
            .catalog()
            .unwrap()
            .get(b"Pages")
            .unwrap()
            .as_reference()
            .unwrap();
        let tree = doc.get_dictionary_mut(pages).unwrap();
        tree.set("Kids", Vec::<Object>::new());
        tree.set("Count", 0);
        let mut empty = Vec::new();
        doc.save_to(&mut empty).unwrap();
        assert!(matches!(
            insert(&empty, 0, None),
            Err(DomainError::PageOutOfRange)
        ));
    }

    /// REQ-PGE-70: merge creates one document with the pages of all files in order.
    #[test]
    fn merge_joins_files_in_order_with_their_fields() {
        let (a, b, c) = (form_pdf("a"), form_pdf("b"), form_pdf("c"));
        let out = merge(&[&a, &b, &c]).unwrap();
        assert_eq!(page_count(&out).unwrap(), 3);
        assert_eq!(notes(&out), ["note-a", "note-b", "note-c"]);
        assert_eq!(field_names(&out), ["a", "b", "c"]);
        assert_eq!(page_count(&merge(&[&a]).unwrap()).unwrap(), 1);
        assert!(merge(&[]).is_err());
    }

    fn fit(page: ObjectId) -> Object {
        Object::Array(vec![page.into(), "Fit".into()])
    }

    fn save(mut doc: Document) -> Vec<u8> {
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn two_pages() -> Document {
        Document::load_mem(&insert(&form_pdf("a"), 1, Some((&form_pdf("b"), &[]))).unwrap())
            .unwrap()
    }

    fn annot(text: &str, subtype: &str, key: &str, value: Object) -> Dictionary {
        let mut d = dictionary! {
            "Type" => "Annot", "Subtype" => subtype, "Contents" => Object::string_literal(text),
        };
        d.set(key, value);
        d
    }

    fn annotate(doc: &mut Document, page: ObjectId, annot: Dictionary) {
        let id = doc.add_object(annot);
        let mut list = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        list.push(id.into());
        doc.get_dictionary_mut(page).unwrap().set("Annots", list);
    }

    fn name_leaf(doc: &mut Document, depth: usize, name: &str, page: ObjectId) -> ObjectId {
        let mut node = doc.add_object(dictionary! {
            "Names" => vec![Object::string_literal(name), fit(page)],
        });
        for _ in 1..depth {
            node = doc.add_object(dictionary! { "Kids" => vec![node.into()] });
        }
        node
    }

    fn named_pair() -> (Document, ObjectId, ObjectId, ObjectId) {
        let mut doc = two_pages();
        let [a, b] = [1, 2].map(|n| doc.get_pages()[&n]);
        let leaf = doc.add_object(dictionary! {
            "Names" => vec![
                Object::string_literal("name-a"), fit(a),
                Object::string_literal("name-b"), fit(b),
            ],
        });
        let mid = doc.add_object(dictionary! { "Kids" => vec![leaf.into()] });
        let tree = doc.add_object(dictionary! { "Kids" => vec![mid.into()] });
        let dests = dictionary! {
            "dest-a" => fit(a),
            "dest-b" => fit(b),
            "dict-a" => Object::Dictionary(dictionary! { "D" => fit(a) }),
        };
        let cat = doc.catalog_mut().unwrap();
        cat.set("Dests", Object::Dictionary(dests));
        cat.set("Names", Object::Dictionary(dictionary! { "Dests" => tree }));
        (doc, a, b, tree)
    }

    /// REQ-PGE-130: links to removed pages go in every destination form, the others stay.
    #[test]
    fn links_to_removed_pages_are_dropped_in_every_destination_form() {
        let (mut doc, a, b, _) = named_pair();
        let goto =
            |page: ObjectId| Object::Dictionary(dictionary! { "S" => "GoTo", "D" => fit(page) });
        let uri = Object::Dictionary(dictionary! { "S" => "URI", "D" => fit(a) });
        for link in [
            annot("kept-array", "Link", "Dest", fit(b)),
            annot(
                "kept-name",
                "Link",
                "Dest",
                Object::Name(b"name-b".to_vec()),
            ),
            annot(
                "kept-dests",
                "Link",
                "Dest",
                Object::Name(b"dest-b".to_vec()),
            ),
            annot(
                "kept-unknown",
                "Link",
                "Dest",
                Object::Name(b"missing".to_vec()),
            ),
            annot("kept-uri", "Link", "A", uri),
            annot("kept-text", "Text", "Dest", fit(a)),
            annot("gone-array", "Link", "Dest", fit(a)),
            annot(
                "gone-dict",
                "Link",
                "Dest",
                Object::Dictionary(dictionary! { "D" => fit(a) }),
            ),
            annot(
                "gone-name",
                "Link",
                "Dest",
                Object::Name(b"name-a".to_vec()),
            ),
            annot(
                "gone-string",
                "Link",
                "Dest",
                Object::string_literal("name-a"),
            ),
            annot(
                "gone-dests",
                "Link",
                "Dest",
                Object::Name(b"dest-a".to_vec()),
            ),
            annot(
                "gone-dict-named",
                "Link",
                "Dest",
                Object::Name(b"dict-a".to_vec()),
            ),
            annot("gone-goto", "Link", "A", goto(a)),
        ] {
            annotate(&mut doc, b, link);
        }
        let part = split(&save(doc), &[vec![1]]).unwrap().remove(0);
        assert_eq!(
            notes(&part),
            [
                "note-b",
                "kept-array",
                "kept-name",
                "kept-dests",
                "kept-unknown",
                "kept-uri",
                "kept-text",
            ]
        );
    }

    /// REQ-PGE-130: name lookup reaches name-tree nodes up to a fixed depth and no deeper.
    #[test]
    fn named_destinations_below_the_search_depth_are_not_found() {
        let (mut doc, a, b, tree) = named_pair();
        let shallow = name_leaf(&mut doc, 32, "shallow", a);
        let deep = name_leaf(&mut doc, 33, "deep", a);
        doc.get_dictionary_mut(tree)
            .unwrap()
            .set("Kids", vec![shallow.into(), deep.into()]);
        annotate(
            &mut doc,
            b,
            annot(
                "shallow-link",
                "Link",
                "Dest",
                Object::Name(b"shallow".to_vec()),
            ),
        );
        annotate(
            &mut doc,
            b,
            annot("deep-link", "Link", "Dest", Object::Name(b"deep".to_vec())),
        );
        let part = split(&save(doc), &[vec![1]]).unwrap().remove(0);
        assert_eq!(notes(&part), ["note-b", "deep-link"]);
    }

    fn with_need_appearances(bytes: &[u8], inline: bool) -> Vec<u8> {
        let mut doc = Document::load_mem(bytes).unwrap();
        let form = doc
            .catalog()
            .unwrap()
            .get(b"AcroForm")
            .unwrap()
            .as_reference()
            .unwrap();
        let mut d = doc.get_dictionary(form).unwrap().clone();
        d.set("NeedAppearances", Object::Boolean(true));
        if inline {
            doc.catalog_mut()
                .unwrap()
                .set("AcroForm", Object::Dictionary(d));
        } else {
            doc.objects.insert(form, Object::Dictionary(d));
        }
        save(doc)
    }

    fn needs_appearances(bytes: &[u8]) -> bool {
        let doc = Document::load_mem(bytes).unwrap();
        let form = doc.catalog().unwrap().get(b"AcroForm").unwrap();
        let form = doc.dereference(form).unwrap().1.as_dict().unwrap();
        matches!(form.get(b"NeedAppearances"), Ok(Object::Boolean(true)))
    }

    /// REQ-PGE-120: a document whose form is a direct dictionary keeps its fields and settings on insert.
    #[test]
    fn insert_keeps_fields_and_settings_of_a_direct_acroform() {
        let target = with_need_appearances(&form_pdf("a"), true);
        let out = insert(&target, 1, Some((&form_pdf("b"), &[]))).unwrap();
        assert_eq!(field_names(&out), ["a", "b"]);
        assert!(needs_appearances(&out));
    }

    /// REQ-PGE-120: a document without a form gets the settings of the inserted form too.
    #[test]
    fn insert_creates_the_acroform_with_the_settings_of_the_inserted_form() {
        let other = with_need_appearances(&form_pdf("b"), false);
        let out = insert(&plain_pdf(), 0, Some((&other, &[]))).unwrap();
        assert_eq!(field_names(&out), ["b"]);
        assert!(needs_appearances(&out));
    }

    /// REQ-PGE-120: a kept page without its own MediaBox keeps the one it inherits from the page tree.
    #[test]
    fn kept_pages_keep_attributes_they_inherit_from_the_page_tree() {
        let mut doc = Document::load_mem(&form_pdf("a")).unwrap();
        let page = doc.get_pages()[&1];
        let tree = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Parent")
            .unwrap()
            .as_reference()
            .unwrap();
        doc.get_dictionary_mut(page).unwrap().remove(b"MediaBox");
        doc.get_dictionary_mut(tree).unwrap().set(
            "MediaBox",
            Object::Array(vec![0.into(), 0.into(), 300.into(), 400.into()]),
        );
        let out = Document::load_mem(&rebuild(&save(doc), |_| vec![0]).unwrap()).unwrap();
        let media = out
            .get_dictionary(out.get_pages()[&1])
            .unwrap()
            .get(b"MediaBox")
            .unwrap();
        assert_eq!(
            media,
            &Object::Array(vec![0.into(), 0.into(), 300.into(), 400.into()])
        );
    }

    fn outline_root(doc: &mut Document) -> ObjectId {
        let root = doc.add_object(dictionary! { "Type" => "Outlines" });
        doc.catalog_mut().unwrap().set("Outlines", root);
        root
    }

    fn item(doc: &mut Document, page: ObjectId, count: Option<i64>) -> ObjectId {
        let mut d = dictionary! { "Title" => Object::string_literal("t"), "Dest" => fit(page) };
        if let Some(c) = count {
            d.set("Count", c);
        }
        doc.add_object(d)
    }

    fn chain(doc: &mut Document, parent: ObjectId, items: &[ObjectId]) {
        for pair in items.windows(2) {
            doc.get_dictionary_mut(pair[0])
                .unwrap()
                .set("Next", pair[1]);
        }
        doc.get_dictionary_mut(parent)
            .unwrap()
            .set("First", items[0]);
    }

    fn reference(doc: &Document, id: ObjectId, key: &str) -> Option<ObjectId> {
        doc.get_dictionary(id)
            .unwrap()
            .get(key.as_bytes())
            .ok()?
            .as_reference()
            .ok()
    }

    fn count(doc: &Document, id: ObjectId) -> i64 {
        doc.get_dictionary(id)
            .unwrap()
            .get(b"Count")
            .unwrap()
            .as_i64()
            .unwrap()
    }

    /// REQ-PGE-130: outline entries to removed pages go and the live entries are relinked around them.
    #[test]
    fn outline_drops_dead_entries_and_relinks_the_live_ones() {
        let mut doc = two_pages();
        let [a, b] = [1, 2].map(|n| doc.get_pages()[&n]);
        let root = outline_root(&mut doc);
        let x = item(&mut doc, b, None);
        let y = item(&mut doc, a, None);
        let z = item(&mut doc, b, None);
        chain(&mut doc, root, &[x, y, z]);
        drop_dead_outline(&mut doc, &HashSet::from([b])).unwrap();
        assert_eq!(reference(&doc, root, "First"), Some(x));
        assert_eq!(reference(&doc, root, "Last"), Some(z));
        assert_eq!(reference(&doc, x, "Next"), Some(z));
        assert_eq!(reference(&doc, z, "Prev"), Some(x));
        assert_eq!(reference(&doc, x, "Prev"), None);
        assert_eq!(reference(&doc, z, "Next"), None);
        assert_eq!(reference(&doc, z, "Parent"), Some(root));
        assert_eq!(count(&doc, root), 2);
        assert!(doc.catalog().unwrap().has(b"Outlines"));
    }

    /// REQ-PGE-130: a dead outline entry with live children stays, without its destination.
    #[test]
    fn outline_keeps_dead_parents_that_have_live_children() {
        let mut doc = two_pages();
        let [a, b] = [1, 2].map(|n| doc.get_pages()[&n]);
        let root = outline_root(&mut doc);
        let p = item(&mut doc, a, None);
        let q = item(&mut doc, b, None);
        let r = item(&mut doc, a, None);
        let k = item(&mut doc, b, None);
        let c1 = item(&mut doc, a, None);
        let c2 = item(&mut doc, b, None);
        chain(&mut doc, p, &[k]);
        chain(&mut doc, q, &[c1, c2]);
        chain(&mut doc, root, &[p, q, r]);
        drop_dead_outline(&mut doc, &HashSet::from([b])).unwrap();
        assert_eq!(reference(&doc, root, "First"), Some(p));
        assert_eq!(reference(&doc, root, "Last"), Some(q));
        assert_eq!(reference(&doc, p, "Next"), Some(q));
        assert_eq!(reference(&doc, p, "First"), Some(k));
        assert_eq!(reference(&doc, q, "First"), Some(c2));
        assert!(doc.get_dictionary(p).unwrap().get(b"Dest").is_err());
        assert_eq!(
            (count(&doc, p), count(&doc, q), count(&doc, root)),
            (1, 1, 4)
        );
    }

    /// REQ-PGE-130: an outline entry closed in the file keeps a negative count, an open one a positive count.
    #[test]
    fn outline_keeps_closed_entries_closed() {
        let mut doc = two_pages();
        let b = doc.get_pages()[&2];
        let root = outline_root(&mut doc);
        let s = item(&mut doc, b, Some(-1));
        let u = item(&mut doc, b, Some(0));
        let t = item(&mut doc, b, None);
        let v = item(&mut doc, b, None);
        chain(&mut doc, s, &[t]);
        chain(&mut doc, u, &[v]);
        chain(&mut doc, root, &[s, u]);
        drop_dead_outline(&mut doc, &HashSet::from([b])).unwrap();
        assert_eq!(
            (count(&doc, s), count(&doc, u), count(&doc, root)),
            (-1, 1, 4)
        );
    }

    /// REQ-PGE-130: an outline without any live entry is removed from the catalog.
    #[test]
    fn outline_without_live_entries_is_removed() {
        let mut doc = two_pages();
        let [a, b] = [1, 2].map(|n| doc.get_pages()[&n]);
        let root = outline_root(&mut doc);
        let x = item(&mut doc, a, None);
        chain(&mut doc, root, &[x]);
        drop_dead_outline(&mut doc, &HashSet::from([b])).unwrap();
        assert!(!doc.catalog().unwrap().has(b"Outlines"));
    }

    /// REQ-PGE-130: a sibling walk stops after MAX_NODES entries, so a longer outline keeps only that many.
    #[test]
    fn outline_sibling_walk_stops_at_the_node_limit() {
        let mut doc = Document::with_version("1.5");
        let root = doc.add_object(dictionary! { "Type" => "Outlines" });
        let items: Vec<ObjectId> = (0..=MAX_NODES)
            .map(|_| doc.add_object(dictionary! {}))
            .collect();
        chain(&mut doc, root, &items);
        let kept = prune(&mut doc, root, &HashSet::new(), &mut HashSet::new()).unwrap();
        assert_eq!(kept, MAX_NODES as i64);
    }
}
