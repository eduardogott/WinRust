//! What the second pane's list does with keys, toolbar buttons and the right mouse button.
use super::*;
use super::read::{Step, go, trail, up};
use winrust_common::shortcuts::{self as keys, Action};

/// A key press in the second pane's list, seen before anything else. False: not ours (typing a name, arrows, undo).
pub(crate) unsafe fn key(m: &MSG) -> bool {
    if !on() || m.hwnd != list_window() { return false; }
    let (h, here) = (main_window(), dir());
    if m.message == WM_CHAR && m.wParam == b'`' as usize && console_dir(&here) {
        if m.lParam & (1 << 30) == 0 { open_term(h, &here); }
        return true;
    }
    if m.message != WM_KEYDOWN && m.message != WM_SYSKEYDOWN { return false; }
    let (vk, mods) = (m.wParam as u32, keys::current_mods());
    if keys::is_modifier_vk(vk) { return false; }
    if vk == 0x1B && jobs::busy() { jobs::cancel(); return true; }
    let (paths, archive) = (selected(), arc::split(&here).is_some());
    let real = !this_pc(&here) && !archive;
    if let Some(act) = handlers::resolve_explorer_shortcut(&keys::snapshot(), vk, mods, false, this_pc(&here)) {
        match act {
            Action::ExplorerParent => up(),
            Action::ExplorerBack => trail(true),
            Action::ExplorerForward => trail(false),
            Action::ExplorerQuickLook => if let Some(p) = paths.first().filter(|p| p.is_file()) { activate(h, p.clone(), false); },
            Action::ExplorerAddress => window::ask_path(),
            Action::ExplorerProperties => if this_pc(&here) || paths.is_empty() { properties(&focused_drive().unwrap_or(here)); } else { properties_many(h, &paths); },
            Action::ExplorerRename => rename(h, &paths),
            Action::ExplorerDelete => if real && !paths.is_empty() { delete_in_background(h, &paths); },
            Action::ExplorerCopyPath => if !paths.is_empty() { let _ = sh::clip_text(h, &path_text(&paths)); },
            Action::ExplorerPasteShortcut => if real { let made = paste_shortcuts(h, &here); reload(h); pick(&made); },
            Action::ExplorerTags => if !paths.is_empty() { crate::tags::start(h, paths.clone()) },
            Action::ExplorerCompare => crate::sync::start(h, &paths),
            Action::ExplorerNewFolder => if real { create_entry(h, &here, true); },
            Action::ExplorerRefresh => read::again(list::selected_names()),
            _ => return handlers::handle_list_key(h, vk, mods), // tabs, search, the view: the window's
        }
        return true;
    }
    match (mods, vk) {
        (0 | keys::MOD_SHIFT, 0x09) => _ = other_pane(),
        (0, 0x5D) | (keys::MOD_SHIFT, 0x79) => keyboard_menu(),
        (keys::MOD_ALT, 0x26) => up(),
        (keys::MOD_SHIFT, 0x2E) => if real && !paths.is_empty() { handlers::erase(h, &paths, &here); },
        (keys::MOD_SHIFT, 0x2D) | (keys::MOD_CONTROL, 0x56) => _ = command(h, 12),
        (keys::MOD_CONTROL, 0x43 | 0x2D) => _ = command(h, 11),
        (keys::MOD_CONTROL, 0x58) => _ = command(h, 10),
        (keys::MOD_CONTROL, 0x41) => {
            let mut it: LVITEMW = std::mem::zeroed();
            (it.stateMask, it.state) = (LVIS_SELECTED, LVIS_SELECTED);
            put(m.hwnd, LVM_SETITEMSTATE, usize::MAX, &it as *const _ as isize);
        }
        _ => return false,
    }
    true
}

/// The toolbar's Cut, Copy, Paste, Rename and Delete (WM_UI 10 to 14) while this pane is the current one.
pub(crate) unsafe fn command(h: HWND, id: usize) -> bool {
    if !current() { return false; }
    let (paths, here) = (selected(), dir());
    let archive = arc::split(&here).is_some();
    match id {
        10 | 11 if !paths.is_empty() => match real_paths(&paths) { Ok(p) => _ = sh::clip_set(h, &p, id == 10 && !archive), Err(e) => warn(h, &e) },
        12 if !this_pc(&here) => { paste(h, &here); reload(h); }
        13 => rename(h, &paths),
        14 if !paths.is_empty() && !archive => delete_in_background(h, &paths),
        _ => {}
    }
    true
}

/// The shortcuts that are about two panes. False: they mean nothing now and the key is free.
pub(crate) unsafe fn action(h: HWND, act: Action) -> bool {
    match act {
        Action::ExplorerSplit => toggle(h),
        Action::ExplorerOtherPane => return other_pane(),
        Action::ExplorerCopyOther | Action::ExplorerMoveOther if on() => send_selected(h, act == Action::ExplorerMoveOther),
        _ => return false,
    }
    true
}

unsafe fn focused_drive() -> Option<PathBuf> {
    if !this_pc(&dir()) { return None; }
    list::row(put(list_window(), LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize)).map(|r| r.0)
}

