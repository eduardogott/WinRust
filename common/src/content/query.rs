//! What may follow `text:`. Words must all be in the file, `"a phrase"` as typed, `-word` must not, `/pattern/` is a regular
//! expression; `*.ext`, the name filters (`size:` `modified:` `type:` `ext:` `folder:`, common/src/search/filter) and a
//! folder `C:\…` narrow the files. No Windows call of its own.
use super::{PREFIX, fold};
use crate::{
    search::{filter, when::Clock},
    t, tf,
};
use regex::{Regex, RegexBuilder};

/// A pattern may not compile into more than this.
const REGEX_SIZE: usize = 1 << 20;
/// Each one is matched against every file.
const MAX_PATTERNS: usize = 16;

#[derive(Debug)]
pub struct Query {
    pub(super) wanted: Vec<Regex>,
    pub(super) unwanted: Vec<Regex>,
    pub(super) needles: Vec<String>, // the wanted words, folded: the cache rules files out by them
    pub exts: Vec<String>,           // lowercase, from `*.ext`; empty: the usual text files
    pub folder: Option<String>,
    pub filters: filter::Query,
}

/// Why a `text:` line cannot be searched (yet).
#[derive(Debug, PartialEq)]
pub enum Problem {
    Empty, // nothing to look for: only `-words` and filters do not count
    Filter(String),
    Pattern(String),
}

impl Problem {
    pub fn message(&self) -> String {
        match self {
            Problem::Empty => t!("Введите текст для поиска в файлах", "Type the text to find inside files", ja: "ファイル内で探すテキストを入力", pt: "Digite o texto a procurar nos arquivos", zh: "输入要在文件中查找的文字", es: "Escribe el texto que buscar en los archivos", de: "Text eingeben, der in Dateien gesucht wird", fr: "Saisissez le texte à chercher dans les fichiers", tr: "Dosyaların içinde aranacak metni yazın", tw: "輸入要在檔案中尋找的文字", ko: "파일에서 찾을 텍스트를 입력하세요", uk: "Введіть текст для пошуку у файлах").to_string(),
            Problem::Filter(message) => message.clone(),
            Problem::Pattern(p) => tf!("Ошибка в регулярном выражении /{p}/", "Cannot read the regular expression /{p}/", ja: "正規表現 /{p}/ を解釈できません", pt: "Expressão regular /{p}/ inválida", zh: "无法识别正则表达式 /{p}/", es: "Expresión regular /{p}/ no válida", de: "Regulärer Ausdruck /{p}/ ist ungültig", fr: "Expression régulière /{p}/ incorrecte", tw: "無法辨識規則運算式 /{p}/", uk: "Помилка в регулярному виразі /{p}/"),
        }
    }
}

enum Part<'a> {
    Folder(&'a str),
    Pattern { not: bool, body: &'a str },
    Word(&'a str), // as typed, quotes and all
}

/// Cuts the line at spaces outside quotes; `/…/` may hold spaces; a folder `C:\…` takes the rest of the line.
fn parts(line: &str) -> Vec<Part<'_>> {
    let mut out = vec![];
    let mut rest = line.trim_start();
    while !rest.is_empty() {
        let b = rest.as_bytes();
        if b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\" {
            out.push(Part::Folder(rest.trim_end().trim_end_matches('\\')));
            break;
        }
        let not = rest.starts_with("-/");
        let slash = usize::from(not);
        if rest[slash..].starts_with('/') {
            if let Some(end) = closing_slash(&rest[slash + 1..]) {
                out.push(Part::Pattern { not, body: &rest[slash + 1..slash + 1 + end] });
                rest = rest[slash + end + 2..].trim_start();
                continue;
            }
        }
        let mut quoted = false;
        let end = rest.char_indices().find(|&(_, c)| {
            quoted ^= c == '"';
            c.is_whitespace() && !quoted
        }).map_or(rest.len(), |x| x.0);
        out.push(Part::Word(&rest[..end]));
        rest = rest[end..].trim_start();
    }
    out
}

/// Where the `/` that ends a pattern is: not escaped, and followed by a space or the end. `/usr/bin` has none.
fn closing_slash(s: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if c == '/' && !escaped && i > 0 && s[i + 1..].chars().next().is_none_or(char::is_whitespace) {
            return Some(i);
        }
        escaped = c == '\\' && !escaped;
    }
    None
}

fn pattern(source: &str) -> Option<Regex> {
    RegexBuilder::new(source).case_insensitive(true).multi_line(true).crlf(true).size_limit(REGEX_SIZE).dfa_size_limit(REGEX_SIZE * 2).build().ok()
}

/// None: not a search inside files.
pub fn parse(q: &str) -> Option<Result<Query, Problem>> {
    q.trim().strip_prefix(PREFIX).map(|line| read(line, &Clock::system()))
}

