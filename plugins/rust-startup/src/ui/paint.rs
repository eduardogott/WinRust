//! What the window paints itself: the hint beside the switch, the status line, the chosen entry.
use super::{NOTE, STATE, UNREAD, details, layout};
use windows_sys::Win32::Graphics::Gdi::{DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK};
use winrust_common::{style::pal, t, tf};
use winrust_gui::{draw::{self, Font}, gui::*, theme};

pub fn tell_hint() -> &'static str {
    t!("Когда программа добавит себя в автозагрузку, появится небольшая заметка. Никуда ничего не отправляется.", "A small note appears when a program adds itself to startup. Nothing is sent anywhere.", pt: "Um pequeno aviso aparece quando um programa se adiciona à inicialização. Nada é enviado.", es: "Aparece un pequeño aviso cuando un programa se añade al inicio. No se envía nada.", de: "Ein kleiner Hinweis erscheint, wenn sich ein Programm in den Autostart einträgt. Nichts wird gesendet.", fr: "Une petite note s’affiche quand un programme s’ajoute au démarrage. Rien n’est envoyé.", tw: "有程式將自己加入啟動項目時會顯示小通知。不會傳送任何資料。", uk: "Коли програма додасть себе до автозавантаження, з’явиться невелика нотатка. Нікуди нічого не надсилається.")
}

fn status() -> String {
    let (count, fresh, ready) = STATE.with_borrow(|s| (s.count(), s.fresh_count(), s.ready));
    let mut parts = vec![];
    if ready {
        parts.push(tf!("Записей: {count}", "Entries: {count}", pt: "Entradas: {count}", es: "Entradas: {count}", de: "Einträge: {count}", fr: "Entrées : {count}", tw: "項目：{count}", uk: "Записів: {count}"));
    }
    if fresh > 0 {
        parts.push(tf!("новых: {fresh}", "new: {fresh}", pt: "novas: {fresh}", es: "nuevas: {fresh}", de: "neu: {fresh}", fr: "nouvelles : {fresh}", tw: "新項目：{fresh}", uk: "нових: {fresh}"));
    }
    parts.extend([NOTE.with_borrow(String::clone), UNREAD.with_borrow(String::clone)].into_iter().filter(|s| !s.is_empty()));
    parts.join(" · ")
}

pub fn paint(h: HWND) {
    let at = layout::painted();
    draw::paint(h, |dc, r| {
        let p = pal();
        draw::fill(dc, &r, p.bg);
        let small = Font::new(theme::ui_face(), 9, 400);
        draw::text(dc, tell_hint(), at.hint, p.dim, &small, DT_LEFT | DT_WORDBREAK);
        draw::text(dc, &status(), at.status, p.dim, &small, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        details::paint(dc);
    });
}
