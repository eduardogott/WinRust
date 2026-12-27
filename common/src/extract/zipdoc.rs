//! Documents that are zip files. Only the parts that hold their text are unpacked.
use super::{MAX_TEXT, markup};

fn le(d: &[u8], at: usize, n: usize) -> Option<usize> {
    Some(d.get(at..at.checked_add(n)?)?.iter().rev().fold(0, |v, &b| v << 8 | b as usize))
}

fn wanted(ext: &str, name: &str) -> bool {
    let xml = |prefix: &str| name.starts_with(prefix) && name.ends_with(".xml");
    match ext {
        "docx" => name == "word/document.xml" || xml("word/header") || xml("word/footer") || name == "word/footnotes.xml" || name == "word/endnotes.xml",
        "xlsx" => name == "xl/sharedStrings.xml",
        "pptx" => xml("ppt/slides/slide") || xml("ppt/notesSlides/notesSlide"),
        "epub" => name.rsplit_once('.').is_some_and(|(_, e)| ["xhtml", "html", "htm"].iter().any(|x| e.eq_ignore_ascii_case(x))),
        _ => name == "content.xml", // OpenDocument
    }
}

/// The text of those parts, out of the zip's central directory. None: not a zip that can be read.
pub(super) fn text(ext: &str, zip: &[u8]) -> Option<String> {
    let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let (count, mut at) = (le(zip, end.checked_add(10)?, 2)?, le(zip, end.checked_add(16)?, 4)?);
    let mut out = String::new();
    // for all parts together: any number of entries can point at one big stream
    let (mut budget, mut packed) = (MAX_TEXT, zip.len());
    for _ in 0..count {
        if zip.get(at..at.checked_add(4)?)? != b"PK\x01\x02" {
            return None;
        }
        let method = le(zip, at.checked_add(10)?, 2)?;
        let size = le(zip, at.checked_add(20)?, 4)?;
        let name_len = le(zip, at.checked_add(28)?, 2)?;
        let skip = le(zip, at.checked_add(30)?, 2)?.checked_add(le(zip, at.checked_add(32)?, 2)?)?;
        let local = le(zip, at.checked_add(42)?, 4)?;
        let name_start = at.checked_add(46)?;
        let name_end = name_start.checked_add(name_len)?;
        let name = std::str::from_utf8(zip.get(name_start..name_end)?).unwrap_or("");
        at = name_end.checked_add(skip)?;
        if !wanted(ext, name) {
            continue;
        }
        if zip.get(local..local.checked_add(4)?)? != b"PK\x03\x04" {
            return None;
        }
        let local_name = le(zip, local.checked_add(26)?, 2)?;
        let local_extra = le(zip, local.checked_add(28)?, 2)?;
        let start = local.checked_add(30)?.checked_add(local_name)?.checked_add(local_extra)?;
        let raw = zip.get(start..start.checked_add(size)?)?;
        // unpacking costs time even when nothing comes out of it: no more packed bytes than the file has
        let Some(left) = packed.checked_sub(raw.len()) else { break };
        packed = left;
        let xml = match method {
            0 if raw.len() <= budget => raw.to_vec(),
            0 => return None,
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, budget).ok()?,
            _ => continue,
        };
        let Some(left) = budget.checked_sub(xml.len()) else { break };
        budget = left;
        let xml = String::from_utf8_lossy(&xml);
        if ext == "epub" {
            out.push_str(&markup::html(&xml));
            out.push('\n');
        } else {
            markup::xml(&xml, &mut out);
        }
    }
    Some(out)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A zip as Office writes it: `method` 8 deflates, anything else stores the bytes as they are.
    pub(crate) fn zip(parts: &[(&str, &[u8])], method: u16) -> Vec<u8> {
        let le2 = |v: usize| (v as u16).to_le_bytes();
        let le4 = |v: usize| (v as u32).to_le_bytes();
        let (mut out, mut dir) = (vec![], vec![]);
        for (name, body) in parts {
            let z = if method == 8 { miniz_oxide::deflate::compress_to_vec(body, 6) } else { body.to_vec() };
            let local = out.len();
            out.extend([&b"PK\x03\x04"[..], &[0; 22], &le2(name.len()), &le2(0), name.as_bytes(), &z].concat());
            dir.extend([&b"PK\x01\x02"[..], &[0; 6], &le2(method as usize), &[0; 8], &le4(z.len()), &le4(body.len()), &le2(name.len()), &[0; 12], &le4(local), name.as_bytes()].concat());
        }
        let at = out.len();
        out.extend(&dir);
        out.extend([&b"PK\x05\x06"[..], &[0; 4], &le2(parts.len()), &le2(parts.len()), &le4(dir.len()), &le4(at), &le2(0)].concat());
        out
    }

    #[test]
    fn office_documents_give_their_words() {
        let body = "<w:p><w:r><w:t>Го</w:t></w:r><w:r><w:t>довой &amp; отчёт</w:t></w:r></w:p>".as_bytes();
        let doc = zip(&[("word/document.xml", body), ("word/footnotes.xml", b"<w:p>note &#x41;</w:p>"), ("word/header1.xml", b"<w:p>head</w:p>"), ("word/styles.xml", b"<w:p>no</w:p>")], 8);
        assert_eq!(text("docx", &doc).unwrap(), "Годовой & отчёт\nnote A\nhead\n");
        assert_eq!(text("docx", b"not a zip"), None);
        assert_eq!(text("docx", &doc[..doc.len() - 30]), None);
        let slides = zip(&[("ppt/slides/slide1.xml", b"<a:p>title</a:p>"), ("ppt/notesSlides/notesSlide1.xml", b"<a:p>said</a:p>")], 8);
        assert_eq!(text("pptx", &slides).unwrap(), "title\nsaid\n");
    }

    #[test]
    fn open_documents_and_books() {
        let odt = zip(&[("content.xml", b"<office:body><text:h>Head</text:h><text:p text:style-name=\"a\">one<text:s/>two<text:tab/>x</text:p></office:body>"), ("styles.xml", b"no")], 8);
        assert_eq!(text("odt", &odt).unwrap(), "Head\none two\nx\n");
        let epub = zip(&[("mimetype", b"application/epub+zip"), ("OEBPS/c1.XHTML", b"<html><head><title>T</title></head><body><p>Call me <b>Ishmael</b>.</p></body></html>")], 8);
        let book = text("epub", &epub).unwrap();
        assert!(book.contains("Call me Ishmael.") && !book.contains('<') && !book.contains("epub+zip"), "{book}");
    }

    #[test]
    fn hostile_zips() {
        let body = b"<w:p><w:t>stored</w:t></w:p>";
        let part: (&str, &[u8]) = ("word/document.xml", body);
        let stored = zip(&[part], 0);
        assert_eq!(text("docx", &stored), Some("stored\n".to_string()));
        // an unknown compression method (e.g. Deflate64 = 9) is skipped, not parsed as XML
        assert_eq!(text("docx", &zip(&[part], 9)), Some(String::new()));
        // corrupt local and central directory signatures
        let mut bad = stored.clone();
        bad[0] = b'X';
        assert_eq!(text("docx", &bad), None);
        let mut bad = stored.clone();
        let cd = bad.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        bad[cd] = b'X';
        assert_eq!(text("docx", &bad), None);
        // a bomb: more than the budget unpacked
        let big = vec![b'a'; MAX_TEXT + 1];
        assert_eq!(text("docx", &zip(&[("word/document.xml", &big)], 8)), None);
        // a thousand entries that point at one stream are read no further than the file is long
        let mut many = zip(&[part], 0);
        let cd = many.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        let end = many.windows(4).position(|w| w == b"PK\x05\x06").unwrap();
        let entry = many[cd..end].to_vec();
        let mut tail = many.split_off(end);
        (0..999).for_each(|_| many.extend(&entry));
        tail[10..12].copy_from_slice(&1000u16.to_le_bytes());
        many.extend(tail);
        let got = text("docx", &many).unwrap();
        assert!(got.len() / "stored\n".len() <= many.len() / body.len(), "{}", got.len());
        for n in 0..stored.len() {
            text("docx", &stored[n..]); // no panic on any cut
        }
    }
}
