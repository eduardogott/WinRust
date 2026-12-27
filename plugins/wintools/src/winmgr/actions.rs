//! What the buttons, the shortcuts and the tray do.
use super::change::{self, Fail};
use super::format::{self, Saved};
use super::sys;
use super::ui::{self, item};
use super::view::{self, say, tell};
use super::{LAST, LATE, layouts, opacity, options, own, refresh, save_options, start};
use crate::gui::*;
use std::cell::RefCell;
use winrust_common::{shortcuts::Action, t, tf};

/// Windows of started programs are waited for this many times, `LATE_EVERY` apart.
const LATE_TRIES: u32 = 10;
const LATE_EVERY: u32 = 1500;
/// `windows-sys` lacks this one.
const TBM_GETPOS: u32 = WM_USER;

thread_local! {
    /// Saved windows whose program was just started, the windows already used, and the tries left.
    static PENDING: RefCell<(Vec<Saved>, Vec<isize>, u32)> = const { RefCell::new((Vec::new(), Vec::new(), 0)) };
}

fn words(f: Fail) -> String {
    match f {
        Fail::Denied => t!("Это окно запущено с правами администратора: обычная программа изменить его не может.", "This window runs as administrator: a normal program cannot change it.", pt: "Esta janela é de administrador: um programa normal não pode alterá-la.", es: "Esta ventana es de administrador: un programa normal no puede cambiarla.", de: "Dieses Fenster läuft als Administrator: Ein normales Programm kann es nicht ändern.", fr: "Cette fenêtre est ouverte en administrateur : un programme normal ne peut pas la modifier.", tw: "此視窗以系統管理員身分執行：一般程式無法變更它。", uk: "Це вікно запущене з правами адміністратора: звичайна програма не може його змінити.").into(),
        Fail::Hung => t!("Программа этого окна не отвечает.", "The program of this window is not responding.", pt: "O programa desta janela não está respondendo.", es: "El programa de esta ventana no responde.", de: "Das Programm dieses Fensters reagiert nicht.", fr: "Le programme de cette fenêtre ne répond pas.", tw: "此視窗的程式沒有回應。", uk: "Програма цього вікна не відповідає.").into(),
        Fail::Gone => t!("Этого окна больше нет.", "That window is gone.", pt: "A janela não existe mais.", es: "Esa ventana ya no existe.", de: "Dieses Fenster gibt es nicht mehr.", fr: "Cette fenêtre n’existe plus.", tw: "該視窗已不存在。", uk: "Цього вікна вже немає.").into(),
        Fail::Layered => t!("Это окно рисует прозрачность само, его не трогаем.", "This window draws its own transparency; it is left alone.", pt: "Esta janela desenha a própria transparência; não é alterada.", es: "Esta ventana dibuja su propia transparencia; no se toca.", de: "Dieses Fenster zeichnet seine Transparenz selbst und bleibt unberührt.", fr: "Cette fenêtre gère elle-même sa transparence ; elle n’est pas modifiée.", tw: "此視窗自行繪製透明效果，保持原狀。", uk: "Це вікно малює прозорість саме, його не чіпаємо.").into(),
        Fail::OwnTop => t!("Это окно само держится поверх всех (настройка программы).", "This window keeps itself on top (a setting of its program).", pt: "Esta janela já fica no topo por conta própria.", es: "Esta ventana ya se mantiene encima por sí misma.", de: "Dieses Fenster hält sich selbst im Vordergrund.", fr: "Cette fenêtre reste d’elle-même au premier plan.", tw: "此視窗本身就保持在最上層。", uk: "Це вікно саме тримається поверх усіх.").into(),
        Fail::Other(code) => std::io::Error::from_raw_os_error(code as i32).to_string(),
    }
}

/// The window a shortcut means: the one in front, or the window a dialog in front belongs to.
fn active() -> Option<HWND> {
    let h = unsafe { GetForegroundWindow() };
    sys::ordinary(h, own()).or_else(|| sys::ordinary(unsafe { GetAncestor(h, GA_ROOTOWNER) }, own())).map(|w| w.hwnd())
}

