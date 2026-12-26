//! The last colours: newest first, each once. One line per colour, `unix seconds<tab>#RRGGBB`.
use crate::colour::{Format, Rgb, parse as parse_colour};

pub const MAX: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Unix seconds; 0 when the file does not say.
    pub at: u64,
    pub rgb: Rgb,
}

/// Lines that are no colour are skipped; a colour alone on a line is fine too.
pub fn parse(text: &str) -> Vec<Entry> {
    let mut v: Vec<Entry> = vec![];
    for l in text.lines() {
        let l = l.trim().trim_start_matches('\u{FEFF}');
        let (at, colour) = l.split_once('\t').map_or((0, l), |(a, c)| (a.trim().parse().unwrap_or(0), c));
        if let Some(rgb) = parse_colour(colour).filter(|c| v.iter().all(|e| e.rgb != *c)) {
            v.push(Entry { at, rgb });
        }
        if v.len() == MAX {
            break;
        }
    }
    v
}

pub fn format(list: &[Entry]) -> String {
    list.iter().map(|e| format!("{}\t{}\n", e.at, Format::Hex.text(e.rgb))).collect()
}

/// `rgb` becomes the newest.
pub fn add(list: &mut Vec<Entry>, rgb: Rgb, at: u64) {
    list.retain(|e| e.rgb != rgb);
    list.insert(0, Entry { at, rgb });
    list.truncate(MAX);
}

pub fn remove(list: &mut Vec<Entry>, rgb: Rgb) {
    list.retain(|e| e.rgb != rgb);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(v: u32) -> Rgb {
        Rgb::from_hex(v)
    }

    #[test]
    fn newest_first_each_once_and_no_more_than_the_limit() {
        let mut v = vec![];
        for i in 0..40 {
            add(&mut v, c(i), i as u64);
        }
        assert_eq!((v.len(), v[0].rgb, v[29].rgb), (MAX, c(39), c(10)));
        add(&mut v, c(20), 99);
        assert_eq!((v.len(), v[0]), (MAX, Entry { at: 99, rgb: c(20) }));
        assert_eq!(v.iter().filter(|e| e.rgb == c(20)).count(), 1);
        remove(&mut v, c(20));
        assert_eq!((v.len(), v[0].rgb), (MAX - 1, c(39)));
    }

    #[test]
    fn the_file_comes_back_as_it_was() {
        let mut v = vec![];
        add(&mut v, c(0x3366CC), 5);
        add(&mut v, c(0xFFFFFF), 7);
        assert_eq!(format(&v), "7\t#FFFFFF\n5\t#3366CC\n");
        assert_eq!(parse(&format(&v)), v);
        assert_eq!(parse(""), []);
    }

    #[test]
    fn a_file_edited_by_hand_is_read_as_far_as_it_makes_sense() {
        let v = parse("\u{FEFF}7\t#FFFFFF\r\n\r\nrubbish\nx\t#000000\ntomato\n8\t#ffffff\n1\t\n\t\t\t\n");
        assert_eq!(v, [Entry { at: 7, rgb: c(0xFFFFFF) }, Entry { at: 0, rgb: c(0) }, Entry { at: 0, rgb: c(0xFF6347) }]);
        let many: String = (0..5000).map(|i| format!("1\t#{i:06X}\n")).collect();
        assert_eq!(parse(&many).len(), MAX);
    }
}
