//! Characters and words of UTF-16 text, and the places where a selected piece of it stands again.
use super::ranges::{Cursor, MOST, Set};

fn high(u: u16) -> bool {
    (0xD800..0xDC00).contains(&u)
}

fn low(u: u16) -> bool {
    (0xDC00..0xE000).contains(&u)
}

/// A place that does not cut a surrogate pair in two.
pub(crate) fn whole(text: &[u16], at: u32) -> u32 {
    let i = (at as usize).min(text.len());
    let cut = i > 0 && i < text.len() && low(text[i]) && high(text[i - 1]);
    (i - usize::from(cut)) as u32
}

pub(crate) fn prev(text: &[u16], at: u32) -> u32 {
    whole(text, at.saturating_sub(1))
}

pub(crate) fn next(text: &[u16], at: u32) -> u32 {
    let n = whole(text, at + 1);
    if n <= at { (at + 2).min(text.len() as u32) } else { n }
}

/// 0 space, 1 line end, 2 letters and digits, 3 the rest. Both halves of a pair are what the character is.
fn class(text: &[u16], i: usize) -> u8 {
    let u = text[i];
    match u {
        13 => return 1,
        9 | 32 | 0xA0 => return 0,
        0x5F => return 2,
        _ => {}
    }
    let pair = if high(u) { text.get(i..i + 2) } else if low(u) { i.checked_sub(1).and_then(|p| text.get(p..=i)) } else { text.get(i..=i) };
    let c = pair.and_then(|p| char::decode_utf16(p.iter().copied()).next()?.ok());
    if c.is_some_and(char::is_alphanumeric) { 2 } else { 3 }
}

/// Where Ctrl+Left goes: over spaces, then over one kind of characters.
pub(crate) fn word_left(text: &[u16], at: u32) -> u32 {
    let mut i = (at as usize).min(text.len());
    while i > 0 && class(text, i - 1) == 0 {
        i -= 1;
    }
    let Some(kind) = i.checked_sub(1).map(|p| class(text, p)) else { return 0 };
    if kind == 1 {
        return i as u32 - 1;
    }
    while i > 0 && class(text, i - 1) == kind {
        i -= 1;
    }
    i as u32
}

pub(crate) fn word_right(text: &[u16], at: u32) -> u32 {
    let mut i = (at as usize).min(text.len());
    let Some(kind) = (i < text.len()).then(|| class(text, i)) else { return i as u32 };
    if kind == 1 {
        return i as u32 + 1;
    }
    while i < text.len() && class(text, i) == kind {
        i += 1;
    }
    while i < text.len() && class(text, i) == 0 {
        i += 1;
    }
    i as u32
}

/// The word that the caret stands in or beside.
pub(crate) fn word_at(text: &[u16], at: u32) -> Option<(u32, u32)> {
    let word = |i: usize| i < text.len() && class(text, i) == 2;
    let at = (at as usize).min(text.len());
    let seed = if word(at) { at } else { at.checked_sub(1).filter(|&p| word(p))? };
    let from = (0..seed).rev().take_while(|&i| word(i)).last().unwrap_or(seed);
    let to = (seed..).take_while(|&i| word(i)).last().unwrap_or(seed) + 1;
    Some((from as u32, to as u32))
}

fn alone(text: &[u16], a: usize, b: usize) -> bool {
    let word = |i: usize| i < text.len() && class(text, i) == 2;
    !(a > 0 && word(a - 1)) && !word(b)
}

/// Every place of `needle` from `from` on that overlaps none found before.
fn places<'a>(text: &'a [u16], needle: &'a [u16], from: usize, words: bool) -> impl Iterator<Item = u32> + 'a {
    let n = needle.len();
    let mut i = from;
    std::iter::from_fn(move || {
        while n > 0 && i + n <= text.len() {
            if text[i] == needle[0] && &text[i..i + n] == needle && (!words || alone(text, i, i + n)) {
                i += n;
                return Some((i - n) as u32);
            }
            i += 1;
        }
        None
    })
}

/// The next place of the main selection's text that has no cursor yet, behind the main one and round the end.
pub(crate) fn add_next(text: &[u16], set: &Set, words: bool) -> Option<Set> {
    let main = *set.list.get(set.main)?;
    let (a, b) = main.range();
    let needle = text.get(a as usize..b as usize).filter(|n| !n.is_empty())?;
    if set.list.len() >= MOST {
        return None;
    }
    let free = |&at: &u32| {
        let end = at + needle.len() as u32;
        let i = set.list.partition_point(|c| c.range().1 <= at);
        set.list.get(i).is_none_or(|c| c.range().0 >= end)
    };
    let at = places(text, needle, b as usize, words).find(free).or_else(|| places(text, needle, 0, words).find(free))?;
    let mut list = set.list.clone();
    list.push(Cursor::new(at, at + needle.len() as u32));
    let last = list.len() - 1;
    Some(Set::new(list, last))
}

/// A selection on every place of the main selection's text.
pub(crate) fn all(text: &[u16], set: &Set, words: bool) -> Option<Set> {
    let (a, b) = set.list.get(set.main)?.range();
    let needle = text.get(a as usize..b as usize).filter(|n| !n.is_empty())?;
    let n = needle.len() as u32;
    let list: Vec<Cursor> = places(text, needle, 0, words).take(MOST).map(|at| Cursor::new(at, at + n)).collect();
    let main = list.iter().position(|c| c.range().0 >= a).unwrap_or(0);
    (!list.is_empty()).then(|| Set::new(list, main))
}