fn no_window() -> &'static str {
    t!("Нет подходящего окна.", "No window that can be changed is active.", pt: "Nenhuma janela que possa ser alterada está ativa.", es: "No hay ninguna ventana activa que se pueda cambiar.", de: "Kein änderbares Fenster ist aktiv.", fr: "Aucune fenêtre modifiable n’est active.", tw: "沒有可變更的使用中視窗。", uk: "Немає відповідного вікна.")
}

/// Pins or unpins `target`, checked again: it may have become something else since it was listed.
pub fn pin(h: HWND, target: HWND) {
    if !change::is_pinned(target as isize) && sys::ordinary(target, own()).is_none() {
        return tell(h, no_window());
    }
    match change::toggle_pin(target) {
        Ok(true) => say(h, t!("Окно закреплено поверх всех.", "The window stays on top now.", pt: "A janela agora fica no topo.", es: "La ventana queda encima.", de: "Das Fenster bleibt jetzt im Vordergrund.", fr: "La fenêtre reste au premier plan.", tw: "視窗現在保持在最上層。", uk: "Вікно закріплене поверх усіх.")),
        Ok(false) => say(h, t!("Окно больше не поверх всех.", "The window is no longer on top.", pt: "A janela não fica mais no topo.", es: "La ventana ya no queda encima.", de: "Das Fenster ist nicht mehr im Vordergrund.", fr: "La fenêtre n’est plus au premier plan.", tw: "視窗不再保持在最上層。", uk: "Вікно більше не поверх усіх.")),
        Err(f) => tell(h, &words(f)),
    }
    refresh(h);
}

fn fade(h: HWND, target: HWND, percent: u8) {
    match change::set_opacity(target, percent) {
        Ok(()) => say(h, ""),
        Err(f) => tell(h, &words(f)),
    }
}

/// The slider moved.
pub fn slid(h: HWND) {
    let Some(target) = view::chosen(h) else { return };
    let percent = send(item(h, ui::SLIDER), TBM_GETPOS, 0, 0).clamp(0, 100) as u8;
    view::opacity(h, percent);
    if sys::ordinary(target, own()).is_some() {
        fade(h, target, percent);
        view::windows(h);
    }
}

pub fn hotkey(h: HWND, a: Action) {
    if a == Action::WindowRestoreLayout {
        return match layouts::load() {
            Ok((f, _)) if !f.last.is_empty() => restore(h, &f.last),
            Ok(_) => tell(h, t!("Расположений окон ещё нет.", "No window layout has been saved yet.", pt: "Nenhuma disposição salva ainda.", es: "Aún no hay disposiciones guardadas.", de: "Noch keine Anordnung gespeichert.", fr: "Aucune disposition enregistrée.", tw: "尚未儲存任何視窗配置。", uk: "Розташувань вікон ще немає.")),
            Err(e) => tell(h, &format!("{}: {e}", view::cannot_read())),
        };
    }
    let Some(target) = active() else { return tell(h, no_window()) };
    LAST.set(target as isize);
    if a == Action::WindowPin {
        return pin(h, target);
    }
    let next = opacity::step(change::opacity_of(target), a == Action::WindowMoreOpaque);
    fade(h, target, next);
    refresh(h);
    view::selected_changed(h);
}

