use super::*;
use crate::draw::{View, draw};
use crate::mark::Picture;
use crate::text::{read, tests::sample};
use crate::{Rect, links::Links};
use hayro::{RenderCache, hayro_interpret::InterpreterSettings};
use lopdf::{Document, Object, dictionary};

fn file(pages: &[&str]) -> Arc<File> {
    Arc::new(File::new(Arc::new(sample(pages)), "").unwrap())
}

fn again(main: &Arc<File>, s: &[Sheet], o: &Options) -> File {
    File::new(Arc::new(pdf(main, s, o).unwrap()), &o.password).unwrap()
}

fn texts(f: &File) -> Vec<String> {
    (0..f.len()).map(|p| read(f, p).string(0, 99)).collect()
}

fn picture(f: &File, page: usize) -> crate::draw::Image {
    draw(f, &RenderCache::new(), &InterpreterSettings::default(), View::whole(f, page, Turn::default(), 1.0).unwrap(), &[]).unwrap()
}

fn has(f: &File, what: &str) -> bool {
    let d = Document::load_mem(&f.bytes).unwrap();
    d.objects.values().any(|o| match o {
        Object::Stream(s) => s.decompressed_content().unwrap_or_else(|_| s.content.clone()).windows(what.len()).any(|w| w == what.as_bytes()),
        o => format!("{o:?}").contains(what),
    })
}

#[test]
fn pages_of_two_files_in_any_order() {
    let (a, b) = (file(&["one", "two", "three"]), file(&["other", "last"]));
    let turned = Sheet { turn: Turn::new(1), ..Sheet::new(a.clone(), 0) };
    let f = again(&a, &[Sheet::new(b.clone(), 1), Sheet::new(a.clone(), 2), turned, Sheet::new(a.clone(), 2)], &Options::default());
    assert_eq!(texts(&f), ["last", "three", "one", "three"]);
    assert_eq!((f.sizes[2], f.sizes[1]), ((600.0, 400.0), (400.0, 600.0)));
    // what was left out is not in the file any more
    assert!(has(&f, "three") && !has(&f, "(two)") && !has(&f, "(other)"));
}

