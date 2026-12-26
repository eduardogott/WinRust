//! "Remove location data": asks whether to make a cleaned copy or to clean the file itself, and does it on a worker thread.
use crate::{APP, dialog, edit, meta::location::{self, Cleaned, Why}, store::{self, Stored}};
use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};
use winrust_common::{t, tf};
use winrust_gui::gui::*;

const IN_PLACE: usize = 100;
/// Larger files are not read only to see whether the button is wanted.
const MOST_LOOKED: u64 = 100 << 20;

/// The file has a place in it: the details panel then offers to remove it. For worker threads.
pub(crate) fn present(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() <= MOST_LOOKED) && store::read(path).is_ok_and(|mut d| location::clean(&mut d).is_ok_and(|c| c.removed > 0))
}

fn why(w: Why) -> String {
    match w {
        Why::Unsupported => t!("Из файлов этого вида место съёмки удалить нельзя (поддерживаются JPEG, PNG, TIFF и WebP; HEIC и GIF не поддерживаются). Файл не изменён.", "Location data cannot be removed from this kind of file (JPEG, PNG, TIFF and WebP can be; HEIC and GIF cannot). The file was not changed.", ja: "この種類のファイルからは位置情報を削除できません（対応形式: JPEG、PNG、TIFF、WebP。HEIC と GIF は非対応）。ファイルは変更されていません。", pt: "Não é possível remover a localização deste tipo de arquivo (JPEG, PNG, TIFF e WebP são aceitos; HEIC e GIF não). O arquivo não foi alterado.", zh: "无法从此类文件中删除位置信息（支持 JPEG、PNG、TIFF 和 WebP；不支持 HEIC 和 GIF）。文件未更改。", es: "No se puede quitar la ubicación de este tipo de archivo (se admiten JPEG, PNG, TIFF y WebP; HEIC y GIF no). El archivo no se ha modificado.", de: "Aus dieser Art von Datei lassen sich keine Standortdaten entfernen (möglich bei JPEG, PNG, TIFF und WebP; nicht bei HEIC und GIF). Die Datei wurde nicht geändert.", fr: "Impossible de supprimer la localisation de ce type de fichier (JPEG, PNG, TIFF et WebP sont pris en charge ; pas HEIC ni GIF). Le fichier n’a pas été modifié.", tr: "Bu tür dosyadan konum bilgisi silinemiyor (JPEG, PNG, TIFF ve WebP desteklenir; HEIC ve GIF desteklenmez). Dosya değiştirilmedi.", tw: "無法從此類檔案移除位置資訊（支援 JPEG、PNG、TIFF 和 WebP；不支援 HEIC 和 GIF）。檔案未變更。", uk: "З файлів цього виду місце знімання видалити не можна (підтримуються JPEG, PNG, TIFF і WebP; HEIC і GIF — ні). Файл не змінено.").into(),
        Why::Broken => t!("Сведения в файле повреждены или устроены необычно, и проверить их полностью нельзя. Файл не изменён.", "The details in the file are damaged or unusual and cannot be checked completely. The file was not changed.", ja: "ファイル内の情報が壊れているか特殊なため、完全には確認できません。ファイルは変更されていません。", pt: "Os dados do arquivo estão danificados ou são incomuns e não podem ser verificados por completo. O arquivo não foi alterado.", zh: "文件中的信息已损坏或格式特殊，无法完整检查。文件未更改。", es: "Los datos del archivo están dañados o son poco comunes y no se pueden comprobar por completo. El archivo no se ha modificado.", de: "Die Angaben in der Datei sind beschädigt oder ungewöhnlich und lassen sich nicht vollständig prüfen. Die Datei wurde nicht geändert.", fr: "Les informations du fichier sont endommagées ou inhabituelles et ne peuvent pas être entièrement vérifiées. Le fichier n’a pas été modifié.", tr: "Dosyadaki bilgiler bozuk veya alışılmadık; tamamen denetlenemiyor. Dosya değiştirilmedi.", tw: "檔案中的資訊已損毀或格式特殊，無法完整檢查。檔案未變更。", uk: "Відомості у файлі пошкоджені або незвичні, і повністю перевірити їх не можна. Файл не змінено.").into(),
    }
}

