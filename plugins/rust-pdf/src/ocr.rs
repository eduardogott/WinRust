//! Reads the letters in pictures of pages with Windows' own text recognition: nothing leaves the PC.
use crate::busy::{self, Tell};
use crate::state::*;
use pdf_core::draw::{Image, once};
use pdf_core::write::{Sheet, Word};
use pdf_core::{Rect, text};
use windows::{
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
};
use winrust_common::{t, tf};

/// Pixels for a point: 300 for an inch.
const FINE: f32 = 300.0 / 72.0;

/// The pages that are chosen, or all; of those the ones without text.
pub fn read() {
    let sheets: Vec<Sheet> = with(|a| {
        let some = a.sorting && !a.chosen.is_empty();
        a.pages().iter().enumerate().filter(|(i, s)| (!some || a.chosen.contains(i)) && s.words.is_none()).map(|(_, s)| s.clone()).collect()
    }).unwrap_or_default();
    busy::run(reading(), move |tell: &Tell<String>| {
        let engine = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| ())?
        };
        let most = OcrEngine::MaxImageDimension().unwrap_or(2600) as f32;
        let mut out: Vec<(Sheet, Vec<Word>)> = Vec::new();
        for (i, s) in sheets.iter().enumerate() {
            if tell.stopped() {
                break;
            }
            tell.more(format!("{} {} / {}", reading(), i + 1, sheets.len()));
            if text::read(&s.file, s.page).letters.iter().any(|l| !l.c.is_whitespace()) {
                continue;
            }
            let (w, h) = s.size();
            let scale = FINE.min((most - 2.0) / w.max(h).max(1.0));
            // what was put on the page is not part of what was scanned
            let plain = Sheet { marks: Default::default(), ..s.clone() };
            let words = once(&plain, scale).and_then(|i| words(&engine, &i).ok()).unwrap_or_default();
            if !words.is_empty() {
                let (back, size) = (s.turn.back(), s.size());
                let at = |r: Rect| back.rect(Rect::new(r.x0 / scale, r.y0 / scale, r.x1 / scale, r.y1 / scale), size);
                out.push((s.clone(), words.into_iter().map(|w| Word { at: at(w.at), ..w }).collect()));
            }
        }
        Ok(out)
    }, say, |r: Result<Vec<(Sheet, Vec<Word>)>, ()>| {
        let Ok(new) = r else {
            return say(t!("Распознавание текста Windows недоступно: не установлен языковой пакет OCR", "Windows text recognition is not available: no OCR language pack is installed", ja: "Windows のテキスト認識を利用できません: OCR 言語パックがインストールされていません", pt: "O reconhecimento de texto do Windows não está disponível: nenhum pacote de idioma de OCR está instalado", zh: "Windows 文本识别不可用：未安装 OCR 语言包", es: "El reconocimiento de texto de Windows no está disponible: no hay ningún paquete de idioma de OCR instalado", de: "Die Texterkennung von Windows ist nicht verfügbar: Es ist kein OCR-Sprachpaket installiert", fr: "La reconnaissance de texte de Windows n’est pas disponible : aucun module linguistique OCR n’est installé", tr: "Windows metin tanıma kullanılamıyor: OCR dil paketi yüklü değil", tw: "Windows 文字辨識無法使用：未安裝 OCR 語言套件", uk: "Розпізнавання тексту Windows недоступне: не встановлено мовний пакет OCR", ko: "Windows 텍스트 인식을 사용할 수 없습니다: OCR 언어 팩이 설치되지 않았습니다"));
        };
        let n = new.len();
        with(|a| a.doc.read(new));
        changed();
        say(tf!("Текст найден на страницах: {n}", "Pages on which text was found: {n}", ja: "テキストが見つかったページ数: {n}", pt: "Páginas em que se encontrou texto: {n}", zh: "找到文本的页数：{n}", es: "Páginas en las que se encontró texto: {n}", de: "Seiten, auf denen Text gefunden wurde: {n}", fr: "Pages où du texte a été trouvé : {n}", tr: "Metin bulunan sayfa: {n}", tw: "找到文字的頁數：{n}", uk: "Сторінок, де знайдено текст: {n}", ko: "텍스트를 찾은 페이지: {n}"));
    });
}

fn reading() -> &'static str {
    t!("Распознаётся текст…", "Recognising text…", ja: "テキストを認識しています…", pt: "Reconhecendo texto…", zh: "正在识别文本…", es: "Reconociendo texto…", de: "Text wird erkannt…", fr: "Reconnaissance du texte…", tr: "Metin tanınıyor…", tw: "正在辨識文字…", uk: "Розпізнається текст…", ko: "텍스트 인식 중…")
}

/// Words in pixels of the picture.
fn words(engine: &OcrEngine, i: &Image) -> windows::core::Result<Vec<Word>> {
    let bitmap = SoftwareBitmap::CreateWithAlpha(BitmapPixelFormat::Bgra8, i.w, i.h, BitmapAlphaMode::Ignore)?;
    let bytes: Vec<u8> = i.px.iter().flat_map(|p| p.to_le_bytes()).collect();
    let writer = DataWriter::new()?;
    writer.WriteBytes(&bytes)?;
    bitmap.CopyFromBuffer(&writer.DetachBuffer()?)?;
    let mut out = Vec::new();
    for line in engine.RecognizeAsync(&bitmap)?.join()?.Lines()? {
        for w in line.Words()? {
            let r = w.BoundingRect()?;
            out.push(Word { text: w.Text()?.to_string(), at: Rect::new(r.X, r.Y, r.X + r.Width, r.Y + r.Height), ends: false });
        }
        if let Some(w) = out.last_mut() {
            w.ends = true;
        }
    }
    Ok(out)
}
