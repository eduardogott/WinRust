//! Reads the table of `winget upgrade`. The words of the headings are in the user's language, so only their places
//! count. Pure; the text is another program's and may be anything.

const MAX_ROWS: usize = 500;

#[derive(Clone, PartialEq, Debug)]
pub struct Update {
    pub name: String,
    pub id: String,
    pub current: String,
    pub available: String,
}

impl Update {
    /// winget cuts long ids with "…": such a one cannot be named back to it.
    pub fn can_update(&self) -> bool {
        valid_id(&self.id)
    }
}

/// What a package id may look like. It becomes an argument, so never anything that reads as an option.
pub fn valid_id(id: &str) -> bool {
    id.len() <= 128 && id.starts_with(|c: char| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// Columns a character takes in a console, which is how winget pads its table.
fn width(c: char) -> usize {
    match c as u32 {
        0x300..=0x36F | 0x200B..=0x200F | 0xFE00..=0xFE0F | 0xFEFF => 0,
        0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

/// One character per screen column; the second half of a wide one is '\0'.
fn cells(line: &str) -> Vec<char> {
    let mut v = Vec::new();
    for c in line.chars().take(2000) {
        match width(c) {
            0 => {}
            1 => v.push(if c.is_control() { ' ' } else { c }),
            _ => v.extend([c, '\0']),
        }
    }
    v
}

fn text(cells: &[char]) -> String {
    cells.iter().filter(|&&c| c != '\0').collect::<String>().trim().to_string()
}

fn fits(row: &[char], starts: &[usize]) -> bool {
    starts.iter().all(|&p| p < row.len() && row[p - 1] == ' ')
}

/// Where the columns after the first begin: the words of the heading that the first row also has a gap before.
fn starts(head: &[char], first: &[char]) -> Option<Vec<usize>> {
    let v: Vec<usize> = (1..head.len()).filter(|&p| head[p] != ' ' && head[p] != '\0' && head[p - 1] == ' ' && p < first.len() && first[p - 1] == ' ').collect();
    // name, id, version, available and, with more than one source, the source
    (3..=4).contains(&v.len()).then_some(v)
}

fn row(cells: &[char], starts: &[usize]) -> Option<Update> {
    if !fits(cells, starts) {
        return None;
    }
    let column = |i: usize| {
        let from = if i == 0 { 0 } else { starts[i - 1] };
        text(&cells[from..starts.get(i).copied().unwrap_or(cells.len()).min(cells.len())])
    };
    let u = Update { name: column(0), id: column(1), current: column(2), available: column(3) };
    // a line of prose below the table has words where the id is
    (!u.name.is_empty() && !u.id.is_empty() && !u.id.contains(' ') && !u.available.is_empty()).then_some(u)
}

/// Every table in the output (there is a second one for packages that must be named to be updated). None: no table,
/// which is what "nothing to update" looks like too.
pub fn upgrades(output: &str) -> Option<Vec<Update>> {
    // progress is drawn over itself with carriage returns: what stays is after the last one
    let lines: Vec<&str> = output.lines().map(|l| l.trim_end_matches('\r').rsplit('\r').next().unwrap_or("").trim_start_matches('\u{feff}')).collect();
    let mut found: Option<Vec<Update>> = None;
    for i in 1..lines.len() {
        let dashes = lines[i].trim_end();
        if dashes.len() < 10 || !dashes.bytes().all(|b| b == b'-') {
            continue;
        }
        let Some(first) = lines.get(i + 1) else { continue };
        let Some(at) = starts(&cells(lines[i - 1]), &cells(first)) else { continue };
        let list = found.get_or_insert_with(Vec::new);
        for line in &lines[i + 1..] {
            let Some(u) = row(&cells(line), &at) else { break };
            if list.len() < MAX_ROWS && !list.iter().any(|x| x.id == u.id) {
                list.push(u);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_tables_are_read_and_prose_is_not() {
        let out = "\r   - \r   \\ \r                \rName          Id             Version Available Source\r\n\
            ---------------------------------------------------\r\n\
            Google Chrome Google.Chrome  1.0.1   2.0       winget\r\n\
            Very long to\u{2026} Vendor.Very\u{2026}   > 3     4         winget\r\n\
            2 upgrades available.\r\n\r\n\
            These require explicit targeting:\r\n\
            Name Id   Version Available Source\r\n\
            ----------------------------------\r\n\
            App  A.B  1       2         winget\r\n";
        let v = upgrades(out).unwrap();
        let ids: Vec<(&str, bool)> = v.iter().map(|u| (u.id.as_str(), u.can_update())).collect();
        assert_eq!(ids, [("Google.Chrome", true), ("Vendor.Very\u{2026}", false), ("A.B", true)]);
        assert_eq!((v[0].name.as_str(), v[0].current.as_str(), v[0].available.as_str()), ("Google Chrome", "1.0.1", "2.0"));
        assert_eq!(v[1].current, "> 3");
    }

    #[test]
    fn wide_characters_and_headings_of_two_words_keep_the_columns() {
        // the name column is 12 cells: four wide characters are eight of them
        let out = "名称        ID    版本 可用\n------------------------\n腾讯会议    T.M   1.0  2.0\n";
        assert_eq!(upgrades(out).unwrap()[0], Update { name: "腾讯会议".into(), id: "T.M".into(), current: "1.0".into(), available: "2.0".into() });
        let out = "Nom Id  Version Version dispo\n-----------------------------\nA   a.b 1       2\n";
        assert_eq!(upgrades(out).unwrap()[0].available, "2");
    }

    #[test]
    fn hostile_text_gives_nothing() {
        for out in ["", "No installed package found.", "----------", "x\n----------\ny", "a b c d\n----------\n", "\n----------\n\u{feff}\n"] {
            assert!(upgrades(out).is_none_or(|v| v.is_empty()), "{out:?}");
        }
        for id in ["-e", "--all", "a b", "a&b", "a\"", "", "ß.x", "ARP\\Machine"] {
            assert!(!valid_id(id), "{id}");
        }
        assert!(valid_id("Notepad++.Notepad++") && valid_id("9NBLGGH4NNS1"));
    }
}
