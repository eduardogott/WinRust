//! Scanners with a driver, on a cable or not: through Windows' own scanning, the one its Scan app uses.
use pdf_core::scan::{Colour, Feed, Paper, Wanted};
use std::path::{Path, PathBuf};
use windows::{
    Devices::Enumeration::DeviceInformation,
    Devices::Scanners::*,
    Foundation::Rect,
    Storage::StorageFolder,
    core::{HSTRING, Interface, Result},
};

/// (id, name)
pub fn all() -> Vec<(String, String)> {
    let look = || -> Result<Vec<(String, String)>> {
        let found = DeviceInformation::FindAllAsyncDeviceClass(windows::Devices::Enumeration::DeviceClass::ImageScanner)?.join()?;
        found.into_iter().map(|d| Ok((d.Id()?.to_string(), d.Name()?.to_string()))).collect()
    };
    look().unwrap_or_default()
}

/// A folder for the pages on their way: emptied and removed at the end.
struct Room(PathBuf);

impl Room {
    fn new() -> std::io::Result<Room> {
        let p = std::env::temp_dir().join(format!("winrust-scan-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
        std::fs::create_dir(&p)?;
        Ok(Room(p))
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn format(c: &IImageScannerFormatConfiguration) -> Result<()> {
    for f in [ImageScannerFormat::Jpeg, ImageScannerFormat::Png, ImageScannerFormat::DeviceIndependentBitmap] {
        if c.IsFormatSupported(f)? {
            return c.SetFormat(f);
        }
    }
    Ok(())
}

fn source(c: &IImageScannerSourceConfiguration, w: &Wanted) -> Result<()> {
    let mode = if w.colour == Colour::Grey { ImageScannerColorMode::Grayscale } else { ImageScannerColorMode::Color };
    if c.IsColorModeSupported(mode)? {
        c.SetColorMode(mode)?;
    }
    let (least, most) = (c.MinResolution()?, c.MaxResolution()?);
    let dpi = |least: f32, most: f32| (w.dpi as f32).max(least).min(most);
    c.SetDesiredResolution(ImageScannerResolution { DpiX: dpi(least.DpiX, most.DpiX), DpiY: dpi(least.DpiY, most.DpiY) })
}

fn area(c: &IImageScannerSourceConfiguration, paper: Paper) -> Result<()> {
    let Paper::Mm(w, h) = paper else { return Ok(()) };
    let most = c.MaxScanArea()?;
    let area = Rect { X: 0.0, Y: 0.0, Width: (w / 25.4).min(most.Width), Height: (h / 25.4).min(most.Height) };
    c.SetSelectedScanRegion(area)
}

/// The pages as they are in the files the driver wrote, with their resolution.
pub fn scan(id: &str, w: &Wanted, stop: &dyn Fn() -> bool, mut page: impl FnMut(Vec<u8>, u32)) -> std::result::Result<(), String> {
    let room = Room::new().map_err(|e| e.to_string())?;
    run(id, w, stop, &room.0, &mut page).map_err(|e| e.message().to_string())
}

fn run(id: &str, w: &Wanted, stop: &dyn Fn() -> bool, dir: &Path, page: &mut dyn FnMut(Vec<u8>, u32)) -> Result<()> {
    let s = ImageScanner::FromIdAsync(&HSTRING::from(id))?.join()?;
    let from = if w.feed == Feed::Glass && s.IsScanSourceSupported(ImageScannerScanSource::Flatbed)? { ImageScannerScanSource::Flatbed } else { ImageScannerScanSource::Feeder };
    let dpi = if from == ImageScannerScanSource::Flatbed {
        let c = s.FlatbedConfiguration()?;
        format(&c.cast()?)?;
        let c: IImageScannerSourceConfiguration = c.cast()?;
        source(&c, w)?;
        area(&c, w.paper)?;
        c.ActualResolution()?.DpiX
    } else {
        let f = s.FeederConfiguration()?;
        format(&f.cast()?)?;
        let c: IImageScannerSourceConfiguration = f.cast()?;
        source(&c, w)?;
        area(&c, w.paper)?;
        f.SetMaxNumberOfPages(0)?; // all of them
        if f.CanScanDuplex()? {
            f.SetDuplex(w.feed == Feed::BothSides)?;
        }
        c.ActualResolution()?.DpiX
    };
    let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let work = s.ScanFilesToFolderAsync(from, &folder)?;
    // the pages are taken as they come; the last one of them may still be written, so it waits
    let mut done = 0;
    let mut ended = false;
    while !ended {
        ended = work.Status()?.0 != 0; // AsyncStatus::Started
        if stop() {
            work.Cancel()?;
            return Ok(());
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        files.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.created()).ok());
        let ready = if ended { files.len() } else { files.len().saturating_sub(1) };
        for p in files.iter().take(ready).skip(done) {
            if let Ok(b) = std::fs::read(p) {
                page(b, dpi as u32);
            }
        }
        done = done.max(ready);
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    work.GetResults().map(|_| ())
}

