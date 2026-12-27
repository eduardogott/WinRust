//! What the commands do, whether they come from a key, a menu or a button.
use crate::names::*;
use crate::state::*;
use crate::{book, clip, edit as page, files, finder, links, outline, pictures};
use notes_core::doc::List;
use notes_core::lines::Side;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use winrust_gui::gui::*;

/// Commands that change the page.
fn on_page(id: usize) -> Option<fn(&mut notes_core::doc::Doc)> {
    Some(match id {
        UNDO => |d| _ = d.undo(),
        REDO => |d| _ = d.redo(),
        ALL => |d| d.all(),
        H0 => |d| d.heading(0),
        H1 => |d| d.heading(1),
        H2 => |d| d.heading(2),
        H3 => |d| d.heading(3),
        H4 => |d| d.heading(4),
        BULLETS => |d| d.list(List::Bullet),
        NUMBERS => |d| d.list(List::Number),
        TASKS => |d| d.list(List::Task),
        QUOTE => |d| d.quote(),
        CODE_BLOCK => |d| d.code_block(),
        RULE => |d| d.rule(),
        UP => |d| d.shift(false),
        DOWN => |d| d.shift(true),
        BOLD => |d| d.toggle("**"),
        ITALIC => |d| d.toggle("*"),
        STRIKE => |d| d.toggle("~~"),
        BRIGHT => |d| d.toggle("=="),
        CODE => |d| d.toggle("`"),
        CLEAR => |d| d.clear_marks(),
        TABLE => |d| d.table(3, 2),
        ROW_ABOVE => |d| d.edit_table(|t, at| {
            // nothing stands above the names of the columns
            at.0 = at.0.max(1);
            t.rows.insert(at.0, vec![String::new(); t.sides.len()]);
        }),
        ROW_BELOW => |d| d.edit_table(|t, at| {
            at.0 += 1;
            t.rows.insert(at.0, vec![String::new(); t.sides.len()]);
        }),
        ROW_OUT => |d| d.edit_table(|t, at| {
            t.rows.remove(at.0);
            at.0 = at.0.min(t.rows.len().saturating_sub(1));
        }),
        COL_LEFT => |d| d.edit_table(|t, at| t.add_column(at.1)),
        COL_RIGHT => |d| d.edit_table(|t, at| {
            at.1 += 1;
            t.add_column(at.1);
        }),
        COL_OUT => |d| d.edit_table(|t, at| {
            t.remove_column(at.1);
            at.1 = at.1.min(t.sides.len().saturating_sub(1));
        }),
        SIDE_LEFT => |d| d.column_side(Side::Left),
        SIDE_MIDDLE => |d| d.column_side(Side::Middle),
        SIDE_RIGHT => |d| d.column_side(Side::Right),
        _ => return None,
    })
}

pub fn command(id: usize) {
    if let Some(f) = on_page(id) { return edit(f) }
    match id {
        NEW => links::new(),
        NEW_FOLDER => book::new_folder(false),
        NEW_BOOK => book::new_folder(true),
        OPEN => files::ask_open(),
        SAVE => _ = files::save(),
        SAVE_AS => _ = files::save_as(),
        EXPORT => files::export(),
        FOLDER => book::move_home(),
        RENAME => book::rename(),
        REMOVE => book::remove(),
        SHOW => show_in_folder(),
        WINDOW => if let Some(p) = book::meant() { files::another(&[&p.to_string_lossy()]) },
        EXIT => _ = unsafe { PostMessageW(main_h(), WM_CLOSE, 0, 0) },
        CUT => clip::cut(),
        COPY => _ = clip::copy(),
        PASTE => if with(|a| a.open) == Some(true) { clip::paste() },
        FIND => finder::show(),
        NEXT => finder::step(true),
        BEFORE => finder::step(false),
        REPLACE_ONE => finder::replace(false),
        REPLACE_ALL => finder::replace(true),
        CASE | WORD => finder::toggle(id),
        CLOSE_FIND => finder::close(),
        SEARCH => book::to_search(),
        LINK => links::ask(),
        PICTURE => if with(|a| a.open) == Some(true) { pictures::ask() },
        SOURCE => {
            with(|a| {
                a.doc.source = !a.doc.source;
                let (c, s) = (a.doc.caret, a.doc.anchor);
                a.doc.put(s, false);
                a.doc.put(c, true);
                a.view.follow(&a.doc);
            });
            fresh();
        }
        CONTENTS => outline::toggle(),
        GO_ON => outline::ask(),
        BIGGER => page::zoom(|z| z + 0.1),
        SMALLER => page::zoom(|z| z - 0.1),
        REAL => page::zoom(|_| 1.0),
        _ => {}
    }
}

fn show_in_folder() {
    let p = with(|a| a.book).unwrap_or(false).then(book::meant).flatten().or_else(|| with(|a| a.path.clone()).flatten());
    let Some(p) = p else { return };
    let args = w(&format!("/select,\"{}\"", p.display()));
    unsafe { ShellExecuteW(main_h(), std::ptr::null(), w("explorer.exe").as_ptr(), args.as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// What can be done now.
pub fn usable(a: &App, id: usize) -> bool {
    let (undo, redo) = a.doc.can();
    match id {
        NEW | OPEN | EXIT | NEW_FOLDER | NEW_BOOK | FOLDER | CONTENTS | SEARCH | BIGGER | SMALLER | REAL | RENAME | REMOVE | SHOW => true,
        _ if !a.open => false,
        UNDO => undo,
        REDO => redo,
        SAVE => a.doc.changed(),
        CUT | COPY => !a.doc.selected().is_empty(),
        ROW_ABOVE | ROW_BELOW | ROW_OUT | COL_LEFT | COL_RIGHT | COL_OUT | SIDE_LEFT | SIDE_MIDDLE | SIDE_RIGHT => a.doc.in_table().is_some(),
        _ => true,
    }
}

/// What the caret is in, for the buttons and the ticks in the menus.
pub fn pressed(a: &App, id: usize) -> bool {
    use notes_core::inline::What;
    use notes_core::lines::{Kind, Mark};
    if !a.open { return id == CONTENTS && a.pane() }
    let l = a.doc.lines()[a.doc.line_of(a.doc.caret)];
    let is = |w: What| a.doc.within(|x| *x == w).is_some();
    match id {
        SOURCE => a.doc.source,
        CONTENTS => a.pane(),
        CASE => a.how.case,
        WORD => a.how.word,
        BOLD => is(What::Strong),
        ITALIC => is(What::Emph),
        STRIKE => is(What::Strike),
        BRIGHT => is(What::Bright),
        CODE => is(What::Code),
        LINK => a.doc.link().is_some(),
        H1..=H4 => l.kind == Kind::Head((id - H0) as u8),
        BULLETS => l.mark == Mark::Bullet,
        NUMBERS => matches!(l.mark, Mark::Number(_)),
        TASKS => matches!(l.mark, Mark::Task(..)),
        QUOTE => l.quote > 0,
        CODE_BLOCK => matches!(l.kind, Kind::Code | Kind::Fence),
        _ => false,
    }
}
