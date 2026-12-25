//! XMP: an XML text with properties as attributes or as elements. A property is taken out by writing spaces over it, which
//! is allowed everywhere it can stand, so the text keeps its length and the file its layout.
use std::ops::Range;

struct Attr { name: Range<usize>, value: Range<usize>, whole: Range<usize> }

#[derive(PartialEq)]
enum Kind { Open, Close, Empty }

struct Tag { whole: Range<usize>, name: Range<usize>, kind: Kind, attrs: Vec<Attr> }

fn find(x: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    x.get(from..)?.windows(what.len()).position(|w| w == what).map(|p| from + p)
}

fn skip(x: &[u8], mut at: usize, f: impl Fn(u8) -> bool) -> usize {
    while x.get(at).is_some_and(|&b| f(b)) {
        at += 1;
    }
    at
}

fn is_name(b: u8) -> bool {
    !b.is_ascii_whitespace() && !matches!(b, b'=' | b'/' | b'>' | b'<' | b'"' | b'\'')
}

/// The tag that starts with the `<` at `at`.
fn tag(x: &[u8], at: usize) -> Option<Tag> {
    let space = |b: u8| b.is_ascii_whitespace();
    let close = x.get(at + 1) == Some(&b'/');
    let from = at + 1 + usize::from(close);
    let mut i = skip(x, from, is_name);
    let name = from..i;
    if name.is_empty() {
        return None;
    }
    let mut attrs = Vec::new();
    loop {
        let before = i;
        i = skip(x, i, space);
        match x.get(i)? {
            b'>' => return Some(Tag { whole: at..i + 1, name, kind: if close { Kind::Close } else { Kind::Open }, attrs }),
            b'/' if !close && x.get(i + 1) == Some(&b'>') => return Some(Tag { whole: at..i + 2, name, kind: Kind::Empty, attrs }),
            _ if before == i => return None, // attributes need a space between them
            _ => {}
        }
        let start = i;
        i = skip(x, i, is_name);
        let key = start..i;
        i = skip(x, i, space);
        if key.is_empty() || x.get(i) != Some(&b'=') {
            return None;
        }
        i = skip(x, i + 1, space);
        let quote = *x.get(i).filter(|q| matches!(q, b'"' | b'\''))?;
        let end = skip(x, i + 1, |b| b != quote && b != b'<');
        if x.get(end) != Some(&quote) {
            return None;
        }
        attrs.push(Attr { name: key, value: i + 1..end, whole: start..end + 1 });
        i = end + 1;
    }
}

/// All tags in order. None: not well formed, or not UTF-8.
fn tags(x: &[u8]) -> Option<Vec<Tag>> {
    let end = x.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1); // TIFF pads it with zeros
    let x = &x[..end];
    if x.contains(&0) || std::str::from_utf8(x).is_err() {
        return None;
    }
    let (mut v, mut i) = (Vec::new(), 0);
    while let Some(at) = find(x, i, b"<") {
        let past = |end: &[u8]| find(x, at, end).map(|p| p + end.len());
        i = if x[at..].starts_with(b"<!--") {
            past(b"-->")?
        } else if x[at..].starts_with(b"<![CDATA[") {
            past(b"]]>")?
        } else if x[at..].starts_with(b"<?") {
            past(b"?>")?
        } else {
            let t = tag(x, at)?;
            let next = t.whole.end;
            v.push(t);
            next
        };
    }
    Some(v)
}

fn split(name: &[u8]) -> (&[u8], &[u8]) {
    name.iter().position(|&b| b == b':').map_or((&[][..], name), |p| (&name[..p], &name[p + 1..]))
}

/// Writes spaces over every property that `want(namespace, name)` picks, with all it holds, and tells how many there were.
/// None: the text cannot be read; it is as it was.
pub(crate) fn blank(x: &mut [u8], want: &dyn Fn(&str, &str) -> bool) -> Option<usize> {
    let all = tags(x)?;
    let mut spaces: Vec<(&[u8], &str)> = Vec::new(); // a prefix used for two namespaces counts as both
    for a in all.iter().flat_map(|t| &t.attrs) {
        let (prefix, local) = split(&x[a.name.clone()]);
        if prefix == b"xmlns" {
            spaces.push((local, std::str::from_utf8(&x[a.value.clone()]).ok()?));
        }
    }
    let wanted = |name: &Range<usize>| {
        let (prefix, local) = split(&x[name.clone()]);
        let Ok(local) = std::str::from_utf8(local) else { return false };
        !prefix.is_empty() && prefix != b"xmlns" && (spaces.iter().any(|s| s.0 == prefix && want(s.1, local)) || want("", local))
    };
    let (mut gone, mut i) = (Vec::new(), 0);
    while i < all.len() {
        let t = &all[i];
        i += 1;
        if t.kind == Kind::Close {
            continue;
        }
        if !wanted(&t.name) {
            gone.extend(t.attrs.iter().filter(|a| wanted(&a.name)).map(|a| a.whole.clone()));
            continue;
        }
        let mut end = t.whole.end;
        if t.kind == Kind::Open {
            let mut depth = 1;
            while depth > 0 {
                let n = all.get(i)?;
                i += 1;
                if x[n.name.clone()] == x[t.name.clone()] {
                    match n.kind {
                        Kind::Open => depth += 1,
                        Kind::Close => depth -= 1,
                        Kind::Empty => {}
                    }
                }
                end = n.whole.end;
            }
        }
        gone.push(t.whole.start..end);
    }
    let n = gone.len();
    for r in gone {
        x[r].fill(b' ');
    }
    Some(n)
}

