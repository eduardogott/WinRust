//! What a click on a page opens, and the table of contents.
use crate::{File, Rect, file::guarded};
use hayro::hayro_interpret::TransformExt;
use hayro::hayro_syntax::object::{Array, Dict, Name, Null, Number, ObjRef, ObjectIdentifier, Rect as PdfRect, String as PdfString};
use hayro::kurbo::Point;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A page and how far down on it, in points.
    Page(usize, f32),
    /// An address for the browser or the mail program: only http, https and mailto.
    Web(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link { pub at: Rect, pub to: Target }

/// A line of the table of contents.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry { pub title: String, pub depth: usize, pub to: Option<Target> }

/// Entries of the table of contents and links of a page at most.
const MOST: usize = 20_000;

/// The files' ways to name a page: by its object, or by a name that a table explains.
pub struct Links<'a> { file: &'a File, pages: HashMap<(u32, i32), usize>, root: Option<Dict<'a>> }

/// PDF text: UTF-16 or UTF-8 with a mark, else nearly Latin-1.
pub fn decoded(b: &[u8]) -> String {
    let s: String = match b {
        [0xFE, 0xFF, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xFF, 0xFE, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        _ => b.iter().map(|&b| match b {
            0x84 => '—', 0x85 => '–', 0x8D => '“', 0x8E => '”', 0x8F => '‘', 0x90 => '’', 0xA0 => '€',
            b => b as char,
        }).collect(),
    };
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// Only what a browser or a mail program opens; nothing that starts a program or a file.
pub fn safe_address(s: &str) -> Option<String> {
    let s = s.trim();
    let low = s.to_ascii_lowercase();
    let known = low.starts_with("http://") || low.starts_with("https://") || low.starts_with("mailto:");
    let s = if known { s.to_string() } else if low.starts_with("www.") { format!("https://{s}") } else { return None };
    (s.len() < 4000 && !s.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"')).then_some(s)
}

impl<'a> Links<'a> {
    pub fn new(file: &'a File) -> Links<'a> {
        let pages = guarded(|| file.pdf.pages().iter().enumerate().filter_map(|(i, p)| p.raw().obj_id().map(|o| ((o.obj_number, o.gen_number), i))).collect()).unwrap_or_default();
        let x = file.pdf.xref();
        Links { file, pages, root: guarded(|| x.get::<Dict<'a>>(x.root_id())).flatten() }
    }

    fn page(&self, r: ObjRef) -> Option<usize> {
        self.pages.get(&(r.obj_number, r.gen_number)).copied()
    }

    /// `[page /XYZ x y zoom]` and its relatives.
    fn place(&self, a: &Array<'a>) -> Option<Target> {
        let first = a.raw_iter().next()?;
        let page = match first.as_obj_ref() {
            Some(r) => self.page(r)?,
            None => usize::try_from(a.iter::<Number>().next()?.as_i64()).ok().filter(|p| *p < self.file.len())?,
        };
        let mut it = a.flex_iter();
        if it.next::<Dict<'_>>().is_none() {
            it.next::<Number>();
        }
        let kind = it.next::<Name<'_>>().map(|n| n.as_str().to_string()).unwrap_or_default();
        let y = match kind.as_str() {
            "XYZ" => {
                if it.next::<Number>().is_none() {
                    it.next::<Null>();
                }
                it.next::<Number>()
            }
            "FitH" | "FitBH" => it.next::<Number>(),
            "FitR" => a.filter_iter::<Number>().last(),
            _ => None,
        };
        let down = y.and_then(|y| {
            let p = self.file.pdf.pages().get(page)?;
            Some((p.initial_transform(true).to_kurbo() * Point::new(0.0, y.as_f64())).y as f32)
        });
        Some(Target::Page(page, down.unwrap_or(0.0).clamp(0.0, self.file.sizes[page].1)))
    }

    /// A destination given by name, in the old table or the newer tree.
    fn named(&self, name: &[u8]) -> Option<Target> {
        let root = self.root.as_ref()?;
        let from = |d: &Dict<'a>, key: &[u8]| -> Option<Target> {
            d.get::<Array<'a>>(key).or_else(|| d.get::<Dict<'a>>(key)?.get::<Array<'a>>(b"D")).and_then(|a| self.place(&a))
        };
        if let Some(t) = root.get::<Dict<'a>>(b"Dests").and_then(|d| from(&d, name)) {
            return Some(t);
        }
        let mut open = vec![(root.get::<Dict<'a>>(b"Names")?.get::<Dict<'a>>(b"Dests")?, 0)];
        let mut steps = 0;
        while let Some((node, depth)) = open.pop() {
            steps += 1;
            if depth > 30 || steps > MOST {
                return None;
            }
            if let Some(names) = node.get::<Array<'a>>(b"Names") {
                let mut it = names.flex_iter();
                while let Some(key) = it.next::<PdfString<'_>>() {
                    let to = it.next::<Array<'a>>().or_else(|| it.next::<Dict<'a>>()?.get::<Array<'a>>(b"D"));
                    if key.as_bytes() == name {
                        return self.place(&to?);
                    }
                }
            }
            for kid in node.get::<Array<'a>>(b"Kids").iter().flat_map(|k| k.filter_iter::<Dict<'a>>()) {
                // between the least and the greatest name of a branch
                let within = kid.get::<Array<'a>>(b"Limits").is_none_or(|l| {
                    let v: Vec<Vec<u8>> = l.filter_iter::<PdfString<'_>>().map(|s| s.as_bytes().to_vec()).collect();
                    v.len() != 2 || (v[0].as_slice() <= name && name <= v[1].as_slice())
                });
                if within {
                    open.push((kid, depth + 1));
                }
            }
        }
        None
    }

    /// Where an annotation or a line of the contents leads.
    fn target(&self, d: &Dict<'a>) -> Option<Target> {
        let dest = |d: &Dict<'a>, key: &[u8]| -> Option<Target> {
            if let Some(a) = d.get::<Array<'a>>(key) {
                return self.place(&a);
            }
            if let Some(s) = d.get::<PdfString<'_>>(key) {
                return self.named(s.as_bytes());
            }
            self.named(d.get::<Name<'_>>(key)?.as_ref())
        };
        if d.contains_key(b"Dest") {
            return dest(d, b"Dest");
        }
        let a = d.get::<Dict<'a>>(b"A")?;
        match a.get::<Name<'_>>(b"S")?.as_str() {
            "GoTo" => dest(&a, b"D"),
            "URI" => safe_address(&decoded(a.get::<PdfString<'_>>(b"URI")?.as_bytes())).map(Target::Web),
            _ => None, // starting programs and scripts is not what a reader is for
        }
    }

    pub fn of_page(&self, page: usize) -> Vec<Link> {
        guarded(|| {
            let p = self.file.pdf.pages().get(page)?;
            let to = p.initial_transform(true).to_kurbo();
            let all = p.raw().get::<Array<'a>>(b"Annots")?;
            Some(all.filter_iter::<Dict<'a>>().take(MOST).filter(|d| d.get::<Name<'_>>(b"Subtype").is_some_and(|n| n.as_str() == "Link")).filter_map(|d| {
                let r = to.transform_rect_bbox(hayro::hayro_interpret::RectExt::to_kurbo(&d.get::<PdfRect>(b"Rect")?));
                Some(Link { at: Rect::new(r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32), to: self.target(&d)? })
            }).collect())
        })
        .flatten()
        .unwrap_or_default()
    }

    pub fn contents(&self) -> Vec<Entry> {
        guarded(|| {
            let mut out = Vec::new();
            let mut seen: HashSet<ObjectIdentifier> = HashSet::new();
            let first = self.root.as_ref()?.get::<Dict<'a>>(b"Outlines")?.get::<Dict<'a>>(b"First")?;
            let mut open = vec![(first, 0)];
            while let Some((d, depth)) = open.pop() {
                // a damaged file may lead in a circle
                if out.len() >= MOST || d.obj_id().is_some_and(|o| !seen.insert(o)) {
                    continue;
                }
                let title = d.get::<PdfString<'_>>(b"Title").map(|s| decoded(s.as_bytes())).unwrap_or_default();
                out.push(Entry { title: title.trim().chars().take(400).collect(), depth, to: self.target(&d) });
                if let Some(n) = d.get::<Dict<'a>>(b"Next") {
                    open.push((n, depth));
                }
                if let Some(k) = d.get::<Dict<'a>>(b"First").filter(|_| depth < 30) {
                    open.push((k, depth + 1));
                }
            }
            Some(out)
        })
        .flatten()
        .unwrap_or_default()
    }

    /// Title and author, where the file tells them.
    pub fn title(&self) -> Option<String> {
        self.file.pdf.metadata().title.as_ref().map(|t| decoded(t)).filter(|t| !t.trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tests::sample;
    use lopdf::{Document, Object, StringFormat, dictionary};
    use std::sync::Arc;

    fn with_links() -> File {
        let mut d = Document::load_mem(&sample(&["one", "two", "three"])).unwrap();
        let p: Vec<_> = d.get_pages().into_values().collect();
        let link = |to: Object, y: i64| Object::Dictionary(dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![72.into(), y.into(), 172.into(), (y + 20).into()], "Dest" => to });
        let act = |a: lopdf::Dictionary| Object::Dictionary(dictionary! { "Subtype" => "Link", "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()], "A" => a });
        let annots = vec![
            link(vec![Object::Reference(p[2]), "XYZ".into(), Object::Null, 500.into(), Object::Null].into(), 490),
            link(Object::string_literal("chapter"), 400),
            act(dictionary! { "S" => "URI", "URI" => Object::string_literal("https://example.org/a") }),
            act(dictionary! { "S" => "URI", "URI" => Object::string_literal("file:///c:/windows/system32/calc.exe") }),
            act(dictionary! { "S" => "Launch", "F" => Object::string_literal("calc.exe") }),
        ];
        d.get_dictionary_mut(p[0]).unwrap().set("Annots", annots);
        let (a, b) = (d.new_object_id(), d.new_object_id());
        d.objects.insert(a, dictionary! { "Title" => Object::String(vec![0xFE, 0xFF, 0x04, 0x10], StringFormat::Literal), "First" => b, "Next" => a, "Dest" => vec![Object::Reference(p[1]), "Fit".into()] }.into());
        d.objects.insert(b, dictionary! { "Title" => Object::string_literal("inner"), "Next" => a }.into());
        let names = dictionary! { "Dests" => dictionary! { "Names" => vec![Object::string_literal("chapter"), vec![Object::Reference(p[1]), "FitH".into(), 600.into()].into()] } };
        let root = d.trailer.get(b"Root").unwrap().as_reference().unwrap();
        let c = d.get_dictionary_mut(root).unwrap();
        c.set("Names", names);
        c.set("Outlines", dictionary! { "First" => a });
        let mut v = Vec::new();
        d.save_to(&mut v).unwrap();
        File::new(Arc::new(v), "").unwrap()
    }

    #[test]
    fn links_lead_to_pages_and_to_the_web_only() {
        let f = with_links();
        let l = Links::new(&f).of_page(0);
        assert_eq!(l.iter().map(|l| l.to.clone()).collect::<Vec<_>>(), [Target::Page(2, 100.0), Target::Page(1, 0.0), Target::Web("https://example.org/a".into())]);
        assert_eq!(l[0].at, Rect::new(72.0, 90.0, 172.0, 110.0));
        assert!(Links::new(&f).of_page(1).is_empty() && Links::new(&f).of_page(99).is_empty());
    }

    #[test]
    fn contents_end_even_in_a_circle() {
        let f = with_links();
        assert_eq!(Links::new(&f).contents(), [
            Entry { title: "А".into(), depth: 0, to: Some(Target::Page(1, 0.0)) },
            Entry { title: "inner".into(), depth: 1, to: None },
        ]);
    }

    #[test]
    fn addresses() {
        assert_eq!(safe_address(" www.a.org/x "), Some("https://www.a.org/x".into()));
        assert_eq!(safe_address("MAILTO:a@b.c"), Some("MAILTO:a@b.c".into()));
        for bad in ["javascript:alert(1)", "file:///c:/x", "ms-settings:", "https://a b", "http://a\"b", "\\\\server\\x", ""] {
            assert_eq!(safe_address(bad), None, "{bad}");
        }
    }
}
