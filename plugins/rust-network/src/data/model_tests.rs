use super::*;

fn conn(pid: u32, remote: Option<&str>, local: u16) -> Conn {
    let state = if remote.is_some() { 5 } else { 2 };
    Conn { tcp: true, v6: false, local: format!("192.168.0.2:{local}").parse().unwrap(), remote: remote.map(|r| r.parse().unwrap()), state, pid }
}

fn owner(name: &str, path: Option<&str>, services: &str) -> Owner {
    Owner { name: name.into(), path: path.map(Into::into), services: services.into() }
}

fn sample() -> Vec<Program> {
    let host = r"C:\Windows\System32\svchost.exe";
    let owners = HashMap::from([
        (1, owner("app.exe", Some(r"C:\Apps\app.exe"), "")),
        (2, owner("app.exe", Some(r"c:\apps\APP.exe"), "")),
        (3, owner("svchost.exe", Some(host), "DNS Client")),
        (4, owner("svchost.exe", Some(host), "Windows Update")),
    ]);
    let conns = [conn(1, Some("8.8.8.8:443"), 1001), conn(2, Some("192.168.0.9:445"), 1002), conn(3, None, 53), conn(4, Some("20.1.2.3:443"), 1003), conn(4, Some("20.1.2.3:80"), 1004), conn(9, None, 7)];
    let rates = HashMap::from([(1, (10, 1)), (2, (5, 2)), (4, (7, 3))]);
    group(&conns, &owners, Some(&rates))
}

fn names(programs: &[Program], rows: &[Shown]) -> Vec<String> {
    rows.iter().map(|s| programs[s.program].name.clone()).collect()
}

#[test]
fn groups_by_exe_and_by_service() {
    let p = sample();
    assert_eq!(p.len(), 4);
    assert_eq!((p[0].name.as_str(), p[0].conns.len(), p[0].rate), ("app.exe", 2, Some((15, 3))));
    assert_eq!(p[1].name, "DNS Client (svchost.exe)");
    assert_eq!((p[2].conns.len(), p[2].rate), (2, Some((7, 3))), "the bytes of a pid count once, not per connection");
    assert_eq!((p[3].name.as_str(), &p[3].path), ("PID 9", &None));
    assert!(group(&[conn(1, None, 1)], &HashMap::new(), None)[0].rate.is_none());
}

#[test]
fn the_filter_looks_at_the_program_and_at_its_connections() {
    let p = sample();
    let hosts = Hosts::from([("20.1.2.3".parse().unwrap(), "Update.Example.com".into())]);
    let find = |needle: &str, internet| view(&p, needle, internet, &hosts);
    assert_eq!(find("", false).len(), 4);
    assert_eq!(find("  APPS ", false), [Shown { program: 0, conns: vec![0, 1] }]);
    assert_eq!(find("update.example", false), [Shown { program: 2, conns: vec![0, 1] }]);
    assert_eq!(find("svchost https", false), [Shown { program: 2, conns: vec![0] }], "one word from the program, one from the connection");
    assert_eq!(find("8.8.8.8", false), [Shown { program: 0, conns: vec![0] }]);
    assert_eq!(find("", true), [Shown { program: 0, conns: vec![0] }, Shown { program: 2, conns: vec![0, 1] }]);
    assert!(find("nothing like it", false).is_empty());
}

#[test]
fn programs_sort_by_any_column() {
    let p = sample();
    let mut rows = view(&p, "", false, &Hosts::new());
    let mut by = |c, down| {
        sort_programs(&p, &mut rows, c, down, |p| p.name == "PID 9");
        names(&p, &rows)
    };
    assert_eq!(by(ProgCol::Name, false), ["app.exe", "DNS Client (svchost.exe)", "PID 9", "Windows Update (svchost.exe)"]);
    assert_eq!(by(ProgCol::Name, true)[0], "Windows Update (svchost.exe)");
    assert_eq!(by(ProgCol::Down, true)[..2], ["app.exe", "Windows Update (svchost.exe)"]);
    assert_eq!(by(ProgCol::Count, true), ["app.exe", "Windows Update (svchost.exe)", "DNS Client (svchost.exe)", "PID 9"], "equal counts stay in the order of names");
    assert_eq!(by(ProgCol::Firewall, true)[0], "PID 9");
}

#[test]
fn connections_sort_with_the_empty_cells_last() {
    let c = [conn(1, None, 5), conn(1, Some("9.9.9.9:80"), 1), conn(1, Some("10.0.0.1:443"), 2)];
    let hosts = Hosts::from([("10.0.0.1".parse().unwrap(), "nas".into())]);
    let mut rows = vec![0, 1, 2];
    let mut by = |col, down| {
        sort_conns(&c, &mut rows, col, down, &hosts);
        rows.clone()
    };
    assert_eq!(by(ConnCol::Remote, false), [1, 2, 0], "9.9.9.9 is before 10.0.0.1: numbers, not text");
    assert_eq!(by(ConnCol::Remote, true), [2, 1, 0]);
    assert_eq!(by(ConnCol::Host, false)[0], 2);
    assert_eq!(by(ConnCol::Host, true)[0], 2);
    assert_eq!(by(ConnCol::Local, true), [0, 2, 1]);
}