/// What no longer holds once the picture itself was changed: sizes, turns, previews, and the parts of the file that were
/// not taken over (a motion photo's video, an HDR gain map, the rest of a long XMP).
fn of_the_old_picture(space: &str, name: &str) -> bool {
    match space {
        "http://ns.adobe.com/tiff/1.0/" => matches!(name, "Orientation" | "ImageWidth" | "ImageLength"),
        "http://ns.adobe.com/exif/1.0/" => matches!(name, "PixelXDimension" | "PixelYDimension"),
        "http://ns.adobe.com/xap/1.0/" => name == "Thumbnails",
        "http://ns.adobe.com/xmp/note/" => name == "HasExtendedXMP",
        "http://ns.google.com/photos/1.0/camera/" | "http://ns.google.com/photos/1.0/container/" | "http://ns.adobe.com/hdr-gain-map/1.0/" => true,
        _ => false,
    }
}

/// Makes XMP fit a changed picture. None: it cannot be read.
pub(crate) fn tidy(mut x: Vec<u8>) -> Option<Vec<u8>> {
    blank(&mut x, &of_the_old_picture)?;
    Some(x)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const SAMPLE: &str = r#"<?xpacket begin="" id="W5M0"?><x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<!-- exif:GPSLatitude="1" --><rdf:Description rdf:about="" xmlns:exif="http://ns.adobe.com/exif/1.0/" xmlns:tiff="http://ns.adobe.com/tiff/1.0/" xmlns:p="http://ns.adobe.com/photoshop/1.0/"
 xmlns:e="http://iptc.org/std/Iptc4xmpExt/2008-02-29/" exif:GPSLatitude="48,51.5N" exif:FNumber='28/10' tiff:Orientation="6" p:City="Paris">
<exif:GPSLongitude>2,17.6E</exif:GPSLongitude><e:LocationShown><rdf:Bag><rdf:li><e:LocationShown>x</e:LocationShown></rdf:li></rdf:Bag></e:LocationShown><p:Headline>A &lt;day></p:Headline><p:State/>
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#;

    #[test]
    fn a_property_goes_with_all_it_holds_whether_attribute_or_element() {
        let mut x = SAMPLE.as_bytes().to_vec();
        let n = blank(&mut x, &|space, name| name.starts_with("GPS") || space.contains("photoshop") && name != "Headline" || name == "LocationShown");
        let s = String::from_utf8(x).unwrap();
        assert_eq!((n, s.len()), (Some(5), SAMPLE.len()));
        for gone in ["48,51", "2,17", "Paris", "LocationShown", "p:State", "</e:"] {
            assert!(!s.contains(gone), "{gone}");
        }
        for kept in ["exif:FNumber='28/10'", "tiff:Orientation=\"6\"", "<p:Headline>A &lt;day></p:Headline>", "</rdf:Description>", "<?xpacket end"] {
            assert!(s.contains(kept), "{kept}");
        }
        assert!(tags(s.as_bytes()).is_some());
    }

    #[test]
    fn a_changed_picture_loses_the_old_orientation() {
        let s = String::from_utf8(tidy(SAMPLE.as_bytes().to_vec()).unwrap()).unwrap();
        assert!(!s.contains("Orientation") && s.contains("GPSLatitude") && s.contains("Paris"));
        assert!(tidy([SAMPLE.as_bytes(), &[0; 5]].concat()).is_some(), "zeros after the end are padding");
    }

    #[test]
    fn what_cannot_be_read_is_left_alone() {
        let all = |_: &str, _: &str| true;
        for bad in ["<a:b", "<a:b>", "<a:b c>", "<a:b c=\"1\"d=\"2\"/>", "<a:b c=\"1/>", "<>", "<!-- ", "<a:b c=1/>", "\u{1}\0<a:b/>"] {
            let mut x = bad.as_bytes().to_vec();
            assert_eq!((blank(&mut x, &all), x), (None, bad.as_bytes().to_vec()), "{bad}");
        }
        let mut wide: Vec<u8> = SAMPLE.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(blank(&mut wide, &all), None);
        for n in 0..SAMPLE.len() {
            let _ = blank(&mut SAMPLE.as_bytes()[..n].to_vec(), &all);
        }
        assert_eq!(blank(&mut b"plain text".to_vec(), &all), Some(0));
    }
}
