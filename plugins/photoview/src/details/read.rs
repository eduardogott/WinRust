//! Reads what a file says about its picture. For worker threads: the disk may be slow.
use super::{Row, format};
use crate::decode;
use std::path::Path;
use winrust_common::{t, tf};
use windows::{
    Win32::{
        Foundation::GENERIC_READ,
        Graphics::Imaging::*,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, StructuredStorage::{PROPVARIANT, PropVariantToString}},
            Variant::{VT_FILETIME, VT_I8, VT_R8, VT_UI8, VT_VECTOR},
        },
    },
    core::*,
};

/// What the viewer already knows.
pub(super) struct Known { pub(super) size: Option<(i32, i32)>, pub(super) page: u32 }

/// EXIF by tag number, where JPEG has it and where TIFF and HEIC do. The names that work for every format (XMP too) come after.
const EXIF: [&str; 2] = ["/app1/ifd", "/ifd"];

struct Meta(Option<IWICMetadataQueryReader>);

impl Meta {
    fn get(&self, name: &str) -> Option<PROPVARIANT> {
        let mut v = PROPVARIANT::default();
        unsafe { self.0.as_ref()?.GetMetadataByName(&HSTRING::from(name), &mut v).ok()? };
        Some(v)
    }

    /// The first of an EXIF tag and a photo property that `f` can read.
    fn find<T>(&self, tag: &str, name: &str, f: impl Fn(&PROPVARIANT) -> Option<T>) -> Option<T> {
        let tags = EXIF.iter().map(|base| format!("{base}{tag}"));
        tags.chain([name.to_string()]).find_map(|n| f(&self.get(&n)?))
    }

    fn text(&self, tag: &str, name: &str) -> Option<String> {
        self.find(tag, name, |v| format::clean(&string(v)))
    }

    fn number(&self, tag: &str, name: &str) -> Option<f64> {
        self.find(tag, name, |v| numbers(v)?.first().copied())
    }
}

/// A value as text; a very long one is cut.
fn string(v: &PROPVARIANT) -> String {
    let mut b = [0u16; 512];
    let _ = unsafe { PropVariantToString(v, &mut b) }; // too long is an error, but the start is there
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
}

/// One or more numbers. EXIF keeps fractions as two halves of 64 bits: numerator, then denominator.
fn numbers(v: &PROPVARIANT) -> Option<Vec<f64>> {
    let fraction = |n: u64, signed: bool| {
        let (a, b) = (n as u32, (n >> 32) as u32);
        if signed { a as i32 as f64 / b as i32 as f64 } else { a as f64 / b as f64 }
    };
    unsafe {
        let raw = &v.Anonymous.Anonymous;
        let (kind, many) = (raw.vt.0 & !VT_VECTOR.0, raw.vt.0 & VT_VECTOR.0 != 0);
        if !many {
            return if kind == VT_UI8.0 || kind == VT_I8.0 { Some(vec![fraction(raw.Anonymous.uhVal, kind == VT_I8.0)]) } else { f64::try_from(v).ok().map(|n| vec![n]) };
        }
        // the lists of 64-bit values have the same layout
        let (count, first) = (raw.Anonymous.cauh.cElems.min(8) as usize, raw.Anonymous.cauh.pElems as *const u64);
        if first.is_null() || !(kind == VT_UI8.0 || kind == VT_I8.0 || kind == VT_R8.0) {
            return f64::try_from(v).ok().map(|n| vec![n]);
        }
        let list = std::slice::from_raw_parts(first, count).iter();
        Some(list.map(|&n| if kind == VT_R8.0 { f64::from_bits(n) } else { fraction(n, kind == VT_I8.0) }).collect())
    }
}