#[test]
fn contents_and_fields_stay_with_their_pages() {
    let mut d = Document::load_mem(&sample(&["one", "two"])).unwrap();
    let p: Vec<_> = d.get_pages().into_values().collect();
    let mut field = |name: &str, page| d.add_object(dictionary! { "Subtype" => "Widget", "T" => Object::string_literal(name), "V" => Object::string_literal(format!("secret-{name}")), "P" => page, "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()] });
    let (x, y) = (field("first", p[0]), field("second", p[1]));
    let group = d.add_object(dictionary! { "T" => Object::string_literal("group"), "Kids" => vec![y.into()] });
    d.get_dictionary_mut(p[0]).unwrap().set("Annots", vec![x.into()]);
    d.get_dictionary_mut(p[1]).unwrap().set("Annots", vec![y.into()]);
    let line = d.add_object(dictionary! { "Title" => Object::string_literal("start"), "Dest" => vec![p[0].into(), "Fit".into()] });
    let c = d.catalog_mut().unwrap();
    c.set("Outlines", dictionary! { "First" => line });
    c.set("AcroForm", dictionary! { "Fields" => vec![x.into(), group.into()] });
    let mut v = Vec::new();
    d.save_to(&mut v).unwrap();
    let f = Arc::new(File::new(Arc::new(v), "").unwrap());
    let g = again(&f, &Sheet::all(&f)[..1], &Options::default());
    assert_eq!(Links::new(&g).contents().len(), 1);
    assert!(has(&g, "AcroForm") && !has(&g, "(second)"));
    let d = Document::load_mem(&g.bytes).unwrap();
    let left: Vec<&[u8]> = d.objects.values().filter_map(|o| o.as_dict().ok()?.get(b"V").ok()?.as_str().ok()).collect();
    assert_eq!(left, [b"secret-first"]);
}

#[test]
fn a_password_protects_and_opens() {
    let a = file(&["private words"]);
    let bytes = Arc::new(pdf(&a, &Sheet::all(&a), &Options { password: "gehëim 1".into(), ..Default::default() }).unwrap());
    assert_eq!(File::new(bytes.clone(), "").err(), Some(Failure::Password));
    assert_eq!(File::new(bytes.clone(), "x").err(), Some(Failure::Password));
    let f = Arc::new(File::new(bytes, "gehëim 1").unwrap());
    assert_eq!(texts(&f), ["private words"]);
    // from there it can be edited, and the protection taken off
    assert_eq!(texts(&again(&f, &Sheet::all(&f), &Options::default())), ["private words"]);
}

#[test]
fn marks_are_seen_where_they_were_put_on_any_page() {
    for q in 0..4 {
        // a page that is turned in its file, then turned again by hand
        let a = file(&["abc"]);
        let a = Arc::new(again(&a, &[Sheet { turn: Turn::new(q), ..Sheet::new(a.clone(), 0) }], &Options::default()));
        let red = Mark::text(hayro::kurbo::Shape::to_path(&hayro::kurbo::Rect::new(10.0, 20.0, 60.0, 40.0), 0.1), 0xFF0000, "square".into());
        let pic = Mark::picture(Rect::new(100.0, 200.0, 140.0, 240.0), Arc::new(Picture { w: 1, h: 2, px: vec![0xFF00FF00, 0xFF0000FF] }));
        let yellow = Mark::highlight(&[Rect::new(200.0, 300.0, 260.0, 320.0)], 0xFFFF00, "x".into());
        let marks = Arc::new(vec![red, pic, yellow]);
        let f = again(&a, &[Sheet { marks: marks.clone(), ..Sheet::new(a.clone(), 0) }], &Options::default());
        let live = draw(&a, &RenderCache::new(), &InterpreterSettings::default(), View::whole(&a, 0, Turn::default(), 1.0).unwrap(), &marks).unwrap();
        for i in [picture(&f, 0), live] {
            let at = |x: i32, y: i32| i.px[(y * i.w + x) as usize];
            assert_eq!((at(30, 30), at(120, 205), at(120, 235), at(230, 310), at(5, 5)), (0xFFFF0000, 0xFF00FF00, 0xFF0000FF, 0xFFFFFF00, 0xFFFFFFFF), "{q}");
        }
    }
}

#[test]
fn nothing_is_left_under_black() {
    let a = file(&["secret name\nopen words"]);
    let t = read(&a, 0);
    let bar = t.rects(0, 6)[0];
    let f = again(&a, &[Sheet { marks: Arc::new(vec![Mark::black(bar)]), turn: Turn::new(1), ..Sheet::new(a.clone(), 0) }], &Options::default());
    assert_eq!(f.sizes, [(600.0, 400.0)]);
    assert_eq!(texts(&f)[0].split_whitespace().collect::<Vec<_>>(), ["name", "open", "words"]);
    assert!(!has(&f, "secret"));
}

#[test]
fn words_that_were_read_can_be_found() {
    let a = file(&[""]);
    let w = |t: &str, x: f32, y: f32, ends| Word { text: t.into(), at: Rect::new(x, y, x + 50.0, y + 12.0), ends };
    let words = vec![w("Привет", 50.0, 50.0, false), w("世界", 110.0, 50.0, true), w("ação", 50.0, 80.0, true)];
    let f = again(&a, &[Sheet { words: Some(Arc::new(words.clone())), ..Sheet::new(a.clone(), 0) }], &Options::default());
    let t = read(&f, 0);
    assert_eq!(t.string(0, 99).split_whitespace().collect::<Vec<_>>(), ["Привет", "世界", "ação"]);
    let r = t.rects(0, 6)[0];
    assert!((r.x0 - 50.0).abs() < 1.0 && (r.x1 - 100.0).abs() < 2.0 && (r.y0 - 50.0).abs() < 3.0, "{r:?}");
    assert!(picture(&f, 0).px.iter().all(|p| *p == 0xFFFFFFFF), "it is not seen");
    assert_eq!(Text::of_words(&words).string(0, 99), "Привет 世界\nação\n");
}
use crate::text::Text;

#[test]
fn pictures_become_pages_and_get_smaller() {
    let img = image::RgbImage::from_fn(1200, 800, |x, y| image::Rgb([(x / 5) as u8, (y / 4) as u8, ((x * y) % 251) as u8]));
    let (mut png, mut jpg) = (Vec::new(), Vec::new());
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 95).encode_image(&img).unwrap();
    let f = Arc::new(from_photo(&Photo { bytes: &jpg, dpi: Some(300.0), turn: Turn::new(1), ..Default::default() }).unwrap());
    assert_eq!(f.sizes, [(192.0, 288.0)]);
    let g = from_photo(&Photo { bytes: &png, paper: Paper::A4, skew: 0.02, ground: [255; 3], ..Default::default() }).unwrap();
    assert!(g.sizes[0].0 > g.sizes[0].1);
    let small = pdf(&f, &Sheet::all(&f), &Options { level: Some(Level::Strong), ..Default::default() }).unwrap();
    assert!(small.len() * 3 < f.bytes.len(), "{} {}", small.len(), f.bytes.len());
    let s = File::new(Arc::new(small), "").unwrap();
    let (a, b) = (picture(&f, 0), picture(&s, 0));
    let off: u64 = a.px.iter().zip(&b.px).map(|(a, b)| ((a >> 16) & 0xFF).abs_diff((b >> 16) & 0xFF) as u64).sum();
    assert!(off / (a.px.len() as u64) < 8, "{off}");
    assert!(from_photo(&Photo { bytes: b"nothing", ..Default::default() }).is_err());
}

#[test]
fn saving_replaces_whole_files() {
    let dir = std::env::temp_dir().join(format!("wr-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = free_name(&dir, "a", "pdf");
    replace(&p, b"1").unwrap();
    replace(&p, b"22").unwrap();
    assert_eq!((std::fs::read(&p).unwrap(), std::fs::read_dir(&dir).unwrap().count()), (b"22".to_vec(), 1));
    assert_eq!(free_name(&dir, "a", "pdf"), dir.join("a (2).pdf"));
    assert!(replace(&dir.join("no").join("x.pdf"), b"").is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
