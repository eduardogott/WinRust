//! `rs-du --grew [path]`: what grew or shrank since an earlier scan, by the folder sizes WinRust Disk keeps. Writes none:
//! comparing here does not make this scan one to compare with later.
use crate::*;
use std::time::{SystemTime, UNIX_EPOCH};
use winrust_common::{disk::{growth::{self, Change, Now}, same::inside, shots}, search::when};

struct Scan<'a> { recs: &'a HashMap<u32, Rec>, tot: HashMap<u32, u64>, kids: HashMap<u32, Vec<u32>> }

impl<'a> Scan<'a> {
    fn new(recs: &'a HashMap<u32, Rec>) -> Scan<'a> {
        let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
        for (&id, r) in recs { if r.dir && id != ROOT { kids.entry(r.parent).or_default().push(id); } }
        Scan { recs, tot: totals(recs, false), kids }
    }
}

impl Now for Scan<'_> {
    fn size(&self, id: u32) -> u64 { self.tot.get(&id).copied().unwrap_or(0) }
    fn folders(&self, id: u32) -> Vec<(u32, &str)> {
        self.kids.get(&id).into_iter().flatten().filter_map(|k| self.recs.get(k).map(|r| (*k, r.name.as_str()))).collect()
    }
}

/// The lines of the folder `rel` (`a\b`, empty for the whole drive) and of what is below it.
fn below(mut rows: Vec<Change>, rel: &str) -> Vec<Change> {
    let rel = rel.to_lowercase();
    if !rel.is_empty() { rows.retain(|c| inside(&c.path, &rel)); }
    rows
}

fn signed(d: i64) -> String { format!("{}{}", if d < 0 { "-" } else { "+" }, human(d.unsigned_abs())) }

fn json(drive: char, since: u64, rows: &[Change], top: usize) -> String {
    let list: Vec<String> = rows.iter().take(top).map(|c| {
        let then = c.then.map_or_else(|| "null".into(), |t| t.to_string());
        format!("{{\"path\":\"{}\",\"then\":{then},\"now\":{},\"diff\":{},\"rest\":{}}}", json_escape(&format!(r"{drive}:\{}", c.path)), c.now, c.diff(), c.rest)
    }).collect();
    format!("{{\"drive\":\"{drive}\",\"since\":{since},\"count\":{},\"folders\":[{}]}}", rows.len(), list.join(","))
}