fn save(h: HWND) {
    let count = layouts::load().map_or(0, |f| f.0.layouts.len());
    let number = count + 1;
    let suggested = view::chosen_layout(h).unwrap_or_else(|| tf!("Расположение {number}", "Layout {number}", pt: "Disposição {number}", es: "Disposición {number}", de: "Anordnung {number}", fr: "Disposition {number}", tw: "配置 {number}", uk: "Розташування {number}"));
    let title = t!("Название расположения", "Name of the layout", pt: "Nome da disposição", es: "Nombre de la disposición", de: "Name der Anordnung", fr: "Nom de la disposition", tw: "配置名稱", uk: "Назва розташування");
    let Some(name) = prompt(h, title, &suggested).and_then(|n| format::name(&n)) else { return };
    let (exists, full) = match layouts::load() {
        Ok((f, _)) => (f.find(&name).is_some(), f.layouts.len() >= format::MOST_LAYOUTS),
        Err(e) => return say(h, &format!("{}: {e}", view::cannot_read())),
    };
    if exists && !confirm(h, &tf!("Заменить расположение «{name}»?", "Replace the layout \"{name}\"?", pt: "Substituir a disposição \"{name}\"?", es: "¿Reemplazar la disposición «{name}»?", de: "Anordnung „{name}“ ersetzen?", fr: "Remplacer la disposition « {name} » ?", tw: "要取代配置「{name}」嗎？", uk: "Замінити розташування «{name}»?")) {
        return;
    }
    if !exists && full {
        return say(h, t!("Слишком много расположений: удалите ненужные.", "Too many layouts: delete some first.", pt: "Disposições demais: exclua algumas.", es: "Demasiadas disposiciones: elimine algunas.", de: "Zu viele Anordnungen: Löschen Sie zuerst welche.", fr: "Trop de dispositions : supprimez-en d’abord.", tw: "配置太多：請先刪除一些。", uk: "Забагато розташувань: видаліть непотрібні."));
    }
    let layout = layouts::capture(name, own());
    let n = layout.windows.len();
    if n == 0 {
        return say(h, t!("Нет окон, которые можно сохранить.", "There is no window to save.", pt: "Não há janela para salvar.", es: "No hay ventanas que guardar.", de: "Es gibt kein Fenster zu speichern.", fr: "Aucune fenêtre à enregistrer.", tw: "沒有可儲存的視窗。", uk: "Немає вікон, які можна зберегти."));
    }
    let done = layouts::change(|f| {
        f.put(layout);
    });
    view::layouts(h);
    match done {
        Ok(()) => say(h, &tf!("Сохранено окон: {n}.", "Windows saved: {n}.", pt: "Janelas salvas: {n}.", es: "Ventanas guardadas: {n}.", de: "Gespeicherte Fenster: {n}.", fr: "Fenêtres enregistrées : {n}.", tw: "已儲存 {n} 個視窗。", uk: "Збережено вікон: {n}.")),
        Err(e) => say(h, &format!("{}: {e}", view::cannot_read())),
    }
}

fn report(h: HWND, placed: usize, missing: usize, denied: usize, failed: usize) {
    let mut s = tf!("Окон на месте: {placed}.", "Windows put back: {placed}.", pt: "Janelas repostas: {placed}.", es: "Ventanas repuestas: {placed}.", de: "Zurückgesetzte Fenster: {placed}.", fr: "Fenêtres replacées : {placed}.", tw: "已復位 {placed} 個視窗。", uk: "Вікон на місці: {placed}.");
    if missing > 0 {
        s += &tf!(" Не открыто: {missing}.", " Not open: {missing}.", pt: " Não abertas: {missing}.", es: " No abiertas: {missing}.", de: " Nicht geöffnet: {missing}.", fr: " Non ouvertes : {missing}.", tw: " 未開啟：{missing}。", uk: " Не відкрито: {missing}.");
    }
    if denied > 0 {
        s += &tf!(" Окна администратора (не изменить): {denied}.", " Administrator windows (cannot be moved): {denied}.", pt: " De administrador (não podem ser movidas): {denied}.", es: " De administrador (no se pueden mover): {denied}.", de: " Administratorfenster (nicht verschiebbar): {denied}.", fr: " Fenêtres administrateur (non déplaçables) : {denied}.", tw: " 系統管理員視窗（無法移動）：{denied}。", uk: " Вікна адміністратора (не перемістити): {denied}.");
    }
    if failed > 0 {
        s += &tf!(" Не удалось: {failed}.", " Failed: {failed}.", pt: " Falharam: {failed}.", es: " Fallaron: {failed}.", de: " Fehlgeschlagen: {failed}.", fr: " Échecs : {failed}.", tw: " 失敗：{failed}。", uk: " Не вдалося: {failed}.");
    }
    if missing > 0 || denied > 0 || failed > 0 {
        tell(h, &s);
    } else {
        say(h, &s);
    }
}

