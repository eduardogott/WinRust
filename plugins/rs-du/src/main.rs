// rs-du [X:] [--top N] [--depth D] [--logical] [--json]
// rs-du [X:] --clean --ask       numbered list by risk, asks what to clean, waits for Enter at the end (used by the topbar menu)
// rs-du [X:] --clean [--paths] [--apply [--all|--safe]]   list (or clean: default = green+yellow, --all = everything, --safe =
//                                green only); --paths adds every file and folder that would go
// rs-du [X:] --undo              what earlier cleanings put in quarantine, as a dialogue: bring it back or delete it for good
// rs-du [X:] --runs [N]          the cleanings in quarantine, 1 = the newest | the files of cleaning N
// rs-du [X:] --restore [N [--items 1,3-5]]   bring back everything | cleaning N | only these files of it
// rs-du [X:] --purge [N [--items 1,3-5]]     the same choice, deleted for good
// rs-du --dup <path> [--min 1M] [--top N] [--json]   groups of identical files below a folder or drive; only lists them
// rs-du [X:] --grew | --grew <path> [--top N] [--json]   what grew since the scan of about a week ago that WinRust Disk kept
// rs-du --keep-days N            cleanings from now on stay N days (7 at first). Those whose days are over are deleted when rs-du
//                                cleans, lists or restores, and when WinRust Disk starts (--expire)
// Without X: the quarantine commands mean all drives.
#[macro_use]
extern crate winrust_common;
mod clean;
mod dups;
mod grew;
use winrust_common::mft::*;
// Reads the NTFS MFT (see mft.rs), or walks folders on ReFS and other file systems, sums sizes up the parent chain, prints the biggest folders and files. Needs admin for the MFT (raw volume handle).
// shortcuts: on NTFS attribute lists are not followed; extension records found in the MFT are merged, but data outside the read MFT
// range can be missed (very fragmented files may be undercounted); folder index sizes are not counted.
// On the directory-walk path hard links are counted per directory entry, ReFS block clones can make allocated totals exceed physical
// usage, inaccessible folders are skipped with a warning on stderr, and reparse points are listed with zero size and not followed.
use std::{collections::{HashMap, HashSet}, env, fs, io::Write, path::{Path, PathBuf}};

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// `path_of(recs, id, _).1`, capped at `cap`, without building the path: stops walking once `cap` parts are counted.
fn depth_of(recs: &HashMap<u32, Rec>, mut id: u32, cap: usize) -> usize {
    let mut d = 0;
    while d < cap.min(MAX_CHAIN) && id != ROOT {
        d += 1;
        let Some(r) = recs.get(&id) else { break };
        id = r.parent;
    }
    // path_of adds a "?" for a chain it had to cut off
    if d == MAX_CHAIN && id != ROOT && d < cap { d += 1; }
    d
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op { Undo, Runs, Restore, Purge, Expire }

#[derive(PartialEq, Eq, Debug, Default)]
struct Args<'a> { drive: Option<char>, top: Option<usize>, depth: Option<usize>, op: Option<(Op, Option<usize>)>, items: Option<&'a str>, keep: Option<u64>, dup: Option<&'a str>, min: Option<u64>, grew: Option<Option<&'a str>> }

