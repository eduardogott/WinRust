//! "Last hour" on the Performance page: opening it, choosing a moment with the mouse or the keys.
use crate::{data::hour::SPAN, draw::{hour_layout, hour_time}};
use super::*;

impl App {
    pub(super) fn toggle_hour(&self) {
        {
            let mut ui = self.ui.borrow_mut();
            ui.hour = if ui.hour.is_some() { None } else { Some(None) };
            ui.scroll = 0.0;
            ui.drag = None;
        }
        self.invalidate();
    }

    /// A click on a graph keeps that moment; a click on the kept one lets it go.
    pub(super) fn hour_click(&self, x: i32, y: i32) -> bool {
        let now = self.data.borrow().now();
        let mut ui = self.ui.borrow_mut();
        let (Some(pinned), Some(lay)) = (ui.hour, &ui.lay) else { return false };
        if ui.page != Page::Performance || !lay.perf_main.contains(x, y) {
            return false;
        }
        let graphs = hour_layout(lay.perf_main, self.scale).graphs;
        if let Some((_, graph)) = graphs.iter().find(|g| g.0.contains(x, y) || g.1.contains(x, y)) {
            let at = hour_time(*graph, x, now);
            let near = |a: f64| (a - at).abs() * f64::from(graph.w()) / SPAN < 4.0 * self.scale;
            ui.hour = Some(if pinned.is_some_and(near) { None } else { Some(at) });
        }
        true
    }

    /// H opens it; inside, ← → Home End choose a moment and Esc goes back.
    pub(super) fn hour_key(&self, vk: u32, plain: bool) -> bool {
        if !plain {
            return false;
        }
        let open = self.ui.borrow().hour;
        if vk == 'H' as u32 || (open == Some(None) && vk == VK_ESCAPE as u32) {
            self.toggle_hour();
            return true;
        }
        let Some(pinned) = open else { return false };
        let chosen = {
            let d = self.data.borrow();
            let points = &d.hour.points;
            let Some(end) = points.len().checked_sub(1) else { return false };
            let i = pinned.and_then(|at| d.hour.nearest(at)).unwrap_or(end);
            match vk as i32 {
                VK_LEFT => Some(points[i.saturating_sub(1)].at),
                VK_RIGHT => Some(points[(i + 1).min(end)].at),
                VK_HOME => Some(points[0].at),
                VK_END => Some(points[end].at),
                VK_ESCAPE => None,
                _ => return false,
            }
        };
        self.ui.borrow_mut().hour = Some(chosen);
        self.invalidate();
        true
    }
}