fn date(m: &Meta) -> Option<String> {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    if let Some(d) = EXIF.iter().find_map(|base| format::exif_date(&string(&m.get(&format!("{base}/exif/{{ushort=36867}}"))?))) {
        return Some(d);
    }
    let v = m.get("System.Photo.DateTaken")?;
    unsafe {
        let raw = &v.Anonymous.Anonymous;
        if raw.vt != VT_FILETIME {
            return format::exif_date(&string(&v));
        }
        let t = raw.Anonymous.filetime;
        let t = FILETIME { dwLowDateTime: t.dwLowDateTime, dwHighDateTime: t.dwHighDateTime };
        let (mut utc, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        if FileTimeToSystemTime(&t, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut l) == 0 {
            return None;
        }
        Some(format!("{:04}-{:02}-{:02} {:02}:{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute))
    }
}

fn place(m: &Meta) -> Option<String> {
    let axis = |side: u32, value: u32, name: &str, limit| {
        let dms = m.find(&format!("/gps/{{ushort={value}}}"), &format!("System.GPS.{name}"), numbers)?;
        format::degrees(&dms, &m.text(&format!("/gps/{{ushort={side}}}"), &format!("System.GPS.{name}Ref"))?, limit)
    };
    format::place(axis(1, 2, "Latitude", 90.0)?, axis(3, 4, "Longitude", 180.0)?)
}

/// The name of the embedded colour profile, else the colour space EXIF names.
fn profile(f: &IWICImagingFactory, frame: &IWICBitmapFrameDecode) -> Option<String> {
    unsafe {
        // asked for the counts as documented, with null: an empty slice is not a null pointer
        let mut n = 0;
        (frame.vtable().GetColorContexts)(frame.as_raw(), 0, std::ptr::null_mut(), &mut n).ok().ok()?;
        let mut list: Vec<Option<IWICColorContext>> = (0..n.min(8)).map(|_| f.CreateColorContext().ok()).collect();
        if list.is_empty() || list.contains(&None) {
            return None;
        }
        frame.GetColorContexts(&mut list, &mut n).ok()?;
        let list: Vec<_> = list.into_iter().flatten().collect();
        let embedded = list.iter().filter(|c| c.GetType().is_ok_and(|t| t == WICColorContextProfile)).find_map(|c| {
            let mut len = 0;
            let _ = (c.vtable().GetProfileBytes)(c.as_raw(), 0, std::ptr::null_mut(), &mut len);
            let mut b = vec![0; len.min(16 << 20) as usize];
            c.GetProfileBytes(&mut b, &mut len).ok()?;
            format::icc_name(&b)
        });
        embedded.or_else(|| {
            list.iter().filter(|c| c.GetType().is_ok_and(|t| t == WICColorContextExifColorSpace)).find_map(|c| match c.GetExifColorSpace() {
                Ok(1) => Some("sRGB".to_string()),
                Ok(2) => Some("Adobe RGB".to_string()),
                _ => None,
            })
        })
    }
}

/// Everything known about the file, in the order it is shown; what is missing has no row.
pub(super) fn rows(path: &Path, known: &Known) -> Vec<Row> {
    let mut v: Vec<Row> = Vec::new();
    let mut add = |label: &str, value: Option<String>| v.extend(value.filter(|s| !s.is_empty()).map(|value| Row { label: label.into(), value }));
    let path = std::path::absolute(path).unwrap_or_else(|_| path.into());
    add(t!("Имя", "Name", ja: "名前", pt: "Nome", zh: "名称", cs: "Název", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім’я"), path.file_name().map(|n| n.to_string_lossy().into_owned()));
    add(t!("Папка", "Folder", ja: "フォルダー", pt: "Pasta", zh: "文件夹", cs: "Složka", es: "Carpeta", de: "Ordner", fr: "Dossier", tr: "Klasör", tw: "資料夾", ko: "폴더", uk: "Папка"), path.parent().map(|n| n.to_string_lossy().into_owned()));
    add(t!("Размер файла", "File size", ja: "ファイル サイズ", pt: "Tamanho do arquivo", zh: "文件大小", cs: "Velikost souboru", es: "Tamaño del archivo", de: "Dateigröße", fr: "Taille du fichier", tr: "Dosya boyutu", tw: "檔案大小", ko: "파일 크기", uk: "Розмір файлу"), std::fs::metadata(&path).ok().map(|m| winrust_common::mft::human(m.len())));
    add(t!("Размеры", "Dimensions", ja: "大きさ", pt: "Dimensões", zh: "尺寸", cs: "Rozměry", es: "Dimensiones", de: "Abmessungen", fr: "Dimensions", tr: "Boyutlar", tw: "尺寸", ko: "크기", uk: "Розміри"), known.size.map(|(w, h)| format::dimensions(w, h)));
    let _ = picture(&path, known.page, &mut add);
    v
}

/// The part that comes out of the picture itself; nothing when it cannot be opened.
fn picture(path: &Path, page: u32, add: &mut dyn FnMut(&str, Option<String>)) -> Result<()> {
    decode::com_init();
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let dec = f.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let (count, format) = (dec.GetFrameCount()?, dec.GetContainerFormat()?);
        let frame = dec.GetFrame(page.min(count.max(1) - 1))?;
        let m = Meta(frame.GetMetadataQueryReader().ok());
        add(t!("Дата съёмки", "Date taken", ja: "撮影日時", pt: "Data da foto", zh: "拍摄日期", cs: "Datum pořízení", es: "Fecha de captura", de: "Aufnahmedatum", fr: "Date de prise de vue", tr: "Çekim tarihi", tw: "拍攝日期", ko: "찍은 날짜", uk: "Дата зйомки"), date(&m));
        add(t!("Камера", "Camera", ja: "カメラ", pt: "Câmera", zh: "相机", cs: "Fotoaparát", es: "Cámara", de: "Kamera", fr: "Appareil photo", tr: "Kamera", tw: "相機", ko: "카메라", uk: "Камера"), format::camera(m.text("/{ushort=271}", "System.Photo.CameraManufacturer"), m.text("/{ushort=272}", "System.Photo.CameraModel")));
        add(t!("Объектив", "Lens", ja: "レンズ", pt: "Lente", zh: "镜头", cs: "Objektiv", es: "Objetivo", de: "Objektiv", fr: "Objectif", tr: "Lens", tw: "鏡頭", ko: "렌즈", uk: "Об’єктив"), m.text("/exif/{ushort=42036}", "System.Photo.LensModel"));
        add(t!("Выдержка", "Exposure time", ja: "露出時間", pt: "Tempo de exposição", zh: "曝光时间", cs: "Doba expozice", es: "Tiempo de exposición", de: "Belichtungszeit", fr: "Temps d’exposition", tr: "Pozlama süresi", tw: "曝光時間", ko: "노출 시간", uk: "Витримка"), m.number("/exif/{ushort=33434}", "System.Photo.ExposureTime").and_then(format::exposure));
        add(t!("Диафрагма", "Aperture", ja: "絞り値", pt: "Abertura", zh: "光圈", cs: "Clona", es: "Apertura", de: "Blende", fr: "Ouverture", tr: "Diyafram", tw: "光圈", ko: "조리개", uk: "Діафрагма"), m.number("/exif/{ushort=33437}", "System.Photo.FNumber").and_then(format::aperture));
        add("ISO", m.number("/exif/{ushort=34855}", "System.Photo.ISOSpeed").filter(|n| *n >= 1.0).map(|n| format!("{n:.0}")));
        add(t!("Фокусное расстояние", "Focal length", ja: "焦点距離", pt: "Distância focal", zh: "焦距", cs: "Ohnisková vzdálenost", es: "Distancia focal", de: "Brennweite", fr: "Distance focale", tr: "Odak uzaklığı", tw: "焦距", ko: "초점 거리", uk: "Фокусна відстань"), m.number("/exif/{ushort=37386}", "System.Photo.FocalLength").and_then(|mm| format::focal(mm, m.number("/exif/{ushort=41989}", "System.Photo.FocalLengthInFilm"))));
        add(t!("Координаты", "Coordinates", ja: "座標", pt: "Coordenadas", zh: "坐标", cs: "Souřadnice", es: "Coordenadas", de: "Koordinaten", fr: "Coordonnées", tr: "Koordinatlar", tw: "座標", ko: "좌표", uk: "Координати"), place(&m));
        let bits = frame.GetPixelFormat().and_then(|g| f.CreateComponentInfo(&g)).and_then(|i| i.cast::<IWICPixelFormatInfo>()?.GetBitsPerPixel()).ok();
        add(t!("Глубина цвета", "Colour depth", ja: "色深度", pt: "Profundidade de cor", zh: "颜色深度", cs: "Barevná hloubka", es: "Profundidad de color", de: "Farbtiefe", fr: "Profondeur de couleur", tr: "Renk derinliği", tw: "色彩深度", ko: "색 심도", uk: "Глибина кольору"), bits.map(|b| tf!("{} бит", "{} bit", ja: "{} ビット", pt: "{} bits", zh: "{} 位", cs: "{} bitů", es: "{} bits", de: "{} Bit", fr: "{} bits", tr: "{} bit", tw: "{} 位元", ko: "{}비트", uk: "{} біт", b)));
        add(t!("Цветовой профиль", "Colour profile", ja: "カラー プロファイル", pt: "Perfil de cores", zh: "颜色配置文件", cs: "Barevný profil", es: "Perfil de color", de: "Farbprofil", fr: "Profil de couleur", tr: "Renk profili", tw: "色彩設定檔", ko: "색 프로필", uk: "Колірний профіль"), profile(&f, &frame));
        if count > 1 {
            if format == GUID_ContainerFormatTiff {
                add(t!("Страниц", "Pages", ja: "ページ数", pt: "Páginas", zh: "页数", cs: "Stránky", es: "Páginas", de: "Seiten", fr: "Pages", tr: "Sayfa", tw: "頁數", ko: "페이지", uk: "Сторінок"), Some(count.to_string()));
            } else if format == GUID_ContainerFormatGif || format == GUID_ContainerFormatWebp {
                add(t!("Кадров", "Frames", ja: "フレーム数", pt: "Quadros", zh: "帧数", cs: "Snímky", es: "Fotogramas", de: "Einzelbilder", fr: "Images", tr: "Kare", tw: "影格數", ko: "프레임", uk: "Кадрів"), Some(count.to_string()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Tag = (u16, u16, u32, Vec<u8>); // tag, type, count, value

    /// One TIFF directory at `at`; values over 4 bytes lie behind it.
    fn ifd(at: usize, tags: &[Tag]) -> Vec<u8> {
        let mut out = (tags.len() as u16).to_le_bytes().to_vec();
        let (mut behind, start) = (Vec::new(), at + 2 + tags.len() * 12 + 4);
        for (tag, kind, count, value) in tags {
            out.extend(tag.to_le_bytes());
            out.extend(kind.to_le_bytes());
            out.extend(count.to_le_bytes());
            if value.len() <= 4 {
                out.extend(value);
                out.resize(out.len() + 4 - value.len(), 0);
            } else {
                out.extend(((start + behind.len()) as u32).to_le_bytes());
                behind.extend(value);
                behind.resize(behind.len().next_multiple_of(4), 0);
            }
        }
        out.extend([0; 4]);
        out.extend(behind);
        out
    }

    /// A 1x1 photo with what a camera writes.
    fn photo() -> Vec<u8> {
        let short = |tag, v: u16| (tag, 3, 1, v.to_le_bytes().to_vec());
        let long = |tag, v: u32| (tag, 4, 1, v.to_le_bytes().to_vec());
        let text = |tag, s: &str| (tag, 2, s.len() as u32 + 1, [s.as_bytes(), &[0]].concat());
        let part = |v: &[(u32, u32)]| v.iter().flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat()).collect::<Vec<_>>();
        let ratio = |tag, v: &[(u32, u32)]| (tag, 5, v.len() as u32, part(v));
        let exif = ifd(1000, &[ratio(33434, &[(1, 250)]), ratio(33437, &[(28, 10)]), short(34855, 400), text(36867, "2024:05:01 18:34:56"), ratio(37386, &[(35, 1)]), short(41989, 53), text(42036, "XF35mmF1.4 R")]);
        let gps = ifd(2000, &[text(1, "N"), ratio(2, &[(48, 1), (51, 1), (2999, 100)]), text(3, "W"), ratio(4, &[(2, 1), (17, 1), (4012, 100)])]);
        let first = ifd(8, &[short(256, 1), short(257, 1), short(258, 8), short(259, 1), short(262, 1), text(271, "FUJIFILM"), text(272, "X-T5"), long(273, 3000), short(277, 1), short(278, 1), long(279, 1), long(34665, 1000), long(34853, 2000), ratio(65000, &[(1, 250)]), ratio(65001, &[(48, 1), (51, 1), (2999, 100)]), (65002, 10, 1, part(&[(-3i32 as u32, 2)]))]);
        let mut t = b"II*\0\x08\0\0\0".to_vec();
        for (at, data) in [(8, first), (1000, exif), (2000, gps), (3000, vec![128])] {
            t.resize(at, 0);
            t.extend(data);
        }
        t
    }

    fn wine() -> bool {
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        unsafe { GetProcAddress(GetModuleHandleW(windows_sys::w!("ntdll.dll")), c"wine_get_version".as_ptr().cast()).is_some() }
    }

    #[test]
    fn fractions_are_read_as_numbers() {
        decode::com_init();
        let p = std::env::temp_dir().join("photoview-fractions.tif");
        std::fs::write(&p, photo()).unwrap();
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let dec = f.CreateDecoderFromFilename(&HSTRING::from(p.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnLoad).unwrap();
            let m = Meta(dec.GetFrame(0).unwrap().GetMetadataQueryReader().ok());
            let get = |tag: u32| numbers(&m.get(&format!("/ifd/{{ushort={tag}}}")).unwrap()).unwrap();
            assert_eq!((get(256), get(65000), get(65001), get(65002)), (vec![1.0], vec![0.004], vec![48.0, 51.0, 29.99], vec![-1.5]));
            assert_eq!(m.text("/{ushort=272}", "nothing"), Some("X-T5".into()));
        }
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn a_photo_tells_how_it_was_taken_and_a_broken_file_only_what_it_is() {
        let p = std::env::temp_dir().join("photoview-details.tif");
        std::fs::write(&p, photo()).unwrap();
        let got = rows(&p, &Known { size: Some((1, 1)), page: 9 });
        let v: Vec<&str> = got.iter().skip(2).map(|r| r.value.as_str()).collect();
        if wine() {
            // it does not open the directories inside the first one
            assert_eq!(v, ["2.9 KB", "1 × 1", "FUJIFILM X-T5", "8 бит"]);
        } else {
            assert_eq!(v, ["2.9 KB", "1 × 1", "2024-05-01 18:34", "FUJIFILM X-T5", "XF35mmF1.4 R", "1/250 s", "f/2.8", "400", "35 mm (35 mm: 53 mm)", "48.858331, -2.294478", "8 бит"]);
        }
        std::fs::write(&p, "not a picture").unwrap();
        let got = rows(&p, &Known { size: None, page: 0 });
        assert_eq!(got.iter().map(|r| r.value.as_str()).collect::<Vec<_>>()[..1], ["photoview-details.tif"]);
        assert_eq!((got.len(), got[2].value.as_str()), (3, "13.0 B"));
        let _ = std::fs::remove_file(p);
    }
}
