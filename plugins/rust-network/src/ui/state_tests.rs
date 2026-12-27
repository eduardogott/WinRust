use super::*;
use crate::firewall::Health;

fn conn(pid: u32, remote: &str) -> Conn {
    Conn { tcp: true, v6: false, local: "10.0.0.2:5".parse().unwrap(), remote: Some(remote.parse().unwrap()), state: 5, pid }
}

fn program(name: &str, conns: Vec<Conn>) -> Program {
    Program { key: name.into(), name: format!("{name}.exe"), path: Some(format!(r"C:\{name}.exe")), conns, rate: None }
}

fn block(path: &str, both: bool) -> Block {
    Block { path: path.into(), out: true, inbound: both, gone: false }
}

fn state(programs: Vec<Program>) -> State {
    let mut s = State::new();
    let firewall = Firewall { health: Health::Works, blocks: vec![block(r"c:\B.EXE", true), block(r"C:\a.exe", false)] };
    s.take(Snapshot { programs, hosts: Hosts::new(), firewall, speed: false, usage: vec![] });
    s
}

#[test]
fn the_choice_follows_its_program_and_never_moves_to_another() {
    let mut s = state(vec![program("b", vec![conn(1, "1.1.1.1:80"), conn(1, "2.2.2.2:80")]), program("c", vec![conn(2, "3.3.3.3:80")])]);
    s.arrange("", false);
    s.choose_program(Some(0));
    s.arrange("", false);
    s.choose_conn(Some(1));
    assert_eq!(s.arrange("", false), [(2, Some(0)), (2, Some(1)), (2, None)]);

    // a new program sorts before it, and the first connection is gone
    s.programs = vec![program("c", vec![conn(2, "3.3.3.3:80")]), program("a", vec![conn(3, "4.4.4.4:80")]), program("b", vec![conn(1, "2.2.2.2:80")])];
    assert_eq!(s.arrange("", false)[..2], [(3, Some(1)), (1, Some(0))]);
    assert_eq!((s.chosen().unwrap().key.as_str(), s.chosen_conn().unwrap().remote), ("b", Some("2.2.2.2:80".parse().unwrap())));

    // the program ends: nothing is chosen, so "Block" cannot hit its neighbour
    s.programs.pop();
    assert_eq!(s.arrange("", false)[..2], [(2, None), (0, None)]);
    assert!(s.chosen().is_none() && s.chosen_conn().is_none());
}

#[test]
fn a_program_is_blocked_only_by_both_rules() {
    let s = state(vec![program("a", vec![]), program("b", vec![])]);
    assert!(!s.blocked(&s.programs[0]) && s.blocked(&s.programs[1]));
}

#[test]
fn the_blocked_list_is_filtered_and_sorted() {
    let mut s = state(vec![]);
    let paths = |s: &State| (0..9).filter_map(|i| s.block_at(i)).map(|b| b.path.clone()).collect::<Vec<_>>();
    s.arrange("", false);
    assert_eq!(paths(&s), [r"C:\a.exe", r"c:\B.EXE"]);
    s.block_sort = (BlockCol::State, false);
    s.arrange("", false);
    assert_eq!(paths(&s), [r"c:\B.EXE", r"C:\a.exe"]);
    s.arrange("b.e", true);
    assert_eq!(paths(&s), [r"c:\B.EXE"]);
    s.choose_block(Some(0));
    assert_eq!(s.arrange("", false)[2], (2, Some(0)));
    assert!(s.chosen_block().is_some());
    s.arrange("nothing", false);
    assert!(s.chosen_block().is_none());
}

#[test]
fn typing_finds_the_next_program() {
    let c = |n| vec![conn(n, "1.1.1.1:80")];
    let mut s = state(vec![program("ab", c(1)), program("ac", c(2)), program("b", c(3))]);
    s.arrange("", false);
    assert_eq!((s.starting_with("A", 0, false), s.starting_with("a", 1, false), s.starting_with("a", 2, false), s.starting_with("x", 0, false)), (Some(0), Some(1), Some(0), None));
    assert_eq!(s.starting_with("b", 0, true), Some(1));
    assert_eq!(State::new().starting_with("a", 0, false), None);
}
