//! The request for a scan. Devices are choosy, each in its own way: the same wish in several forms, the fullest first.
use super::{Able, Colour, Feed, Paper, Wanted};

pub const FORMS: usize = 4;

pub fn request(w: &Wanted, able: &Able, form: usize) -> String {
    let place = able.place(w.feed);
    let most = place.map(|p| (p.width, p.height)).filter(|s| s.0 > 0 && s.1 > 0).unwrap_or((2550, 4200));
    let (width, height) = match w.paper {
        Paper::Whole => most,
        Paper::Mm(a, b) => { let to = |mm: f32| (mm / 25.4 * 300.0).round() as u32; (to(a).min(most.0), to(b).min(most.1)) }
    };
    let dpi = place.and_then(|p| p.dpi.iter().min_by_key(|d| d.abs_diff(w.dpi))).copied().unwrap_or(w.dpi);
    let wish = if w.colour == Colour::Colour { "RGB24" } else { "Grayscale8" };
    // a scanner without grey scans in colour, and the other way round
    let colour = place.map(|p| &p.colours).filter(|c| !c.is_empty() && !c.iter().any(|c| c == wish)).and_then(|c| c.iter().find(|c| *c == "RGB24" || *c == "Grayscale8")).map_or(wish, |c| c.as_str());
    let both = w.feed == Feed::BothSides && able.both_sides;
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<scan:ScanSettings xmlns:scan=\"http://schemas.hp.com/imaging/escl/2011/05/03\" xmlns:pwg=\"http://www.pwg.org/schemas/2010/12/sm\">\n");
    x += &format!("<pwg:Version>{}</pwg:Version>\n", if form == 3 || able.version.is_empty() { "2.0" } else { &able.version });
    if form == 0 {
        let has = |i: &&str| able.intents.is_empty() || able.intents.iter().any(|a| a == i);
        if let Some(i) = ["Document", "TextAndGraphic"].iter().find(|i| has(i)) {
            x += &format!("<scan:Intent>{i}</scan:Intent>\n");
        }
    }
    if form <= 1 {
        x += &format!("<pwg:ScanRegions><pwg:ScanRegion><pwg:Height>{height}</pwg:Height><pwg:ContentRegionUnits>escl:ThreeHundredthsOfInches</pwg:ContentRegionUnits><pwg:Width>{width}</pwg:Width><pwg:XOffset>0</pwg:XOffset><pwg:YOffset>0</pwg:YOffset></pwg:ScanRegion></pwg:ScanRegions>\n");
    }
    if form == 0 || form == 3 {
        x += "<pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat>\n";
    }
    if form != 3 {
        x += "<scan:DocumentFormatExt>image/jpeg</scan:DocumentFormatExt>\n";
    }
    x += &format!("<pwg:InputSource>{}</pwg:InputSource>\n", if w.feed == Feed::Glass { "Platen" } else { "Feeder" });
    x += &format!("<scan:XResolution>{dpi}</scan:XResolution>\n<scan:YResolution>{dpi}</scan:YResolution>\n<scan:ColorMode>{colour}</scan:ColorMode>\n");
    if w.feed != Feed::Glass && (form == 0 || both) {
        x += &format!("<scan:Duplex>{both}</scan:Duplex>\n");
    }
    x + "</scan:ScanSettings>"
}
