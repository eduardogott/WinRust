//! Pages of several files in one document.
use super::{Sheet, annot, broken, photo, words};
use crate::draw::{View, draw};
use crate::mark::{Kind, Mark};
use crate::{Failure, File, Rect, Turn, text};
use hayro::hayro_interpret::TransformExt;
use hayro::kurbo::Affine;
use hayro::{RenderCache, hayro_interpret::InterpreterSettings};
use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId, dictionary};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Pixels per inch of a page that becomes a picture, because something on it was blacked out.
const BLACKED: f32 = 200.0;

fn load(file: &File) -> Result<Document, Failure> {
    let o = if file.password.is_empty() { LoadOptions::default() } else { LoadOptions::with_password(&file.password) };
    let doc = Document::load_mem_with_options(&file.bytes, o).map_err(broken)?;
    // both readers must see the same pages, or the wrong one would be taken out
    if doc.is_encrypted() || doc.get_pages().len() != file.len() {
        return Err(Failure::Broken);
    }
    Ok(doc)
}

/// What a page has from the nodes above it, which are left behind.
fn whole(doc: &Document, id: ObjectId) -> Result<Dictionary, Failure> {
    let mut d = doc.get_dictionary(id).map_err(broken)?.clone();
    let mut up = d.get(b"Parent").and_then(Object::as_reference).ok();
    for _ in 0..64 {
        let Some(node) = up.and_then(|u| doc.get_dictionary(u).ok()) else { break };
        for key in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] {
            if let (false, Ok(v)) = (d.has(key), node.get(key)) {
                d.set(key, v.clone());
            }
        }
        up = node.get(b"Parent").and_then(Object::as_reference).ok();
    }
    Ok(d)
}

fn references(o: Option<&Object>, doc: &Document) -> Vec<ObjectId> {
    let a = match o {
        Some(Object::Reference(r)) => doc.get_object(*r).ok(),
        o => o,
    };
    a.and_then(|a| a.as_array().ok()).into_iter().flatten().filter_map(|o| o.as_reference().ok()).collect()
}

/// Takes pages out with all that only they had: their notes, and the fields of forms on them.
fn forget(doc: &mut Document, pages: &[ObjectId]) {
    let mut gone: HashSet<ObjectId> = HashSet::new();
    for id in pages {
        let notes = references(doc.get_dictionary(*id).ok().and_then(|d| d.get(b"Annots").ok()), doc);
        for n in notes {
            let more = doc.get_dictionary(n).ok().and_then(|d| d.get(b"Popup").and_then(Object::as_reference).ok());
            gone.extend(more);
            gone.insert(n);
        }
        gone.insert(*id);
    }
    gone.iter().for_each(|id| _ = doc.objects.remove(id));
    // the structure for screen readers holds the text of all pages; fields whose boxes are gone hold what was typed in
    let form = doc.catalog().ok().and_then(|c| c.get(b"AcroForm").ok().cloned());
    if let Ok(c) = doc.catalog_mut() {
        for key in [&b"StructTreeRoot"[..], b"MarkInfo", b"Threads"] {
            c.remove(key);
        }
    }
    let Some(form) = form else { return };
    let (at, mut form) = match form {
        Object::Reference(r) => (Some(r), doc.get_dictionary(r).cloned().unwrap_or_default()),
        Object::Dictionary(d) => (None, d),
        _ => return,
    };
    let mut fields = references(form.get(b"Fields").ok(), doc);
    fields.retain(|f| alive(doc, *f, 0));
    form.set("Fields", fields.into_iter().map(Object::Reference).collect::<Vec<_>>());
    form.remove(b"XFA");
    match at {
        Some(r) => _ = doc.objects.insert(r, form.into()),
        None => _ = doc.catalog_mut().map(|c| c.set("AcroForm", form)),
    }
}

/// A field that still has a box on a page. Branches that have none are cut off.
fn alive(doc: &mut Document, field: ObjectId, depth: usize) -> bool {
    let Ok(d) = doc.get_dictionary(field) else { return false };
    if !d.has(b"Kids") || depth > 32 {
        return true;
    }
    let kids = references(d.get(b"Kids").ok(), doc);
    let left: Vec<Object> = kids.into_iter().filter(|k| alive(doc, *k, depth + 1)).map(Object::Reference).collect();
    let some = !left.is_empty();
    if let Ok(d) = doc.get_dictionary_mut(field) {
        d.set("Kids", left);
    }
    some
}

struct Joined { doc: Document, pages: HashMap<u64, Vec<ObjectId>>, used: HashSet<ObjectId> }

impl Joined {
    /// Brings all pages of a file in; those not used are taken out again at the end.
    fn bring(&mut self, file: &File) -> Result<(), Failure> {
        if self.pages.contains_key(&file.id) {
            return Ok(());
        }
        let mut other = load(file)?;
        other.renumber_objects_with(self.doc.max_id + 1);
        let ids: Vec<ObjectId> = other.get_pages().into_values().collect();
        self.flat(&mut other, &ids)?;
        self.doc.max_id = self.doc.max_id.max(other.max_id);
        self.doc.objects.append(&mut other.objects);
        self.pages.insert(file.id, ids);
        Ok(())
    }

