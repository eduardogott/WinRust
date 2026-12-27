//! Where the caret can stand, and how it moves.
use super::Doc;
use crate::lines::{self, Kind, Line};
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

impl Doc {
    /// Lines that have no letters of their own on the screen: the caret does not stop there.
    fn skipped(&self, i: usize) -> bool {
        !self.source && matches!(self.lines[i].kind, Kind::Under | Kind::TableRule)
    }

    /// The places a line can hold the caret at. In a table: the cells.
    fn stops(&self, l: &Line) -> Vec<(usize, usize)> {
        if self.source { return vec![(l.at, l.end)] }
        match l.kind {
            Kind::TableHead | Kind::TableRow => lines::cells(&self.text[l.body..l.tail]).into_iter().map(|(a, z)| (l.body + a, l.body + z)).collect(),
            Kind::Rule => vec![(l.end, l.end)],
            _ => vec![(l.body, l.tail)],
        }
    }

    /// The nearest place where the caret can be.
    pub fn settle(&self, at: usize, forward: bool) -> usize {
        let at = self.char_at(at);
        let mut i = self.line_of(at);
        let first = i;
        let mut forward = forward;
        while self.skipped(i) {
            if forward && i + 1 < self.lines.len() { i += 1 } else if i > 0 { (forward, i) = (false, i - 1) } else { return at }
        }
        let stops = self.stops(&self.lines[i]);
        if i != first {
            return if i > first { stops[0].0 } else { stops[stops.len() - 1].1 };
        }
        let mut best = stops[0].0;
        for &(a, z) in &stops {
            if at >= a && at <= z { return at }
            // between two cells: the way it is going
            if at > z { best = z } else if forward || best < stops[0].0 || at < stops[0].0 { return if at < stops[0].0 { stops[0].0 } else { a } } else { return best }
        }
        best
    }

    /// Across the ends of what the caret can stand in: a line, or a cell.
    fn over(&self, forward: bool) -> usize {
        let i = self.line_of(self.caret);
        let stops = self.stops(&self.lines[i]);
        let k = stops.iter().position(|s| self.caret >= s.0 && self.caret <= s.1).unwrap_or(0);
        if forward {
            if k + 1 < stops.len() { return stops[k + 1].0 }
            if i + 1 == self.lines.len() { return self.caret }
            self.settle(self.lines[i + 1].at, true)
        } else {
            if k > 0 { return stops[k - 1].1 }
            if i == 0 { return self.caret }
            self.settle(self.lines[i - 1].end, false)
        }
    }

    fn stop(&self) -> (usize, usize) {
        self.stops(&self.lines[self.line_of(self.caret)]).into_iter().find(|s| self.caret >= s.0 && self.caret <= s.1).unwrap_or((self.caret, self.caret))
    }

    /// One letter as people see it.
    pub fn beside(&self, forward: bool) -> usize {
        let (a, z) = self.stop();
        if self.caret == if forward { z } else { a } { return self.over(forward) }
        let mut c = GraphemeCursor::new(self.caret, self.text.len(), true);
        let n = if forward { c.next_boundary(&self.text, 0) } else { c.prev_boundary(&self.text, 0) };
        n.ok().flatten().unwrap_or(self.caret).clamp(a, z)
    }

    pub fn word_beside(&self, forward: bool) -> usize {
        let (a, z) = self.stop();
        if self.caret == if forward { z } else { a } { return self.over(forward) }
        if forward {
            // to the start of the next word, as Windows does it
            let t = &self.text[self.caret..z];
            let mut words = t.split_word_bound_indices().skip(1).skip_while(|(_, w)| w.trim().is_empty());
            words.next().map_or(z, |(n, _)| self.caret + n)
        } else {
            let t = &self.text[a..self.caret];
            t.split_word_bound_indices().rfind(|(_, w)| !w.trim().is_empty()).map_or(a, |(n, _)| a + n)
        }
    }

    /// The word (or the space, or the sign) at a place.
    pub fn word_at(&self, at: usize) -> (usize, usize) {
        let at = self.settle(at, true);
        let l = self.lines[self.line_of(at)];
        let (a, z) = self.stops(&l).into_iter().find(|s| at >= s.0 && at <= s.1).unwrap_or((at, at));
        let t = &self.text[a..z];
        let hit = t.split_word_bound_indices().find(|(n, w)| at < a + n + w.len()).or_else(|| t.split_word_bound_indices().next_back());
        hit.map_or((at, at), |(n, w)| (a + n, a + n + w.len()))
    }

    /// The part of the line the caret is in: for Home and End where lines are not wrapped, and for a triple click.
    pub fn line_ends(&self, at: usize) -> (usize, usize) {
        let l = &self.lines[self.line_of(at)];
        self.stops(l).into_iter().find(|s| at >= s.0 && at <= s.1).unwrap_or((l.body, l.tail))
    }

    /// The next line up or down that the caret can go to.
    pub fn line_beside(&self, i: usize, down: bool) -> Option<usize> {
        let mut i = i;
        loop {
            i = if down { i + 1 } else { i.checked_sub(1)? };
            if i >= self.lines.len() { return None }
            if !self.skipped(i) { return Some(i) }
        }
    }

    pub fn all(&mut self) {
        self.select(0, self.text.len());
    }
}
