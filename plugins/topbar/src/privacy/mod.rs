//! Who uses the microphone and the camera now, in front of the power buttons of the bar while it lasts, and the
//! microphone's mute switch (the icon, a tile of the quick settings, a shortcut).

use super::*;

mod mic;
mod store;
mod watch;

pub(crate) use mic::{look, muted, toggle};

pub(crate) const MIC_I: i32 = -43; // hit ids, in the power buttons' pill
pub(crate) const CAM_I: i32 = -44;
pub(crate) const PRIVACY_CHANGED: u32 = WM_APP + 45; // posted by the workers here
const MIC_SAID: usize = 1; // its wp: name the microphone's state for a moment
const MIC_ON: &str = "\u{E720}";
const MIC_OFF: &str = "\u{EC54}";

/// The names of the programs that use each device now.
#[derive(Clone, Default, Hash, PartialEq, Debug)]
struct Use {
    mic: Vec<String>,
    cam: Vec<String>,
}

static USE: Mutex<Use> = Mutex::new(Use { mic: Vec::new(), cam: Vec::new() });

/// Starts the workers (once); called by the bar's status tick.
pub(crate) fn start() {
    static WATCH: std::sync::Once = std::sync::Once::new();
    mic::start();
    if opt(Opt::NoPrivacy) == 0 {
        WATCH.call_once(|| _ = crate::shared::spawn(|| unsafe { watch::run() }));
    }
}

/// The indicator's icons on the bar now; none when it is switched off.
pub(crate) fn keys() -> Vec<i32> {
    if opt(Opt::NoPrivacy) != 0 { Vec::new() } else { USE.lock().map(|u| shown(&u)).unwrap_or_default() }
}

fn shown(u: &Use) -> Vec<i32> {
    [(CAM_I, &u.cam), (MIC_I, &u.mic)].into_iter().filter(|(_, who)| !who.is_empty()).map(|(k, _)| k).collect()
}

/// Everything the bar shows of it, for its "did anything change".
pub(crate) fn sig() -> (Vec<i32>, Option<bool>) {
    (keys(), muted())
}

/// The glyph and the colour of an icon.
pub(crate) fn face(key: i32) -> (&'static str, u32) {
    match key {
        CAM_I => ("\u{E714}", pal().accent),
        _ if muted() == Some(true) => (MIC_OFF, BAD),
        _ => (MIC_ON, pal().accent),
    }
}

fn mic_state() -> &'static str {
    match muted() {
        Some(true) => t!("Микрофон выключен", "Microphone muted", ja: "マイクはミュート中", pt: "Microfone mudo", zh: "麦克风已静音", cs: "Mikrofon ztlumen", es: "Micrófono silenciado", de: "Mikrofon stummgeschaltet", fr: "Microphone coupé", tr: "Mikrofon kapalı", tw: "麥克風已靜音", ko: "마이크 음소거됨", uk: "Мікрофон вимкнено"),
        Some(false) => t!("Микрофон включён", "Microphone on", ja: "マイクはオン", pt: "Microfone ligado", zh: "麦克风已开启", cs: "Mikrofon zapnut", es: "Micrófono activado", de: "Mikrofon ein", fr: "Microphone activé", tr: "Mikrofon açık", tw: "麥克風已開啟", ko: "마이크 켜짐", uk: "Мікрофон увімкнено"),
        None => t!("Микрофон не найден", "No microphone", ja: "マイクがありません", pt: "Nenhum microfone", zh: "没有麦克风", cs: "Žádný mikrofon", es: "Sin micrófono", de: "Kein Mikrofon", fr: "Aucun microphone", tr: "Mikrofon yok", tw: "沒有麥克風", ko: "마이크 없음", uk: "Мікрофон не знайдено"),
    }
}

fn title(key: i32) -> &'static str {
    if key == CAM_I {
        t!("Камеру использует", "Camera in use by", ja: "カメラを使用中", pt: "Câmera em uso por", zh: "正在使用摄像头", cs: "Kameru používá", es: "Cámara en uso por", de: "Kamera wird verwendet von", fr: "Caméra utilisée par", tr: "Kamerayı kullanan", tw: "正在使用相機", ko: "카메라 사용 중", uk: "Камеру використовує")
    } else {
        t!("Микрофон использует", "Microphone in use by", ja: "マイクを使用中", pt: "Microfone em uso por", zh: "正在使用麦克风", cs: "Mikrofon používá", es: "Micrófono en uso por", de: "Mikrofon wird verwendet von", fr: "Microphone utilisé par", tr: "Mikrofonu kullanan", tw: "正在使用麥克風", ko: "마이크 사용 중", uk: "Мікрофон використовує")
    }
}

fn who(key: i32) -> Vec<String> {
    USE.lock().map(|u| if key == CAM_I { u.cam.clone() } else { u.mic.clone() }).unwrap_or_default()
}

pub(crate) fn tip(key: i32) -> String {
    let line = format!("{}: {}", title(key), who(key).join(", "));
    if key == MIC_I && muted() == Some(true) { format!("{line}  ·  {}", mic_state()) } else { line }
}

