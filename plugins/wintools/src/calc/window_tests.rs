//! The graph and date modes in a real window.
use super::ui::{Mode, item, proc, set_mode};
use super::{date_view, graph_view};
use crate::gui::*;
use crate::testing::{alone, pump, shot};

#[test]
fn graph_and_date_modes() {
    let _one = alone();
    let h = window("wintools-calc-test", "calc", 560, 500, proc, MAIN, 0);
    // Wine's text shaper crashes on some Cyrillic letters in an edit control: statics show the same words here
    for id in [date_view::FIRST + 2, date_view::FIRST + 7] {
        unsafe { DestroyWindow(item(id)) };
        ctl(h, "STATIC", "", 0, 0, id);
    }
    prepare(h);
    unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
    set_mode(h, Mode::Graph);
    for (i, f) in ["1/x", "x^2/4", "tan(x)", "x+"].iter().enumerate() {
        set_text(item(graph_view::FORMULA0 + i), f);
    }
    let canvas = item(graph_view::FORMULA0 + graph_view::COUNT + 1);
    pump(|| true);
    send(canvas, WM_MOUSEMOVE, 0, (200 << 16) | 250);
    pump(|| true);
    shot(h, "calc-graph.bmp");
    send(canvas, WM_KEYDOWN, VK_ADD as usize, 0);
    send(canvas, WM_KEYDOWN, VK_HOME as usize, 0);
    set_mode(h, Mode::Date);
    set_text(item(date_view::FIRST), "2026-01-10");
    set_text(item(date_view::FIRST + 1), "2027-03-15");
    set_text(item(date_view::FIRST + 4), "2");
    pump(|| true);
    assert!(text(item(date_view::FIRST + 2)).contains("429"), "{}", text(item(date_view::FIRST + 2)));
    assert!(text(item(date_view::FIRST + 7)).starts_with("2026-03-10"), "{}", text(item(date_view::FIRST + 7)));
    shot(h, "calc-date.bmp");
    set_mode(h, Mode::Scientific);
    pump(|| true);
    shot(h, "calc-scientific.bmp");
    unsafe { DestroyWindow(h) };
    pump(|| true);
}