    fn flat(&self, doc: &mut Document, ids: &[ObjectId]) -> Result<(), Failure> {
        let all = ids.iter().map(|id| Ok((*id, whole(doc, *id)?))).collect::<Result<Vec<_>, Failure>>()?;
        all.into_iter().for_each(|(id, d)| _ = doc.objects.insert(id, d.into()));
        Ok(())
    }

    /// The page of a sheet: the one of its file, or a copy when that is in use already.
    fn page(&mut self, s: &Sheet, tree: ObjectId) -> Result<ObjectId, Failure> {
        if s.marks.iter().any(|m| m.kind == Kind::Black) {
            return blacked(&mut self.doc, s, tree);
        }
        self.bring(&s.file)?;
        let mut id = self.pages[&s.file.id][s.page];
        let mut d = self.doc.get_dictionary(id).map_err(broken)?.clone();
        if !self.used.insert(id) {
            // notes and fields belong to one page only
            d.remove(b"Annots");
            id = self.doc.new_object_id();
        }
        let turned = d.get(b"Rotate").ok().and_then(|r| self.doc.dereference(r).ok()).and_then(|(_, r)| r.as_i64().ok()).unwrap_or(0);
        d.set("Rotate", (turned + s.turn.quarters() as i64 * 90).rem_euclid(360));
        d.set("Parent", tree);
        for key in [&b"B"[..], b"StructParents", b"Thumb"] {
            d.remove(key);
        }
        self.doc.objects.insert(id, d.into());
        let back = seen(&s.file, s.page).inverse();
        if let Some(w) = &s.words {
            words::add(&mut self.doc, id, w, back)?;
        }
        annot::add(&mut self.doc, id, &s.marks, back)?;
        Ok(id)
    }
}

/// From the page's own measure to the way it is seen.
fn seen(file: &File, page: usize) -> Affine {
    file.pdf.pages()[page].initial_transform(true).to_kurbo()
}

/// The page as a picture, so that nothing is left under the black. The words beside it can still be found.
fn blacked(doc: &mut Document, s: &Sheet, tree: ObjectId) -> Result<ObjectId, Failure> {
    let size = s.file.sizes[s.page];
    // a poster gets fewer pixels, not none
    let scale = (BLACKED / 72.0).min((40e6 / (size.0 * size.1)).sqrt()).min(60_000.0 / size.0.max(size.1));
    let view = View::whole(&s.file, s.page, Turn::default(), scale).ok_or(Failure::Broken)?;
    let image = draw(&s.file, &RenderCache::new(), &InterpreterSettings::default(), view, &s.marks).ok_or(Failure::Broken)?;
    let id = photo::image_page(doc, &image, size, s.turn, tree)?;
    let bars: Vec<Rect> = s.marks.iter().filter(|m| m.kind == Kind::Black).map(Mark::area).collect();
    let mut left = match &s.words {
        Some(w) => (**w).clone(),
        None => words::of_text(&text::read(&s.file, s.page)),
    };
    left.retain(|w| !bars.iter().any(|b| b.x0 < w.at.x1 && w.at.x0 < b.x1 && b.y0 < w.at.y1 && w.at.y0 < b.y1));
    words::add(doc, id, &left, Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, size.1 as f64]))?;
    Ok(id)
}

pub fn build(main: &Arc<File>, sheets: &[Sheet]) -> Result<Document, Failure> {
    let mut doc = load(main)?;
    let ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let as_was = sheets.len() == main.len() && sheets.iter().enumerate().all(|(i, s)| s.file.id == main.id && s.page == i && !s.marks.iter().any(|m| m.kind == Kind::Black));
    let mut j = Joined { doc: Document::new(), pages: HashMap::new(), used: HashSet::new() };
    j.flat(&mut doc, &ids)?;
    j.doc = doc;
    j.pages.insert(main.id, ids);
    let tree = j.doc.new_object_id();
    let kids = sheets.iter().map(|s| Ok(Object::Reference(j.page(s, tree)?))).collect::<Result<Vec<_>, Failure>>()?;
    let gone: Vec<ObjectId> = j.pages.values().flatten().filter(|id| !j.used.contains(id)).copied().collect();
    let mut doc = j.doc;
    if !gone.is_empty() {
        forget(&mut doc, &gone);
    }
    let count = kids.len() as i64;
    doc.objects.insert(tree, dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }.into());
    let c = doc.catalog_mut().map_err(broken)?;
    c.set("Pages", tree);
    c.remove(b"Perms"); // a promise about the file as it was
    if !as_was {
        c.remove(b"PageLabels");
        c.remove(b"OpenAction");
    }
    for key in [&b"Prev"[..], b"XRefStm", b"Encrypt"] {
        doc.trailer.remove(key);
    }
    words::end(&mut doc);
    doc.encryption_state = None;
    doc.prune_objects();
    Ok(doc)
}