fn read(line: &str, clock: &Clock) -> Result<Query, Problem> {
    let (mut wanted, mut unwanted, mut needles, mut exts, mut folder, mut filters) = (vec![], vec![], vec![], vec![], None, vec![]);
    for part in parts(line) {
        match part {
            Part::Folder(f) => folder = Some(f.to_string()),
            Part::Pattern { not, body } => {
                let re = pattern(body).ok_or_else(|| Problem::Pattern(body.to_string()))?;
                if not { unwanted.push(re) } else { wanted.push(re) }
            }
            Part::Word(w) if filter::is_filter(w) => filters.push(w),
            Part::Word(w) if w.len() > 2 && w.starts_with("*.") => exts.push(w[2..].to_lowercase()),
            Part::Word(w) => {
                let (not, w) = match w.strip_prefix('-').filter(|r| !r.is_empty()) {
                    Some(r) => (true, r),
                    None => (false, w),
                };
                // a quote that never closes is still being typed
                let text = w.replace('"', "");
                if text.trim().is_empty() {
                    continue;
                }
                let re = pattern(&regex::escape(&text)).ok_or(Problem::Empty)?;
                if not {
                    unwanted.push(re);
                } else {
                    wanted.push(re);
                    needles.push(text.chars().map(fold).collect());
                }
            }
        }
    }
    let filters = filter::parse(&filters.join(" "), clock).map_err(|bad| Problem::Filter(bad.message()))?;
    if wanted.is_empty() || wanted.len() + unwanted.len() > MAX_PATTERNS {
        return Err(Problem::Empty);
    }
    Ok(Query { wanted, unwanted, needles, exts, folder, filters })
}

impl Query {
    /// Where the first match is, if the text has everything wanted and nothing unwanted.
    pub(super) fn find(&self, text: &str) -> Option<(usize, usize)> {
        if text.is_empty() || self.unwanted.iter().any(|r| r.is_match(text)) {
            return None;
        }
        let mut first: Option<(usize, usize)> = None;
        for r in &self.wanted {
            let m = r.find(text)?;
            if first.is_none_or(|f| m.start() < f.0) {
                first = Some((m.start(), m.end()));
            }
        }
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(line: &str) -> Query {
        parse(line).unwrap().unwrap()
    }

    fn found(line: &str, text: &str) -> Option<String> {
        q(line).find(text).map(|(a, b)| text[a..b].to_string())
    }

    #[test]
    fn words_phrases_and_minus() {
        assert_eq!(found("text:World hello", "Hello, WORLD"), Some("Hello".into()), "all of them, the first one shown");
        assert_eq!(found("text:hello mars", "Hello, world"), None);
        assert_eq!(found(r#"text:"hello world""#, "say Hello World!"), Some("Hello World".into()));
        assert_eq!(found(r#"text:"hello world""#, "world hello"), None);
        assert_eq!(found("text:hello -world", "hello World"), None);
        assert_eq!(found(r#"text:hello -"big world""#, "hello big, world"), Some("hello".into()));
        assert_eq!(found("text:МИР", "Привет, мир"), Some("мир".into()));
        assert_eq!(found("text:a.b c++", "a.b c++"), Some("a.b".into()), "not a pattern");
        assert_eq!(found("text:axb", "a.b"), None);
        assert_eq!(found(r#"text:"un closed"#, "an un closed quote"), Some("un closed".into()));
    }

    #[test]
    fn regular_expressions() {
        assert_eq!(found(r"text:/h\w+ w/", "say Hello World"), Some("Hello W".into()));
        assert_eq!(found(r"text:/^end$/", "a\r\nEND\r\nb"), Some("END".into()));
        assert_eq!(found(r"text:/a\/b c/", "x a/b c"), Some("a/b c".into()));
        assert_eq!(found("text:x -/y+/", "x yy"), None);
        assert_eq!(found("text:/usr/bin", "in /usr/bin here"), Some("/usr/bin".into()), "no closing slash: plain text");
        assert_eq!(parse("text:/(/").unwrap().unwrap_err(), Problem::Pattern("(".into()));
        assert!(matches!(parse(r"text:/\w{100}{100}{100}/").unwrap(), Err(Problem::Pattern(_))), "over the size limit");
    }

    #[test]
    fn folder_extensions_and_filters() {
        let x = q(r#"text:Hello size:>1kb *.RS -ext:tmp *.md C:\My Projects\"#);
        assert_eq!((x.folder.as_deref(), &x.exts[..], x.needles.len()), (Some(r"C:\My Projects"), &["rs".to_string(), "md".to_string()][..], 1));
        assert!(x.filters.needs_meta() && !x.filters.fits_name("a.tmp") && x.filters.fits_name("a.rs"));
        let x = q(r#"text:todo folder:"My Projects" type:document"#);
        assert!(x.filters.has_folders() && x.filters.wanted_exts().unwrap().contains(&"pdf"));
        assert_eq!(x.needles, ["todo"]);
        assert_eq!(q(r#"text:"open C:\temp""#).folder, None, "a quoted path is what is looked for");
        assert_eq!(q(r#"text:"size:>1mb""#).needles, ["size:>1mb"]);
        assert!(q(r"text:a folder:D:\x").filters.names_a_drive());
        assert!(matches!(parse("text:a size:>x").unwrap(), Err(Problem::Filter(_))));
    }

    #[test]
    fn nothing_to_look_for() {
        for line in ["text:", "text: *.rs", "text:-a", r"text:C:\x", "text:ext:pdf", r#"text:"""#] {
            assert_eq!(parse(line).unwrap().unwrap_err(), Problem::Empty, "{line}");
        }
        assert!(parse("notes").is_none());
        assert_eq!(parse(&format!("text:{}", "a ".repeat(40))).unwrap().unwrap_err(), Problem::Empty);
    }
}