/// A click on one of the icons: the microphone's left click mutes, anything else lists the programs.
pub(crate) unsafe fn click(key: i32, left: bool) {
    if key == MIC_I && left && muted().is_some() {
        return toggle(false);
    }
    let names = who(key);
    let mut items = vec![fly::MItem::head(title(key))];
    items.extend(names.iter().map(fly::MItem::new));
    let mute = (key == MIC_I && muted().is_some()).then(|| {
        items.push(fly::MItem::new(mute_label()).on(muted() == Some(true)).hint(shortcut_hint()).sep());
        items.len() - 1
    });
    items.push(fly::MItem::new(t!("Параметры конфиденциальности", "Privacy settings", ja: "プライバシー設定", pt: "Configurações de privacidade", zh: "隐私设置", cs: "Nastavení soukromí", es: "Configuración de privacidad", de: "Datenschutzeinstellungen", fr: "Paramètres de confidentialité", tr: "Gizlilik ayarları", tw: "隱私權設定", ko: "개인 정보 설정", uk: "Параметри конфіденційності")));
    let last = items.len() - 1;
    if mute.is_none() {
        items[last].sep = true;
    }
    fly::menu(tip_cx(&bar_layout(BAR.load(Relaxed) as HWND), key), None, items, move |i| {
        if Some(i) == mute {
            toggle(false);
        } else if i == last {
            open(&wide(if key == CAM_I { "ms-settings:privacy-webcam" } else { "ms-settings:privacy-microphone" }));
        }
    });
}

fn mute_label() -> &'static str {
    t!("Выключить микрофон", "Mute the microphone", ja: "マイクをミュート", pt: "Silenciar o microfone", zh: "将麦克风静音", cs: "Ztlumit mikrofon", es: "Silenciar el micrófono", de: "Mikrofon stummschalten", fr: "Couper le microphone", tr: "Mikrofonu kapat", tw: "將麥克風靜音", ko: "마이크 음소거", uk: "Вимкнути мікрофон")
}

fn shortcut_hint() -> String {
    let s = i18n::shortcuts::cached(i18n::shortcuts::Action::BarMicMute);
    if s.is_none() { String::new() } else { s.display() }
}

/// The quick settings tile: lit while the microphone hears.
pub(crate) fn tile() -> (&'static str, String, String) {
    let name = t!("Микрофон", "Microphone", ja: "マイク", pt: "Microfone", zh: "麦克风", cs: "Mikrofon", es: "Micrófono", de: "Mikrofon", fr: "Microphone", tr: "Mikrofon", tw: "麥克風", ko: "마이크", uk: "Мікрофон");
    let off = muted() == Some(true);
    let sub = if off {
        t!("Без звука", "Muted", ja: "ミュート中", pt: "Mudo", zh: "已静音", cs: "Ztlumen", es: "Silenciado", de: "Stumm", fr: "Coupé", tr: "Kapalı", tw: "已靜音", ko: "음소거", uk: "Без звуку")
    } else {
        t!("Вкл.", "On", ja: "オン", pt: "Ligado", zh: "开", cs: "Zapnuto", es: "Activado", de: "Ein", fr: "Activé", tr: "Açık", tw: "開啟", ko: "켬", uk: "Увімк.")
    };
    (if off { MIC_OFF } else { MIC_ON }, name.into(), sub.into())
}

/// PRIVACY_CHANGED: the pill grows or shrinks, an open quick settings panel shows the switch.
pub(crate) unsafe fn changed(hwnd: HWND, wp: WPARAM) {
    keep_in_place(hwnd); // a bar as long as its contents
    repaint_if_changed(hwnd, false);
    fly::radios_changed(); // the tile comes and goes with the microphone, as Bluetooth's with its radio
    if wp == MIC_SAID && !fly::any_open() {
        KillTimer(hwnd, 2);
        let at = if keys().contains(&MIC_I) { MIC_I } else { VOL_I };
        if show_tip(mic_state().into(), tip_cx(&bar_layout(hwnd), at), false) {
            SetTimer(hwnd, 6, 1200, None);
        }
    } else if matches!(HOT.get(), MIC_I | CAM_I) {
        if keys().contains(&HOT.get()) {
            tray::hover::text_changed(hwnd);
        } else {
            tray::hover::leave(hwnd); // the icon went away under the pointer
            HOT.set(NONE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icons_follow_who_uses_what() {
        let one = |s: &str| vec![s.to_string()];
        assert!(shown(&Use::default()).is_empty());
        assert_eq!(shown(&Use { mic: one("Zoom"), cam: vec![] }), [MIC_I]);
        assert_eq!(shown(&Use { mic: one("Zoom"), cam: one("Zoom") }), [CAM_I, MIC_I]);
    }

    #[test]
    fn a_tip_names_the_programs() {
        if let Ok(mut u) = USE.lock() {
            *u = Use { mic: vec!["Discord".into(), "Zoom".into()], cam: vec!["Zoom".into()] };
        }
        assert_eq!(tip(MIC_I), "Микрофон использует: Discord, Zoom");
        assert_eq!(tip(CAM_I), "Камеру использует: Zoom");
        *USE.lock().unwrap() = Use::default();
    }
}
