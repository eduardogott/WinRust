//! Against a key of the test's own and a file in the temporary folder.
use super::*;
use crate::env::vars::Var;

pub fn sources(tag: &str) -> Sources {
    let dir = std::env::temp_dir().join(format!("winrust-env-test-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let key = |who: &str| format!(r"HKCU\Software\winrust-env-test\{}-{tag}-{who}", std::process::id());
    Sources { user: key("u"), system: key("s"), hosts: dir.join("hosts") }
}

#[test]
fn a_job_is_carried_out_and_a_change_by_another_stops_it() {
    let s = sources("apply");
    std::fs::write(&s.hosts, "127.0.0.1 localhost\r\n").unwrap();
    let first = [Var::new("A", "1", false), Var::new("B", "%A%", true)];
    let job = Job { changes: vars::diff(&[], &first), hosts: Some((hash(b"127.0.0.1 localhost\r\n"), b"127.0.0.1 localhost\r\n10.0.0.1 x\r\n".to_vec())) };
    assert_eq!(execute(&job, &s.system, &s), Ok(()));
    assert_eq!(store::read_vars(&s.system), first);
    assert_eq!(std::fs::read(&s.hosts).unwrap(), b"127.0.0.1 localhost\r\n10.0.0.1 x\r\n");
    assert_eq!(execute(&job, &s.system, &s), Err(Failure::Changed), "the old values are no longer there");
    let remove = Job { changes: vars::diff(&first, &first[1..]), hosts: None };
    assert_eq!(execute(&remove, &s.system, &s), Ok(()));
    assert_eq!(store::read_vars(&s.system), first[1..]);
    let junk = Job { changes: vec![], hosts: Some((hash(&std::fs::read(&s.hosts).unwrap()), b"do evil".to_vec())) };
    assert_eq!(execute(&junk, &s.system, &s), Err(Failure::Refused));
    store::write_vars(&s.system, &vars::diff(&first[1..], &[])).unwrap();
}

#[test]
fn the_elevated_copy_takes_only_the_file_it_was_told_about() {
    let dir = std::env::temp_dir().join(format!("winrust-env-job-{}", std::process::id()));
    std::fs::write(&dir, Job::default().to_bytes()).unwrap();
    let file = dir.to_string_lossy().into_owned();
    assert!(read_job(&file, &sha256_hex(&Job::default().to_bytes())).is_some());
    assert!(read_job(&file, &sha256_hex(b"other")).is_none());
    assert_eq!(serve(&[file]), REFUSED);
    let _ = std::fs::remove_file(dir);
}