unsafe fn rename(h: HWND, paths: &[PathBuf]) {
    let here = dir();
    if this_pc(&here) || arc::split(&here).is_some() { return; }
    match paths {
        [] => {}
        [one] => if let Some(name) = one.file_name() { rename_one(h, &name.to_string_lossy()) },
        many => batch::start(h, many.to_vec()),
    }
}

/// Asks for a new name of `old`, an item of the pane's folder, and gives it. The shell asks about a taken name.
pub(crate) fn rename_one(h: HWND, old: &str) {
    let here = dir();
    let from = exact::row_path(&here, old);
    let Some(new) = nameask::ask(h, old, from.is_dir()) else { return };
    let new = ui::keep_link_ext(&from, new);
    if from.file_name().is_none_or(|n| n.to_string_lossy() == new.as_str()) { return; }
    RENAMING.store(true, Relaxed);
    let (outcome, name) = desk::rename_file(h, &from, &new);
    RENAMING.store(false, Relaxed);
    if !matches!(outcome, sh::Outcome::Done) { return; } // the shell reports its failures itself
    record_rename(&from, name.as_deref());
    reload(h);
    if let Some(name) = name { pick(&[here.join(name)]); }
}

/// The "Rename" of a menu that works on the selection.
pub(crate) fn rename_first() {
    if let Some(name) = list::selected_names().first() { rename_one(main_window(), name); }
}

unsafe fn keyboard_menu() {
    let list = list_window();
    let i = put(list, LVM_GETNEXTITEM, usize::MAX, (LVNI_FOCUSED | LVNI_SELECTED) as isize);
    let mut r = RECT { left: LVIR_LABEL as i32, ..std::mem::zeroed() };
    let seen = i >= 0 && put(list, LVM_GETITEMRECT, i as usize, &mut r as *mut _ as isize) != 0;
    let mut at = if seen { POINT { x: r.left, y: r.bottom } } else { POINT { x: ui::sc(8), y: ui::sc(40) } };
    ClientToScreen(list, &mut at);
    menu(i, at);
}

/// The menu for row `i` (-1: none) at the screen point `at`.
pub(super) unsafe fn menu(i: isize, at: POINT) {
    let (h, here, paths) = (main_window(), dir(), selected());
    if !paths.is_empty() { return item_menu(h, &here, &paths, Some(at)); }
    let drive = focused_drive().filter(|_| i >= 0);
    let m = CreatePopupMenu();
    let can_new = can_create_in(&here);
    let mut choices = None;
    if let Some(d) = &drive {
        menu::item(m, 1, "\u{E838}", open_label(), false);
        if d.is_absolute() { menu::item(m, 2, "\u{E8A7}", open_tab_label(), false); }
        menu::sep(m);
    } else if can_new {
        let new = CreatePopupMenu();
        choices = Some(newfile::populate(new));
        menu::submenu(m, "\u{E710}", new_label(), new);
        if sh::can_paste() { menu::item(m, 3, "\u{E77F}", ui::tip_text(ui::CMD + 2), false); }
        if wt().is_some() && console_dir(&here) { menu::item(m, 4, "\u{E756}", term_label(), false); }
        menu::sep(m);
    }
    let first = cur_dir();
    menu::item(m, 5, "\u{E72C}", ui::tip_text(ui::RELOAD), false);
    if first != here && !sh::is_portable(&first) {
        menu::item(m, 6, "\u{E8B7}", t!("Показать здесь папку первой панели", "Show the first pane's folder here", ja: "1 番目のウィンドウのフォルダーをここに表示", pt: "Mostrar aqui a pasta do primeiro painel", zh: "在此显示第一个窗格的文件夹", es: "Mostrar aquí la carpeta del primer panel", de: "Ordner des ersten Bereichs hier anzeigen", fr: "Afficher ici le dossier du premier volet", tr: "İlk bölmenin klasörünü burada göster", tw: "在此顯示第一個窗格的資料夾", uk: "Показати тут теку першої панелі"), false);
        menu::item(m, 7, "\u{E8AB}", t!("Поменять панели местами", "Swap the panes", ja: "ウィンドウを入れ替える", pt: "Trocar os painéis", zh: "交换两个窗格", es: "Intercambiar los paneles", de: "Bereiche tauschen", fr: "Échanger les volets", tr: "Bölmeleri değiştir", tw: "交換兩個窗格", uk: "Поміняти панелі місцями"), false);
    }
    menu::item(m, 8, "\u{E711}", window::close_label(), false);
    menu::sep(m);
    menu::item(m, 9, "\u{E946}", properties_label(), false);
    let id = menu::track_at(h, m, Some(at));
    match id {
        1 => if let Some(d) = drive { go(d, Step::Visit, Vec::new()) },
        2 => if let Some(d) = drive { tab_open(d) },
        3 => _ = command(h, 12),
        4 => open_term(h, &here),
        5 => read::again(list::selected_names()),
        6 => go(first, Step::Visit, Vec::new()),
        7 => { go(first, Step::Visit, Vec::new()); crate::go(h, here); }
        8 => toggle(h),
        9 => if !this_pc(&here) || drive.is_some() { properties(&drive.unwrap_or(here)) },
        id => if let Some(c) = choices { c.run(h, id); },
    }
}