/// `root` is what `dups::folder` gave: `X:\` or `X:\a\b`. False when there is nothing to compare with.
pub fn list(root: &str, top: usize, as_json: bool) -> bool {
    let Some(drive) = root.chars().next().map(|c| c.to_ascii_uppercase()).filter(char::is_ascii_alphabetic) else { return false };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let Some(volume) = shots::volume(drive) else {
        eprintln!("{drive}: {}", t!("диск не читается", "the drive cannot be read", pt: "não foi possível ler a unidade", es: "no se puede leer la unidad", de: "das Laufwerk ist nicht lesbar", fr: "le lecteur est illisible", tw: "無法讀取磁碟機", uk: "диск не читається"));
        return false;
    };
    let Some(mut times) = shots::times(volume, now) else {
        eprintln!("{}", t!("Размеры папок не сохраняются: это выключено в Параметрах WinRust, «Хранится на этом ПК».", "Folder sizes are not kept: that is switched off in WinRust Settings, \"Stored on this PC\".", pt: "Os tamanhos das pastas não são guardados: isso está desativado nas Configurações do WinRust, “Armazenado neste PC”.", es: "Los tamaños de las carpetas no se guardan: está desactivado en la Configuración de WinRust, «Guardado en este PC».", de: "Ordnergrößen werden nicht gespeichert: Das ist in den WinRust-Einstellungen unter „Auf diesem PC gespeichert“ ausgeschaltet.", fr: "Les tailles des dossiers ne sont pas conservées : c’est désactivé dans les Paramètres WinRust, « Stocké sur ce PC ».", tw: "未保存資料夾大小：這項功能已在 WinRust 設定的「儲存在此電腦上」中關閉。", uk: "Розміри папок не зберігаються: це вимкнено в Параметрах WinRust, «Зберігається на цьому ПК»."));
        return false;
    };
    let Some(old) = shots::best(volume, &mut times, now) else {
        eprintln!("{}", tf!("Для диска {drive}: сравнивать не с чем. Размеры папок сохраняет WinRust Disk при чтении диска (под той же учётной записью).", "Nothing to compare drive {drive}: with. WinRust Disk keeps the folder sizes when it scans a drive (run as the same account).", pt: "Não há com o que comparar a unidade {drive}:. O WinRust Disk guarda os tamanhos das pastas ao examinar uma unidade (com a mesma conta).", es: "No hay con qué comparar la unidad {drive}:. WinRust Disk guarda los tamaños de las carpetas al analizar una unidad (con la misma cuenta).", de: "Für Laufwerk {drive}: gibt es nichts zu vergleichen. WinRust Disk speichert die Ordnergrößen beim Einlesen eines Laufwerks (unter demselben Konto).", fr: "Rien à comparer pour le lecteur {drive}:. WinRust Disk conserve les tailles des dossiers lorsqu’il analyse un lecteur (avec le même compte).", tw: "磁碟機 {drive}: 沒有可比較的資料。WinRust Disk 掃描磁碟機時才會保存資料夾大小（須使用同一帳戶）。", uk: "Для диска {drive}: порівнювати ні з чим. Розміри папок зберігає WinRust Disk під час читання диска (під тим самим обліковим записом)."));
        return false;
    };
    let out = match scan_detailed(drive) { Ok(o) => o, Err(e) => { eprintln!("{e}"); return false } };
    for issue in &out.issues { eprintln!("{}", issue.message()); }
    let scan = Scan::new(&out.recs);
    let rel = root.get(3..).unwrap_or("");
    let rows = below(growth::compare(&old, &scan, ROOT), rel);
    if as_json { println!("{}", json(drive, old.time, &rows, top)); return true; }
    let date = when::short_date(old.time);
    println!("{}", tf!("{root}: изменения с {date} (папок: {0})", "{root}: changes since {date} (folders: {0})", pt: "{root}: mudanças desde {date} (pastas: {0})", es: "{root}: cambios desde {date} (carpetas: {0})", de: "{root}: Änderungen seit {date} (Ordner: {0})", fr: "{root} : changements depuis le {date} (dossiers : {0})", tw: "{root}：自 {date} 起的變化（資料夾：{0}）", uk: "{root}: зміни від {date} (папок: {0})", rows.len()));
    for c in rows.iter().take(top) {
        let mark = if c.rest { "  *" } else { "" };
        println!("{:>11}  {:>10}  {drive}:\\{}{mark}", signed(c.diff()), human(c.now), c.path);
    }
    if rows.len() > top { println!("… +{} (--top N)", rows.len() - top); }
    if rows.iter().take(top).any(|c| c.rest) { println!("\n{}", t!("* без папок с отдельными строками", "* without the folders that have rows of their own", pt: "* sem as pastas que têm linha própria", es: "* sin las carpetas que tienen fila propia", de: "* ohne die Ordner mit eigener Zeile", fr: "* sans les dossiers qui ont leur propre ligne", tw: "* 不含另外列出的資料夾", uk: "* без папок з окремими рядками")); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(path: &str, then: Option<u64>, now: u64) -> Change { Change { id: None, path: path.into(), then, now, rest: false } }

    #[test]
    fn a_folder_keeps_only_its_own_lines() {
        let all = || vec![row(r"Users\me\Videos", None, 9), row(r"Users\mel", Some(1), 2), row("", Some(5), 6)];
        assert_eq!(below(all(), "").len(), 3);
        assert_eq!(below(all(), r"users\ME").iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), [r"Users\me\Videos"]);
    }

    #[test]
    fn json_names_both_sizes() {
        let j = json('D', 7, &[row(r#"a\b"#, None, 9), row("c", Some(9), 4)], 9);
        assert_eq!(j, r#"{"drive":"D","since":7,"count":2,"folders":[{"path":"D:\\a\\b","then":null,"now":9,"diff":9,"rest":false},{"path":"D:\\c","then":9,"now":4,"diff":-5,"rest":false}]}"#);
    }

    #[test]
    fn folders_of_a_scan_are_found_by_parent() {
        let rec = |parent, name: &str, dir, size| Rec { parent, name: name.into(), dir, alloc: size, logical: size };
        let recs = HashMap::from([(ROOT, rec(ROOT, ".", true, 0)), (10, rec(ROOT, "a", true, 0)), (11, rec(10, "f", false, 7))]);
        let s = Scan::new(&recs);
        assert_eq!((s.folders(ROOT), s.folders(10).len(), s.size(10)), (vec![(10, "a")], 0, 7));
    }
}
