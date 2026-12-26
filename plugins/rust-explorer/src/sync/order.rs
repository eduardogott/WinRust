//! The order of the comparison's rows after a click on a column header. Pure but for Windows' name order.

use super::plan::{Item, Meta, State};
use winrust_common::files::name_key;

/// The columns, as they stand in the window.
pub(crate) const NAME: usize = 0;
pub(crate) const LEFT: usize = 1;
pub(crate) const ACTION: usize = 2;
pub(crate) const RIGHT: usize = 3;
pub(crate) const STATE: usize = 4;

/// The column the rows are sorted by, and whether it goes up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Order { pub(crate) col: usize, pub(crate) asc: bool }

impl Default for Order {
    fn default() -> Self { Order { col: NAME, asc: true } }
}

impl Order {
    /// The order after a click on `col`: the same column turns round, another one starts going up.
    pub(crate) fn click(self, col: usize) -> Order { Order { col, asc: col != self.col || !self.asc } }

    /// Sorts `shown`, the numbers of `items` in the list: by the column, rows equal in it by name. The items stay where they
    /// are, so what was chosen for one stays with it.
    pub(crate) fn sort(self, shown: &mut [usize], items: &[Item]) {
        shown.sort_by_cached_key(|&n| {
            let item = items.get(n);
            let value = item.map(|i| match self.col {
                LEFT => side(i.left),
                RIGHT => side(i.right),
                ACTION => (i.act as u64, 0, 0),
                STATE => (rank(i.state), 0, 0),
                _ => (0, 0, 0),
            });
            // folder by folder, so what is in a folder follows it
            let name: Vec<Vec<u8>> = item.map(|i| i.rel.to_string_lossy().split(['\\', '/']).map(name_key).collect()).unwrap_or_default();
            (value, name)
        });
        if !self.asc { shown.reverse(); }
    }
}

/// Nothing there, a folder, or a file by size and then date.
fn side(m: Option<Meta>) -> (u64, u64, u64) {
    match m {
        None => (0, 0, 0),
        Some(m) if m.dir => (1, 0, 0),
        Some(m) => (2, m.size, m.time),
    }
}

fn rank(s: State) -> u64 {
    match s {
        State::OnlyLeft => 0,
        State::OnlyRight => 1,
        State::NewerLeft => 2,
        State::NewerRight => 3,
        State::Differs => 4,
        State::Same => 5,
        State::Kind => 6,
        State::Unknown(why) => 7 + why as u64,
    }
}

/// The rows where the items of `keep` are now; those no longer shown are left out.
pub(crate) fn rows_of(shown: &[usize], keep: &[usize]) -> Vec<usize> {
    let keep: std::collections::HashSet<usize> = keep.iter().copied().collect();
    shown.iter().enumerate().filter(|(_, n)| keep.contains(n)).map(|(row, _)| row).collect()
}

#[cfg(test)]
mod tests {
    use super::{*, super::plan::Act};

    fn item(rel: &str, left: Option<u64>, state: State, act: Act) -> Item {
        Item { rel: rel.into(), left: left.map(|size| Meta { dir: false, size, time: 0 }), right: None, state, act }
    }
    fn names(items: &[Item], order: Order) -> Vec<String> {
        let mut shown: Vec<usize> = (0..items.len()).collect();
        order.sort(&mut shown, items);
        shown.iter().map(|&n| items[n].rel.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn names_are_natural_without_case_and_a_folder_keeps_its_files() {
        let v: Vec<Item> = ["file10", r"a b\x", "File2", r"a\y", "a"].iter().map(|n| item(n, None, State::Same, Act::Nothing)).collect();
        assert_eq!(names(&v, Order::default()), ["a", r"a\y", r"a b\x", "File2", "file10"]);
        assert_eq!(names(&v, Order { col: NAME, asc: false }), ["file10", "File2", r"a b\x", r"a\y", "a"]);
    }

    #[test]
    fn other_columns_break_ties_by_name() {
        let v = [item("c", Some(5), State::Differs, Act::CopyLeft), item("b", None, State::OnlyRight, Act::Nothing), item("a", Some(5), State::OnlyLeft, Act::CopyRight)];
        assert_eq!(names(&v, Order { col: LEFT, asc: true }), ["b", "a", "c"]);
        assert_eq!(names(&v, Order { col: ACTION, asc: true }), ["b", "a", "c"]);
        assert_eq!(names(&v, Order { col: STATE, asc: true }), ["a", "b", "c"]);
        assert_eq!(names(&v, Order { col: RIGHT, asc: true }), ["a", "b", "c"]);
    }

    #[test]
    fn a_second_click_turns_round_and_another_column_starts_up() {
        let o = Order::default().click(NAME);
        assert_eq!(o, Order { col: NAME, asc: false });
        assert_eq!(o.click(LEFT), Order { col: LEFT, asc: true });
    }

    #[test]
    fn the_selection_goes_with_its_items() {
        assert_eq!(rows_of(&[2, 0, 1], &[0, 2]), [0, 1]);
        assert_eq!(rows_of(&[1], &[0, 1]), [0]);
    }
}