/// What is said after the file was written and read again.
fn told(c: Cleaned, name: &str) -> (String, bool) {
    if c.unchecked {
        (tf!("Координаты и названия мест удалены из снимка «{}». Но к файлу приложено ещё что-то (например, видео), что не проверялось: место может остаться там.", "The coordinates and place names were removed from the picture in “{}”. But the file carries something more (a video, for example) that was not checked: the place may still be in there.", ja: "「{}」の画像から座標と地名を削除しました。ただし、ファイルには確認していないデータ（動画など）も含まれており、そこに位置情報が残っている可能性があります。", pt: "As coordenadas e os nomes de lugares foram removidos da imagem em “{}”. Mas o arquivo contém algo a mais (um vídeo, por exemplo) que não foi verificado: a localização pode continuar lá.", zh: "已从“{}”的图片中删除坐标和地名。但该文件还附带未检查的内容（例如视频），其中可能仍有位置信息。", es: "Se quitaron las coordenadas y los nombres de lugares de la imagen de «{}». Pero el archivo lleva algo más (un vídeo, por ejemplo) que no se comprobó: la ubicación puede seguir ahí.", de: "Koordinaten und Ortsnamen wurden aus dem Bild in „{}“ entfernt. Die Datei enthält aber noch mehr (etwa ein Video), das nicht geprüft wurde: Dort kann der Ort noch stehen.", fr: "Les coordonnées et les noms de lieux ont été supprimés de l’image de « {} ». Mais le fichier contient autre chose (une vidéo, par exemple) qui n’a pas été vérifié : le lieu peut encore s’y trouver.", tr: "“{}” içindeki resimden koordinatlar ve yer adları silindi. Ancak dosyada denetlenmeyen başka veriler (örneğin video) de var: konum orada kalmış olabilir.", tw: "已從「{}」的圖片移除座標和地名。但該檔案還附帶未檢查的內容（例如影片），其中可能仍有位置資訊。", uk: "Координати й назви місць видалено зі знімка «{}». Але до файлу додано ще щось (наприклад, відео), що не перевірялося: місце може лишитися там.", name), true)
    } else {
        (tf!("Сведений о месте в «{}» больше нет.", "No location data remains in “{}”.", ja: "「{}」に位置情報は残っていません。", pt: "Não resta localização em “{}”.", zh: "“{}”中已无位置信息。", es: "No queda ninguna ubicación en «{}».", de: "In „{}“ sind keine Standortdaten mehr.", fr: "Il ne reste aucune localisation dans « {} ».", tr: "“{}” içinde konum bilgisi kalmadı.", tw: "「{}」中已無位置資訊。", uk: "Відомостей про місце в «{}» більше немає.", name), false)
    }
}

/// Writes the cleaned file and reads it again; only then is anything said about it.
fn write(hwnd: isize, from: &Path, to: PathBuf, over: bool) -> Result<(Stored, (String, bool)), String> {
    let mut d = store::read(from)?;
    let c = location::clean(&mut d).map_err(why)?;
    if c.removed == 0 {
        let mut s = t!("В этом файле нет сведений о месте съёмки.", "This file has no location data.", ja: "このファイルに位置情報はありません。", pt: "Este arquivo não tem dados de localização.", zh: "此文件没有位置信息。", es: "Este archivo no tiene datos de ubicación.", de: "Diese Datei enthält keine Standortdaten.", fr: "Ce fichier ne contient pas de localisation.", tr: "Bu dosyada konum bilgisi yok.", tw: "此檔案沒有位置資訊。", uk: "У цьому файлі немає відомостей про місце знімання.").to_string();
        if c.unchecked {
            s = format!("{s} {}", t!("Приложенные к нему данные (например, видео) не проверялись.", "The data attached to it (a video, for example) was not checked.", ja: "添付データ（動画など）は確認していません。", pt: "Os dados anexados (um vídeo, por exemplo) não foram verificados.", zh: "附带的数据（例如视频）未经检查。", es: "Los datos adjuntos (un vídeo, por ejemplo) no se comprobaron.", de: "Angehängte Daten (etwa ein Video) wurden nicht geprüft.", fr: "Les données jointes (une vidéo, par exemple) n’ont pas été vérifiées.", tr: "Ekli veriler (örneğin video) denetlenmedi.", tw: "附帶的資料（例如影片）未經檢查。", uk: "Додані до нього дані (наприклад, відео) не перевірялися."));
        }
        return Err(s);
    }
    let stored = store::put(hwnd, &to, &d, over, |back| match location::clean(&mut back.to_vec()) {
        Ok(again) if again.removed == 0 => Ok(()),
        _ => Err(why(Why::Broken)),
    })?;
    let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok((stored, told(c, &name)))
}

