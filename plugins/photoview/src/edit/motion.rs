//! Saving a motion photo makes a still picture: its video does not survive a new encoding. What is said about that.
use super::really;
use crate::{meta::motion, store};
use std::{io::Read, path::Path};
use windows_sys::Win32::Foundation::HWND;
use winrust_common::{t, tf};

/// The file is a motion photo. Only files that can be one are read whole.
pub(super) fn has(path: &Path) -> bool {
    let mut head = [0; 8];
    let can = std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok() && (head.starts_with(&[0xFF, 0xD8]) || &head[4..] == b"ftyp");
    can && store::read(path).is_ok_and(|d| motion::video(&d).is_some())
}

/// For the "Save as" window.
pub(super) fn note() -> &'static str {
    t!("Это «живое фото»: в сохранённом снимке не будет его видео.", "This is a motion photo: the saved picture will not have its video.", ja: "これはモーションフォトです。保存した画像には動画が含まれません。", pt: "Esta é uma foto com movimento: a imagem salva não terá o vídeo.", zh: "这是动态照片：保存的图片将不含视频。", es: "Es una foto en movimiento: la imagen guardada no tendrá su vídeo.", de: "Dies ist ein Bewegtfoto: Das gespeicherte Bild enthält sein Video nicht.", fr: "C’est une photo animée : l’image enregistrée n’aura pas sa vidéo.", tr: "Bu bir hareketli fotoğraf: kaydedilen resimde videosu olmayacak.", tw: "這是動態相片：儲存的圖片將不含影片。", uk: "Це «живе фото»: у збереженому знімку не буде його відео.", ko: "모션 사진입니다. 저장한 사진에는 동영상이 포함되지 않습니다.")
}

/// Before a motion photo is overwritten; No is the answer that Enter gives.
pub(super) fn may_drop(hwnd: HWND, path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    really(hwnd, &tf!("«{}» — «живое фото». Если заменить файл, его видео пропадёт: останется только неподвижный снимок.\n\nВсё равно заменить?", "“{}” is a motion photo. Replacing it loses its video: only the still picture remains.\n\nReplace it anyway?", ja: "「{}」はモーションフォトです。置き換えると動画が失われ、静止画だけが残ります。\n\nそれでも置き換えますか？", pt: "“{}” é uma foto com movimento. Ao substituí-la, o vídeo é perdido: fica só a imagem parada.\n\nSubstituir mesmo assim?", zh: "“{}”是动态照片。替换后视频会丢失，只保留静态图片。\n\n仍要替换吗？", es: "«{}» es una foto en movimiento. Al reemplazarla se pierde su vídeo: solo queda la imagen fija.\n\n¿Reemplazarla de todos modos?", de: "„{}“ ist ein Bewegtfoto. Beim Ersetzen geht das Video verloren: Nur das Standbild bleibt.\n\nTrotzdem ersetzen?", fr: "« {} » est une photo animée. La remplacer fait perdre sa vidéo : seule l’image fixe reste.\n\nLa remplacer quand même ?", tr: "“{}” bir hareketli fotoğraf. Değiştirilirse videosu kaybolur: yalnızca durağan resim kalır.\n\nYine de değiştirilsin mi?", tw: "「{}」是動態相片。取代後影片會遺失，只保留靜態圖片。\n\n仍要取代嗎？", uk: "«{}» — «живе фото». Якщо замінити файл, його відео зникне: залишиться лише нерухомий знімок.\n\nВсе одно замінити?", ko: "“{}”은(는) 모션 사진입니다. 바꾸면 동영상이 사라지고 정지 사진만 남습니다.\n\n그래도 바꾸시겠습니까?", name))
}
