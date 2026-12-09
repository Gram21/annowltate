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
    flatten(&mut doc, keep)?;
    drop_dead_links(&mut doc, keep, &live)?;
    drop_dead_outline(&mut doc, &live)?;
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
            let model = keep[at.min(keep.len() - 1)];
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
        assert!(field_names(&parts[0]).contains(&"b".to_string()));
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
}
