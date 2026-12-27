//! What the lists show, and which rows are chosen: by key, because the rows move with every refresh.
use super::cells::BlockCol;
use crate::{
    data::{Snapshot, model::{self, ConnCol, Hosts, ProgCol, Program, Shown}, table::Conn},
    firewall::{Firewall, rules::{self, Block}},
};
use std::{collections::HashMap, net::SocketAddr};

type ConnKey = (bool, SocketAddr, Option<SocketAddr>, u32);

pub struct State {
    pub programs: Vec<Program>,
    pub hosts: Hosts,
    pub firewall: Firewall,
    /// False until the first look at the tables is back.
    pub ready: bool,
    rows: Vec<Shown>,
    conns: Vec<usize>,
    blocks: Vec<usize>,
    pub program: Option<String>,
    conn: Option<ConnKey>,
    block: Option<String>,
    pub sort: (ProgCol, bool),
    pub conn_sort: (ConnCol, bool),
    pub block_sort: (BlockCol, bool),
    /// Lower-case path -> place in the image list.
    pub icons: HashMap<String, i32>,
    pub usage: super::usage::View,
}

/// Number of rows and the chosen row of a list.
pub type Rows = (usize, Option<usize>);

fn key(c: &Conn) -> ConnKey {
    (c.tcp, c.local, c.remote, c.pid)
}

impl State {
    pub fn new() -> Self {
        State {
            programs: vec![], hosts: Hosts::new(), firewall: Firewall::default(), ready: false, rows: vec![], conns: vec![], blocks: vec![], program: None, conn: None, block: None,
            sort: (ProgCol::Name, false), conn_sort: (ConnCol::Remote, false), block_sort: (BlockCol::Name, false), icons: HashMap::new(), usage: Default::default(),
        }
    }

    pub fn take(&mut self, s: Snapshot) {
        (self.programs, self.hosts, self.firewall, self.ready) = (s.programs, s.hosts, s.firewall, true);
        self.usage.set(s.usage);
    }

    /// Filters and sorts everything again; the new rows of the program, connection and blocked lists.
    pub fn arrange(&mut self, needle: &str, internet: bool) -> [Rows; 3] {
        self.rows = model::view(&self.programs, needle, internet, &self.hosts);
        let wall = &self.firewall;
        model::sort_programs(&self.programs, &mut self.rows, self.sort.0, self.sort.1, |p| is_blocked(wall, p));
        let chosen = self.chosen_row();
        self.conns = chosen.map_or(vec![], |i| self.rows[i].conns.clone());
        if let Some(i) = chosen {
            let conns = &self.programs[self.rows[i].program].conns;
            model::sort_conns(conns, &mut self.conns, self.conn_sort.0, self.conn_sort.1, &self.hosts);
        }
        self.arrange_blocks(needle);
        let conn = self.conn.and_then(|k| (0..self.conns.len()).find(|&i| self.conn_at(i).is_some_and(|c| key(c) == k)));
        let block = self.block.as_ref().and_then(|p| (0..self.blocks.len()).find(|&i| self.block_at(i).is_some_and(|b| rules::same_path(&b.path, p))));
        [(self.rows.len(), chosen), (self.conns.len(), conn), (self.blocks.len(), block)]
    }

    fn arrange_blocks(&mut self, needle: &str) {
        let (needle, all) = (needle.to_lowercase(), &self.firewall.blocks);
        self.blocks = (0..all.len()).filter(|&i| needle.split_whitespace().all(|word| all[i].path.to_lowercase().contains(word))).collect();
        let (by, down) = self.block_sort;
        self.blocks.sort_by_cached_key(|&i| match by {
            BlockCol::Name => (0, rules::file_name(&all[i].path).to_lowercase()),
            BlockCol::State => (if all[i].gone { 2 } else { !all[i].whole() as i32 }, all[i].path.to_lowercase()),
            BlockCol::Path => (0, all[i].path.to_lowercase()),
        });
        if down {
            self.blocks.reverse();
        }
    }

    fn chosen_row(&self) -> Option<usize> {
        let k = self.program.as_ref()?;
        self.rows.iter().position(|r| self.programs[r.program].key == *k)
    }

    pub fn row(&self, i: usize) -> Option<(&Shown, &Program)> {
        let shown = self.rows.get(i)?;
        Some((shown, self.programs.get(shown.program)?))
    }

    pub fn conn_at(&self, i: usize) -> Option<&Conn> {
        let (_, p) = self.row(self.chosen_row()?)?;
        p.conns.get(*self.conns.get(i)?)
    }

    pub fn block_at(&self, i: usize) -> Option<&Block> {
        self.firewall.blocks.get(*self.blocks.get(i)?)
    }

    /// The user chose another row (None: no row).
    pub fn choose_program(&mut self, row: Option<usize>) {
        self.program = row.and_then(|i| self.row(i)).map(|(_, p)| p.key.clone());
        self.conn = None;
    }

    pub fn choose_conn(&mut self, row: Option<usize>) {
        self.conn = row.and_then(|i| self.conn_at(i)).map(key);
    }

    pub fn choose_block(&mut self, row: Option<usize>) {
        self.block = row.and_then(|i| self.block_at(i)).map(|b| b.path.clone());
    }

    /// The program of the chosen row; None when the filter hides it or it has no connection any more.
    pub fn chosen(&self) -> Option<&Program> {
        self.row(self.chosen_row()?).map(|r| r.1)
    }

    pub fn chosen_conn(&self) -> Option<&Conn> {
        let k = self.conn?;
        (0..self.conns.len()).filter_map(|i| self.conn_at(i)).find(|c| key(c) == k)
    }

    pub fn chosen_block(&self) -> Option<&Block> {
        let p = self.block.as_ref()?;
        (0..self.blocks.len()).filter_map(|i| self.block_at(i)).find(|b| rules::same_path(&b.path, p))
    }

    pub fn blocked(&self, p: &Program) -> bool {
        is_blocked(&self.firewall, p)
    }

    /// Programs and connections in the list now.
    pub fn count(&self) -> (usize, usize) {
        (self.rows.len(), self.rows.iter().map(|r| r.conns.len()).sum())
    }

    /// The first row that starts with what was typed, looking on from `from` and around.
    pub fn starting_with(&self, text: &str, from: usize, blocks: bool) -> Option<usize> {
        let n = if blocks { self.blocks.len() } else { self.rows.len() };
        let name = |i: usize| if blocks { self.block_at(i).map(|b| rules::file_name(&b.path)) } else { self.row(i).map(|r| r.1.name.as_str()) };
        let text = text.to_lowercase();
        (0..n).map(|i| (from + i) % n).find(|&i| name(i).is_some_and(|s| s.to_lowercase().starts_with(&text)))
    }
}

fn is_blocked(wall: &Firewall, p: &Program) -> bool {
    p.path.as_ref().is_some_and(|path| wall.blocks.iter().any(|b| b.whole() && rules::same_path(&b.path, path)))
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