fn scan_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Option<Args<'a>> {
    let mut args = args.into_iter().peekable();
    let mut r = Args::default();
    while let Some(arg) = args.next() {
        match arg {
            "--top" | "--depth" => {
                let value = args.next()?.parse().ok()?;
                (if arg == "--top" { &mut r.top } else { &mut r.depth }).get_or_insert(value);
            }
            "--undo" | "--runs" | "--restore" | "--purge" | "--expire" => {
                let op = match arg { "--undo" => Op::Undo, "--runs" => Op::Runs, "--restore" => Op::Restore, "--purge" => Op::Purge, _ => Op::Expire };
                let n = args.next_if(|a| matches!(op, Op::Runs | Op::Restore | Op::Purge) && a.bytes().all(|c| c.is_ascii_digit()) && !a.is_empty());
                if r.op.is_some() { return None; }
                r.op = Some((op, match n { Some(n) => Some(n.parse().ok()?), None => None }));
            }
            "--dup" => r.dup = Some(args.next().filter(|a| !a.starts_with("--"))?),
            "--grew" => r.grew = Some(args.next_if(|a| !a.starts_with("--"))),
            "--min" => r.min = Some(dups::size(args.next()?)?),
            "--items" => r.items = Some(args.next()?),
            "--keep-days" => r.keep = Some(args.next()?.parse().ok().filter(|d| (1..=365).contains(d))?),
            "--logical" | "--json" | "--clean" | "--apply" | "--ask" | "--all" | "--safe" | "--paths" => {}
            _ => match arg.as_bytes() {
                [c, b':'] | [c, b':', b'\\' | b'/'] if c.is_ascii_alphabetic() && r.drive.is_none() => r.drive = Some(c.to_ascii_uppercase() as char),
                _ => return None,
            },
        }
    }
    // --items means nothing without a run: it must not turn into "everything"
    let items = r.items.is_none() || matches!(r.op, Some((Op::Restore | Op::Purge, Some(_))));
    // the folder of --dup says the drive; with a drive of its own or another command one of them would be ignored
    let dup = if r.dup.is_some() { r.op.is_none() && r.drive.is_none() && r.keep.is_none() } else { r.min.is_none() };
    // a folder says the drive too; `D: --grew` is the whole drive
    let grew = r.grew.is_none_or(|p| r.op.is_none() && r.dup.is_none() && r.keep.is_none() && (p.is_none() || r.drive.is_none()));
    (items && dup && grew).then_some(r)
}

fn usage() {
    eprintln!("rs-du [X:] [--top N] [--depth N] [--logical] [--json] [--clean [--paths] [--apply | --ask] [--all | --safe] | --undo | --runs [N] | --restore [N [--items 1,3-5]] | --purge [N [--items 1,3-5]] | --keep-days N | --dup <path> [--min 1M] | --grew [path]]");
}

