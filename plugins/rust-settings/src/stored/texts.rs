//! Short texts of the page: sizes, ages, limits.
use std::time::SystemTime;

/// The page's name.
pub(crate) fn title() -> &'static str {
    t!("Хранится на этом ПК", "Stored on this PC", ja: "この PC に保存されている情報", zh: "保存在本机的内容", tr: "Bu bilgisayarda saklananlar", ko: "이 PC에 저장된 항목", pt: "Armazenado neste PC", es: "Guardado en este PC", de: "Auf diesem PC gespeichert", fr: "Stocké sur ce PC", tw: "儲存在這台電腦上", uk: "Зберігається на цьому ПК")
}

pub(super) fn size_text(b: u64) -> String {
    match b {
        0..1024 => format!("{b} B"),
        1024..0x10_0000 => format!("{:.1} KB", b as f64 / 1024.0),
        0x10_0000..0x4000_0000 => format!("{:.1} MB", b as f64 / 1_048_576.0),
        _ => crate::power::size(b),
    }
}

pub(super) fn age_days(t: SystemTime) -> u64 {
    t.elapsed().map_or(0, |d| d.as_secs() / 86_400)
}

pub(super) fn age_text(days: u64) -> String {
    match days {
        0 => t!("сегодня", "today", ja: "今日", pt: "hoje", zh: "今天", es: "hoy", de: "heute", fr: "aujourd’hui", tr: "bugün", tw: "今天", uk: "сьогодні").into(),
        1 => t!("вчера", "yesterday", ja: "昨日", pt: "ontem", zh: "昨天", es: "ayer", de: "gestern", fr: "hier", tr: "dün", tw: "昨天", uk: "учора").into(),
        n => tf!("{} дн. назад", "{} days ago", ja: "{} 日前", pt: "há {} dias", zh: "{} 天前", es: "hace {} días", de: "vor {} Tagen", fr: "il y a {} jours", tr: "{} gün önce", tw: "{} 天前", uk: "{} дн. тому", n),
    }
}

pub(super) fn days_text(days: u32) -> String {
    match days {
        0 => t!("никогда", "never", ja: "しない", pt: "nunca", zh: "从不", es: "nunca", de: "nie", fr: "jamais", tr: "hiçbir zaman", tw: "永不", uk: "ніколи").into(),
        1 => t!("1 день", "1 day", ja: "1 日", pt: "1 dia", zh: "1 天", es: "1 día", de: "1 Tag", fr: "1 jour", tr: "1 gün", tw: "1 天", uk: "1 день").into(),
        n => tf!("{} дн.", "{} days", ja: "{} 日", pt: "{} dias", zh: "{} 天", es: "{} días", de: "{} Tage", fr: "{} jours", tr: "{} gün", tw: "{} 天", uk: "{} дн.", n),
    }
}

pub(super) fn looking() -> String {
    t!("считаю…", "measuring…", ja: "測定中…", pt: "medindo…", zh: "正在计算…", es: "midiendo…", de: "wird gemessen …", fr: "mesure…", tr: "ölçülüyor…", tw: "正在計算…", uk: "рахую…").into()
}

pub(super) fn empty_text() -> &'static str {
    t!("пусто", "empty", ja: "空", pt: "vazio", zh: "空", es: "vacío", de: "leer", fr: "vide", tr: "boş", tw: "空白", uk: "порожньо")
}

pub(super) fn off_text() -> &'static str {
    t!("выключено", "off", ja: "オフ", pt: "desligado", zh: "关", es: "desactivado", de: "aus", fr: "désactivé", tr: "kapalı", tw: "關閉", uk: "вимкнено")
}

pub(super) fn not_cleared() -> &'static str {
    t!("Не удалось очистить", "Could not be cleared", pt: "Não foi possível limpar", es: "No se pudo borrar", de: "Konnte nicht gelöscht werden", fr: "Impossible à effacer", tw: "無法清除", uk: "Не вдалося очистити")
}

pub(super) fn clear_text() -> &'static str {
    t!("Очистить", "Clear", pt: "Limpar", es: "Borrar", de: "Löschen", fr: "Effacer", tw: "清除", uk: "Очистити")
}