pub(crate) fn ask(hwnd: HWND) {
    let Some(path) = APP.with_borrow(|a| a.files.get(a.idx).filter(|_| !a.loading()).cloned()) else { return };
    if edit::busy() {
        return;
    }
    let text = t!("Будут удалены координаты GPS и названия мест (город, область, страна) из EXIF, XMP и IPTC, в том числе из миниатюры. Сам снимок не перекодируется. Дата, камера и прочие сведения остаются; служебные заметки производителя камеры не читаются.\r\n\r\nМожно сделать очищенную копию рядом или очистить этот файл: тогда прежний файл, вместе с координатами, попадёт в корзину.", "GPS coordinates and place names (city, region, country) are removed from EXIF, XMP and IPTC, the preview included. The picture itself is not re-encoded. Date, camera and other details stay; the camera maker’s private notes are not looked into.\r\n\r\nYou can make a cleaned copy beside this file, or clean the file itself: then the old file, with its coordinates, goes to the Recycle Bin.", ja: "EXIF、XMP、IPTC（縮小画像を含む）から GPS 座標と地名（市区町村、都道府県、国）を削除します。画像は再圧縮されません。撮影日時やカメラなどの情報は残ります。カメラメーカー独自のメモは確認しません。\r\n\r\n同じ場所に削除済みのコピーを作るか、このファイル自体を変更できます。後者の場合、座標を含む元のファイルはごみ箱に移動します。", pt: "As coordenadas GPS e os nomes de lugares (cidade, região, país) são removidos do EXIF, XMP e IPTC, inclusive da miniatura. A imagem não é recodificada. Data, câmera e outros detalhes permanecem; as notas privadas do fabricante da câmera não são examinadas.\r\n\r\nVocê pode criar uma cópia limpa ao lado ou limpar o próprio arquivo: nesse caso o arquivo antigo, com as coordenadas, vai para a Lixeira.", zh: "将从 EXIF、XMP 和 IPTC（包括缩略图）中删除 GPS 坐标和地名（城市、地区、国家）。图片本身不会重新编码。日期、相机等信息保留；不检查相机厂商的私有数据。\r\n\r\n可以在旁边生成清理后的副本，或直接清理此文件：这时含坐标的旧文件会进入回收站。", es: "Se quitan las coordenadas GPS y los nombres de lugares (ciudad, región, país) de EXIF, XMP e IPTC, incluida la miniatura. La imagen no se vuelve a codificar. La fecha, la cámara y los demás datos se conservan; las notas privadas del fabricante de la cámara no se examinan.\r\n\r\nPuedes crear una copia limpia al lado o limpiar este archivo: entonces el archivo anterior, con sus coordenadas, va a la Papelera de reciclaje.", de: "GPS-Koordinaten und Ortsnamen (Stadt, Region, Land) werden aus EXIF, XMP und IPTC entfernt, auch aus der Miniatur. Das Bild selbst wird nicht neu kodiert. Datum, Kamera und andere Angaben bleiben; private Notizen des Kameraherstellers werden nicht geprüft.\r\n\r\nSie können eine bereinigte Kopie daneben anlegen oder diese Datei bereinigen: Dann kommt die alte Datei mit den Koordinaten in den Papierkorb.", fr: "Les coordonnées GPS et les noms de lieux (ville, région, pays) sont supprimés de l’EXIF, du XMP et de l’IPTC, miniature comprise. L’image n’est pas réencodée. La date, l’appareil et les autres informations restent ; les notes privées du fabricant de l’appareil ne sont pas examinées.\r\n\r\nVous pouvez créer une copie nettoyée à côté ou nettoyer ce fichier : l’ancien fichier, avec ses coordonnées, va alors dans la Corbeille.", tr: "GPS koordinatları ve yer adları (şehir, bölge, ülke) küçük resim dahil EXIF, XMP ve IPTC’den silinir. Resmin kendisi yeniden kodlanmaz. Tarih, kamera ve diğer bilgiler kalır; kamera üreticisinin özel notlarına bakılmaz.\r\n\r\nYanına temizlenmiş bir kopya oluşturabilir veya bu dosyayı temizleyebilirsiniz: o zaman koordinatları içeren eski dosya Geri Dönüşüm Kutusu’na gider.", tw: "將從 EXIF、XMP 和 IPTC（包括縮圖）移除 GPS 座標和地名（城市、地區、國家）。圖片本身不會重新編碼。日期、相機等資訊保留；不檢查相機製造商的私有資料。\r\n\r\n可以在旁邊產生清理後的複本，或直接清理此檔案：此時含座標的舊檔案會移到資源回收筒。", uk: "Буде видалено координати GPS і назви місць (місто, область, країна) з EXIF, XMP та IPTC, зокрема з мініатюри. Сам знімок не перекодовується. Дата, камера та інші відомості лишаються; службові нотатки виробника камери не читаються.\r\n\r\nМожна зробити очищену копію поруч або очистити цей файл: тоді попередній файл разом із координатами потрапить до кошика.");
    let title = t!("Удалить сведения о месте", "Remove location data", ja: "位置情報の削除", pt: "Remover localização", zh: "删除位置信息", es: "Quitar la ubicación", de: "Standortdaten entfernen", fr: "Supprimer la localisation", tr: "Konum bilgisini sil", tw: "移除位置資訊", uk: "Видалити відомості про місце");
    let build = |h: HWND, wide: i32| {
        let side = px(16);
        let y = side + dialog::note(h, 0, text, side, side, wide - 2 * side) + px(16);
        let copy = t!("Очищенная копия", "Cleaned copy", ja: "削除済みコピーを作成", pt: "Cópia limpa", zh: "生成清理副本", es: "Copia limpia", de: "Bereinigte Kopie", fr: "Copie nettoyée", tr: "Temiz kopya", tw: "產生清理複本", uk: "Очищена копія");
        let same = t!("Очистить этот файл", "Clean this file", ja: "このファイルから削除", pt: "Limpar este arquivo", zh: "清理此文件", es: "Limpiar este archivo", de: "Diese Datei bereinigen", fr: "Nettoyer ce fichier", tr: "Bu dosyayı temizle", tw: "清理此檔案", uk: "Очистити цей файл");
        let end = dialog::buttons(h, &[(IDOK as usize, copy), (IN_PLACE, same), (IDCANCEL as usize, edit::cancel())], y, wide);
        (end + side, unsafe { GetDlgItem(h, IDOK) })
    };
    let answer = dialog::run(hwnd, title, 520, build, &|_, id, _| (id == IDOK as usize || id == IN_PLACE).then_some(id));
    if answer == IDCANCEL as usize || !edit::leave(hwnd) {
        return;
    }
    let over = answer == IN_PLACE;
    let to = if over {
        path.clone()
    } else {
        let what = t!("без места", "no location", ja: "位置情報なし", pt: "sem localização", zh: "无位置", es: "sin ubicación", de: "ohne Standort", fr: "sans lieu", tr: "konumsuz", tw: "無位置", uk: "без місця");
        store::beside(&path, what, &path.extension().unwrap_or_default().to_string_lossy())
    };
    edit::in_background(hwnd, move |h| write(h, &path, to, over));
}