pub fn restore(h: HWND, name: &str) {
    let layout = match layouts::load() {
        Ok((f, _)) => f.find(name).map(|i| f.layouts[i].clone()),
        Err(e) => return tell(h, &format!("{}: {e}", view::cannot_read())),
    };
    let Some(layout) = layout else { return };
    // only which one was used last: a failure here loses nothing
    let _ = layouts::change(|f| f.last = layout.name.clone());
    let r = layouts::restore(&layout.windows, &[], own());
    report(h, r.placed, r.missing.len(), r.denied, r.failed);
    PENDING.take();
    unsafe { KillTimer(h, LATE) };
    if options().missing {
        let started: Vec<String> = layouts::to_start(&r.missing, own()).into_iter().filter(|exe| {
            let path = std::path::Path::new(exe);
            path.is_file() && winrust_common::launch::executable_args(path, &[])
        }).map(|e| e.to_lowercase()).collect();
        if !started.is_empty() {
            let wanted = r.missing.into_iter().filter(|s| started.contains(&s.exe.to_lowercase())).collect();
            PENDING.set((wanted, r.used, LATE_TRIES));
            unsafe { SetTimer(h, LATE, LATE_EVERY, None) };
        }
    }
    view::layouts(h);
    refresh(h);
}

/// Puts the windows of the programs just started where they belong, as they appear.
pub fn late(h: HWND) {
    let (wanted, used, tries) = PENDING.take();
    let r = layouts::restore(&wanted, &used, own());
    if r.missing.is_empty() || tries <= 1 {
        unsafe { KillTimer(h, LATE) };
    } else {
        PENDING.set((r.missing, r.used, tries - 1));
    }
}

fn delete(h: HWND) {
    let Some(name) = view::chosen_layout(h) else { return };
    if !confirm(h, &tf!("Удалить расположение «{name}»?", "Delete the layout \"{name}\"?", pt: "Excluir a disposição \"{name}\"?", es: "¿Eliminar la disposición «{name}»?", de: "Anordnung „{name}“ löschen?", fr: "Supprimer la disposition « {name} » ?", tw: "要刪除配置「{name}」嗎？", uk: "Видалити розташування «{name}»?")) {
        return;
    }
    if let Err(e) = layouts::change(|f| f.remove(&name)) {
        say(h, &format!("{}: {e}", view::cannot_read()));
    }
    view::layouts(h);
}

fn checked(h: HWND, id: usize) -> bool {
    send(item(h, id), BM_GETCHECK, 0, 0) == 1
}

pub fn command(h: HWND, id: usize) {
    match id {
        ui::PIN => {
            if let Some(target) = view::chosen(h) {
                pin(h, target);
                view::selected_changed(h);
            }
        }
        ui::HIDE => unsafe { _ = PostMessageW(h, WM_CLOSE, 0, 0) },
        ui::SAVE => save(h),
        ui::RESTORE => {
            if let Some(name) = view::chosen_layout(h) {
                restore(h, &name);
            }
        }
        ui::DELETE => delete(h),
        ui::FRAMES | ui::MISSING => {
            let mut o = options();
            (o.frames, o.missing) = (checked(h, ui::FRAMES), checked(h, ui::MISSING));
            save_options(o);
            refresh(h);
        }
        ui::AUTOSTART => {
            if !start::set(checked(h, ui::AUTOSTART)) {
                say(h, t!("Не удалось изменить автозапуск.", "Starting with Windows could not be changed.", pt: "Não foi possível alterar o início com o Windows.", es: "No se pudo cambiar el inicio con Windows.", de: "Der Autostart konnte nicht geändert werden.", fr: "Impossible de modifier le démarrage avec Windows.", tw: "無法變更開機啟動設定。", uk: "Не вдалося змінити автозапуск."));
                send(item(h, ui::AUTOSTART), BM_SETCHECK, start::on() as usize, 0);
            }
        }
        ui::QUIT => unsafe { _ = DestroyWindow(h) },
        _ => {}
    }
}

pub fn notify(h: HWND, lp: LPARAM) {
    match notification(lp) {
        (ui::LIST, LVN_ITEMCHANGED) => view::selected_changed(h),
        (ui::LIST, NM_DBLCLK) => command(h, ui::PIN),
        (ui::LAYOUTS, NM_DBLCLK) => command(h, ui::RESTORE),
        (ui::LAYOUTS, LVN_KEYDOWN) => {
            if unsafe { (*(lp as *const NMLVKEYDOWN)).wVKey } == VK_DELETE {
                delete(h);
            }
        }
        _ => {}
    }
}