fn main() {
    winrust_common::utf8_console();
    let a: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let flag = |f: &str| a.iter().any(|x| x == f);
    let Some(args) = scan_args(a.iter().map(String::as_str)) else {
        usage();
        std::process::exit(2);
    };
    let (drive, top, depth) = (args.drive.unwrap_or('C'), args.top.unwrap_or(20), args.depth.unwrap_or(2));
    if let Some(days) = args.keep {
        if let Err(e) = clean::set_keep_days(days) { eprintln!("{e}"); std::process::exit(1); }
        println!("{}", tf!("Карантин хранит чистки дней: {}", "The quarantine keeps cleanings for this many days: {}", ja: "隔離の保存日数: {}", pt: "Dias que a quarentena guarda cada limpeza: {}", zh: "隔离区保留天数：{}", es: "Días que la cuarentena guarda cada limpieza: {}", de: "So viele Tage bleiben Bereinigungen in Quarantäne: {}", fr: "Nombre de jours de conservation en quarantaine : {}", tr: "Karantinada saklama süresi (gün): {}", tw: "隔離區保留天數：{}", uk: "Карантин зберігає чистки днів: {}", clean::keep_days()));
        if args.op.is_none() && !flag("--clean") { return; }
    }
    if let Some(path) = args.dup {
        let Some(root) = dups::folder(path).filter(|_| !flag("--clean")) else { usage(); std::process::exit(2) };
        let ok = dups::list(&root, args.min, top, flag("--json"));
        std::process::exit(!ok as i32);
    }
    if let Some(path) = args.grew {
        let whole = format!("{drive}:");
        let Some(root) = dups::folder(path.unwrap_or(&whole)).filter(|_| !flag("--clean") && !flag("--logical")) else { usage(); std::process::exit(2) };
        std::process::exit(!grew::list(&root, top, flag("--json")) as i32);
    }
    if args.op.is_some() || flag("--clean") {
        let freed = clean::expire();
        if freed > 0 { println!("{}", tf!("Срок карантина вышел, освобождено {}", "Quarantine time was over, {} freed", ja: "隔離期限が切れたため {} を解放しました", pt: "Prazo da quarentena encerrado, {} liberados", zh: "隔离到期，已释放 {}", es: "Terminó el plazo de la cuarentena, {} liberados", de: "Quarantänezeit abgelaufen, {} freigegeben", fr: "Délai de quarantaine écoulé, {} libérés", tr: "Karantina süresi doldu, {} açıldı", tw: "隔離期限已到，已釋放 {}", uk: "Термін карантину минув, звільнено {}", human(freed))); }
    }
    if let Some((op, n)) = args.op {
        let ok = match op {
            Op::Undo => { clean::screen(args.drive); true }
            Op::Runs => clean::print_runs(args.drive, n),
            Op::Restore => clean::restore(args.drive, n, args.items),
            Op::Purge => clean::purge(args.drive, n, args.items),
            Op::Expire => true,
        };
        std::process::exit(!ok as i32);
    }
    let (logical, json) = (flag("--logical"), flag("--json"));
    let t = std::time::Instant::now();
    let out = scan_detailed(drive).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    for issue in &out.issues { eprintln!("{}", issue.message()); }
    let recs = out.recs; // warnings go to stderr, keeping --json stdout valid
    let tot = totals(&recs, logical);
    if flag("--clean") { clean::clean(&recs, &tot, drive, clean::Options { apply: flag("--apply"), ask: flag("--ask"), all: flag("--all"), safe: flag("--safe"), paths: flag("--paths") }); return; }
    let mut dirs: Vec<(u32, u64)> = vec![];
    let mut files: Vec<(u32, u64)> = vec![];
    for (&id, &s) in &tot {
        match recs.get(&id) { Some(r) if r.dir && id != ROOT => dirs.push((id, s)), Some(_) if id != ROOT => files.push((id, s)), _ => {} }
    }
    dirs.retain(|&(id, _)| depth_of(&recs, id, depth.saturating_add(1)) <= depth);
    dirs.sort_by_key(|&(_, s)| std::cmp::Reverse(s));
    files.sort_by_key(|&(_, s)| std::cmp::Reverse(s));
    let rows = |v: &[(u32, u64)]| -> Vec<(String, u64)> { v.iter().take(top).map(|&(id, s)| (path_of(&recs, id, drive).0, s)).collect() };
    let (d, f) = (rows(&dirs), rows(&files));
    if json {
        let j = |v: &[(String, u64)]| v.iter().map(|(p, s)| format!("{{\"path\":\"{}\",\"bytes\":{s}}}", json_escape(p))).collect::<Vec<_>>().join(",");
        println!("{{\"drive\":\"{drive}\",\"folders\":[{}],\"files\":[{}]}}", j(&d), j(&f));
    } else {
        println!("{}", tf!("{drive}: записей {0}, всего {1} ({2}), {3:.2} с", "{drive}: {0} records, {1} total ({2}), {3:.2}s", ja: "{drive}: {0} レコード、合計 {1} ({2})、{3:.2} 秒", pt: "{drive}: {0} registros, {1} no total ({2}), {3:.2}s", zh: "{drive}: {0} 条记录，共 {1}（{2}），{3:.2} 秒", es: "{drive}: {0} registros, {1} en total ({2}), {3:.2}s", de: "{drive}: {0} Einträge, {1} gesamt ({2}), {3:.2} s", fr: "{drive} : {0} enregistrements, {1} au total ({2}), {3 :.2}s", tr: "{drive}: {0} kayıt, toplam {1} ({2}), {3:.2} sn", tw: "{drive}: {0} 筆記錄，總計 {1}（{2}），{3:.2} 秒", uk: "{drive}: записів {0}, усього {1} ({2}), {3:.2} с", recs.len(), human(tot.get(&ROOT).copied().unwrap_or(0)), if logical { t!("логический", "logical", ja: "論理", pt: "lógico", zh: "逻辑大小", es: "lógico", de: "logisch", fr: "logique", tr: "mantıksal", tw: "邏輯大小", uk: "логічний") } else { t!("на диске", "on disk", ja: "ディスク上", pt: "no disco", zh: "占用空间", es: "en disco", de: "auf dem Datenträger", fr: "sur le disque", tr: "diskte", tw: "磁碟佔用", uk: "на диску") }, t.elapsed().as_secs_f32()));
        println!("{}", tf!("\nПапки (глубина <= {depth}):", "\nFolders (depth <= {depth}):", ja: "\nフォルダー (深さ <= {depth}):", pt: "\nPastas (profundidade <= {depth}):", zh: "\n文件夹（深度 <= {depth}）：", es: "\nCarpetas (profundidad <= {depth}):", de: "\nOrdner (Tiefe <= {depth}):", fr: "\nDossiers (profondeur <= {depth}) :", tr: "\nKlasörler (derinlik <= {depth}):", tw: "\n資料夾（深度 <= {depth}）：", uk: "\nТеки (глибина <= {depth}):"));
        for (p, s) in &d { println!("{:>10}  {p}", human(*s)); }
        println!("{}", t!("\nФайлы:", "\nFiles:", ja: "\nファイル:", pt: "\nArquivos:", zh: "\n文件：", es: "\nArchivos:", de: "\nDateien:", fr: "\nFichiers :", tr: "\nDosyalar:", tw: "\n檔案：", uk: "\nФайли:"));
        for (p, s) in &f { println!("{:>10}  {p}", human(*s)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_volume_never_falls_back_to_c() {
        assert_eq!(scan_args(["--json"]), Some(Args::default()));
        for target in ["d:", r"D:\", "d:/"] {
            assert_eq!(scan_args(["--top", "7", target, "--depth", "0", "--json"]), Some(Args { drive: Some('D'), top: Some(7), depth: Some(0), ..Default::default() }));
        }
        for target in [r"D:\folder", "1:", "D", r"\\server\share", ""] {
            assert_eq!(scan_args([target]), None);
        }
        assert_eq!(scan_args(["C:", "D:"]), None);
        assert_eq!(scan_args(["--depth", r"D:\"]), None);
    }

    #[test]
    fn quarantine_commands_take_a_run_and_items() {
        let op = |a: &[&'static str]| scan_args(a.iter().copied()).map(|r| (r.op, r.items, r.drive, r.keep));
        assert_eq!(op(&["--restore"]), Some((Some((Op::Restore, None)), None, None, None)));
        assert_eq!(op(&["--restore", "2", "--items", "1,3-5"]), Some((Some((Op::Restore, Some(2))), Some("1,3-5"), None, None)));
        assert_eq!(op(&["d:", "--purge", "1"]), Some((Some((Op::Purge, Some(1))), None, Some('D'), None)));
        assert_eq!(op(&["--purge", "D:"]), Some((Some((Op::Purge, None)), None, Some('D'), None)));
        assert_eq!(op(&["--keep-days", "14"]), Some((None, None, None, Some(14))));
        for bad in [&["--purge", "--items", "1"][..], &["--items", "1"], &["--purge", "--restore"], &["--undo", "3"], &["--keep-days", "0"], &["--keep-days", "9999"], &["--purge", "99999999999999999999999"]] {
            assert_eq!(op(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn duplicates_take_a_folder_and_a_size() {
        let dup = |a: &[&'static str]| scan_args(a.iter().copied()).map(|r| (r.dup, r.min));
        assert_eq!(dup(&["--dup", r"D:\a b", "--min", "5M", "--json"]), Some((Some(r"D:\a b"), Some(5 << 20))));
        assert_eq!(dup(&["--dup", "d:"]), Some((Some("d:"), None)));
        for bad in [&["--dup"][..], &["--dup", "--json"], &["--dup", "D:", "C:"], &["--dup", "D:", "--purge"], &["--min", "1M"], &["--dup", "D:", "--min", "x"]] { assert_eq!(dup(bad), None, "{bad:?}"); }
    }

    #[test]
    fn growth_takes_a_drive_or_a_folder() {
        let grew = |a: &[&'static str]| scan_args(a.iter().copied()).map(|r| (r.grew, r.drive));
        assert_eq!(grew(&["--grew", "--json"]), Some((Some(None), None)));
        assert_eq!(grew(&["d:", "--grew"]), Some((Some(None), Some('D'))));
        assert_eq!(grew(&["--grew", r"D:\a b"]), Some((Some(Some(r"D:\a b")), None)));
        for bad in [&["C:", "--grew", r"D:\a"][..], &["--grew", "--dup", "D:"], &["--grew", "--purge"]] { assert_eq!(grew(bad), None, "{bad:?}"); }
    }

    #[test]
    fn depth_filter_matches_path_depth() {
        let rec = |parent, name: &str| Rec { parent, name: name.into(), dir: true, alloc: 0, logical: 0 };
        // 10 -> 11 -> 12 under root, 20 has a missing parent, 30 <-> 31 is a cycle, 40 is a 200-deep chain
        let mut recs: HashMap<u32, Rec> = [(ROOT, rec(ROOT, ".")), (10, rec(ROOT, "a")), (11, rec(10, "b")), (12, rec(11, "c")),
            (20, rec(99, "x")), (30, rec(31, "p")), (31, rec(30, "q"))].into_iter().collect();
        recs.extend((0..200).map(|i| (40 + i, rec(if i == 199 { ROOT } else { 41 + i }, "n"))));
        for id in [ROOT, 10, 11, 12, 20, 30, 31, 40, 140, 239] {
            let full = path_of(&recs, id, 'C').1;
            for limit in [0, 1, 2, 3, 127, 128, 500, usize::MAX] {
                assert_eq!(depth_of(&recs, id, limit.saturating_add(1)) <= limit, full <= limit, "id {id} limit {limit}");
            }
            assert_eq!(depth_of(&recs, id, usize::MAX), full, "id {id}");
        }
    }

    fn record() -> Vec<u8> {
        let mut b = vec![0u8; 1024];
        b[..4].copy_from_slice(b"FILE");
        b[4] = 0x30; b[6] = 3; // usa at 0x30, 3 entries
        b[0x30] = 1; // seq
        b[510] = 1; b[1022] = 1;
        b[0x14] = 0x38; b[0x16] = 1; // first attr, in use
        let mut o = 0x38;
        // $FILE_NAME resident: parent=5, name "ab", Win32
        b[o..o + 4].copy_from_slice(&0x30u32.to_le_bytes());
        b[o + 4] = 0x70; b[o + 0x10..o + 0x14].copy_from_slice(&(0x42u32 + 2 * 2).to_le_bytes()); b[o + 0x14] = 0x18;
        let c = o + 0x18;
        b[c] = 5; b[c + 0x40] = 2; b[c + 0x41] = 1;
        b[c + 0x42..c + 0x46].copy_from_slice(&[b'a', 0, b'b', 0]);
        o += 0x70;
        // $DATA non-resident: alloc 8192, real 5000
        b[o..o + 4].copy_from_slice(&0x80u32.to_le_bytes());
        b[o + 4] = 0x48; b[o + 8] = 1;
        b[o + 0x28..o + 0x30].copy_from_slice(&8192u64.to_le_bytes());
        b[o + 0x30..o + 0x38].copy_from_slice(&5000u64.to_le_bytes());
        o += 0x48;
        b[o..o + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        b[0x18] = (o + 8) as u8; b[0x19] = ((o + 8) >> 8) as u8;
        b
    }

    #[test]
    fn json_escape_keeps_output_valid() {
        assert_eq!(json_escape("a\\b\"c"), "a\\\\b\\\"c");
        assert_eq!(json_escape("a\nb\tc\u{1}"), "a\\nb\\tc\\u0001");
    }

    #[test]
    fn parses_name_parent_sizes() {
        let (_, r) = parse(&mut record()).unwrap();
        assert_eq!((r.name.as_str(), r.parent, r.dir, r.alloc, r.logical), ("ab", 5, false, 8192, 5000));
    }

    #[test]
    fn torn_or_unused_records_are_rejected() {
        let mut b = record();
        b[510] = 9;
        assert!(parse(&mut b).is_none());
        let mut b = record();
        b[0x16] = 0;
        assert!(parse(&mut b).is_none());
    }

    #[test]
    fn decodes_data_runs_with_negative_offsets() {
        let mut b = vec![0u8; 256];
        b[0x14] = 0x38;
        b[0x38..0x3C].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x3C] = 0x48; b[0x40] = 1; b[0x58] = 0x40; // $DATA, non-resident, runlist at +0x40
        b[0x78..0x7F].copy_from_slice(&[0x21, 0x18, 0x34, 0x12, 0x11, 0x08, 0xFE]);
        assert_eq!(data_runs(&b).unwrap(), vec![(0x1234, 24), (0x1232, 8)]);
    }
}
