//! The speed test's controls: the drive, the size, asking first, progress, cancel.
use super::run::{self, Results, Shared};
use super::speed::{self, SIZES_MB};
use super::{DRIVE_BOX, RESULT, SIZE_BOX, TEST, item};
use crate::gui::*;
use std::cell::RefCell;
use std::sync::{Arc, Mutex, atomic::Ordering::Relaxed};
use winrust_common::{t, tf};

pub const DONE: u32 = WM_APP + 2;
type Outcome = std::io::Result<Option<Results>>;
static OUTCOME: Mutex<Option<Outcome>> = Mutex::new(None);

thread_local! {
    static VOLUMES: RefCell<Vec<(String, u64, u64)>> = const { RefCell::new(Vec::new()) };
    static RUNNING: RefCell<Option<(Arc<Shared>, std::thread::JoinHandle<()>)>> = const { RefCell::new(None) };
}

fn start_text() -> &'static str {
    t!("Проверить скорость…", "Test speed…", tw: "測試速度…", uk: "Перевірити швидкість…", es: "Probar velocidad…", pt: "Testar velocidade…", de: "Tempo testen…", fr: "Tester la vitesse…")
}

pub fn create(h: HWND) {
    let drive = ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, DRIVE_BOX);
    let size = ctl(h, "COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST as u32, 0, SIZE_BOX);
    for mb in SIZES_MB {
        let words = if mb < 1024 { format!("{mb} MB") } else { format!("{} GB", mb / 1024) };
        send(size, CB_ADDSTRING, 0, w(&words).as_ptr() as isize);
    }
    send(size, CB_SETCURSEL, 1, 0);
    let volumes = run::volumes();
    for v in &volumes {
        send(drive, CB_ADDSTRING, 0, w(&v.0).as_ptr() as isize);
    }
    send(drive, CB_SETCURSEL, 0, 0);
    VOLUMES.set(volumes);
    ctl(h, "BUTTON", start_text(), WS_TABSTOP, 0, TEST);
    ctl(h, "STATIC", "", 0x80, 0, RESULT);
}

pub fn layout(h: HWND, y: i32) {
    let (cx, _) = client(h);
    place(item(h, DRIVE_BOX), px(8), y, px(80), px(300));
    place(item(h, SIZE_BOX), px(96), y, px(100), px(200));
    place(item(h, TEST), px(204), y - px(1), px(210), px(28));
    place(item(h, RESULT), px(424), y + px(4), cx - px(432), px(36));
}

fn running() -> bool {
    RUNNING.with_borrow(Option::is_some)
}

fn ask_and_start(h: HWND) {
    let at = send(item(h, DRIVE_BOX), CB_GETCURSEL, 0, 0).max(0) as usize;
    let size_at = send(item(h, SIZE_BOX), CB_GETCURSEL, 0, 0).max(0) as usize;
    let Some(root) = VOLUMES.with_borrow(|v| v.get(at).map(|v| v.0.clone())) else { return };
    let mb = SIZES_MB[size_at.min(SIZES_MB.len() - 1)];
    // the free space as it is now, not as the window found it
    let Some((_, free, total)) = run::volumes().into_iter().find(|v| v.0 == root) else { return };
    if !speed::room(free, total, mb << 20) {
        return info(h, t!("На этом диске слишком мало свободного места для проверки такого размера.", "This drive has too little free space for a test of this size.", tw: "此磁碟可用空間不足，無法進行此大小的測試。", uk: "На цьому диску замало вільного місця для перевірки такого розміру.", es: "La unidad tiene muy poco espacio libre para una prueba de este tamaño.", pt: "O disco tem pouco espaço livre para um teste deste tamanho.", de: "Zu wenig freier Platz auf diesem Laufwerk für einen Test dieser Größe.", fr: "Trop peu d’espace libre sur ce disque pour un test de cette taille."));
    }
    let ask = tf!("Проверить {0}? Будет создан временный файл на {1} МБ и удалён после. Запись понемногу расходует ресурс SSD; не выключайте диск.", "Test {0}? A temporary file of {1} MB is written and deleted afterwards. Writing wears an SSD a little; do not unplug the drive.", tw: "要測試 {0} 嗎？將寫入 {1} MB 的暫存檔，完成後刪除。寫入會稍微耗損 SSD；請勿拔除磁碟。", uk: "Перевірити {0}? Буде створено тимчасовий файл на {1} МБ і видалено після. Запис трохи зношує SSD; не відключайте диск.", es: "¿Probar {0}? Se escribe un archivo temporal de {1} MB y se borra después. Escribir desgasta un poco un SSD; no desconecte la unidad.", pt: "Testar {0}? Um arquivo temporário de {1} MB é gravado e apagado depois. Gravar desgasta um pouco o SSD; não desconecte o disco.", de: "{0} testen? Eine temporäre Datei mit {1} MB wird geschrieben und danach gelöscht. Schreiben nutzt eine SSD etwas ab; Laufwerk nicht trennen.", fr: "Tester {0} ? Un fichier temporaire de {1} Mo est écrit puis supprimé. L’écriture use un peu un SSD ; ne débranchez pas le disque.", root, mb);
    if !confirm(h, &ask) || running() {
        return;
    }
    begin(h, run::test_path(&root), mb << 20);
}

pub fn begin(h: HWND, path: std::path::PathBuf, bytes: u64) {
    let shared = Arc::new(Shared::default());
    let (theirs, owner) = (shared.clone(), h as isize);
    let thread = std::thread::spawn(move || {
        let outcome = run::measure(&path, bytes, &theirs);
        *OUTCOME.lock().unwrap_or_else(|e| e.into_inner()) = Some(outcome);
        unsafe { PostMessageW(owner as HWND, DONE, 0, 0) };
    });
    RUNNING.set(Some((shared, thread)));
    set_text(item(h, TEST), t!("Отменить проверку", "Cancel the test", tw: "取消測試", uk: "Скасувати перевірку", es: "Cancelar la prueba", pt: "Cancelar o teste", de: "Test abbrechen", fr: "Annuler le test"));
    unsafe { SetTimer(h, 1, 200, None) };
    tick(h);
}

pub fn command(h: HWND, id: usize) {
    if id != TEST {
        return;
    }
    match RUNNING.with_borrow(|r| r.as_ref().map(|r| r.0.cancel.store(true, Relaxed))) {
        Some(()) => {}
        None => ask_and_start(h),
    }
}

pub fn tick(h: HWND) {
    if let Some(p) = RUNNING.with_borrow(|r| r.as_ref().map(|r| r.0.percent.load(Relaxed))) {
        set_text(item(h, RESULT), &format!("{p} %"));
    }
}

pub fn text_of(r: &Results) -> String {
    let line = |x: super::speed::Rate| format!("{:.0} MB/s", x.mb_per_s);
    let small = |x: super::speed::Rate| format!("{:.1} MB/s ({:.0} IOPS)", x.mb_per_s, x.per_second);
    tf!("Подряд: чтение {}, запись {}\r\nСлучайно 4 КБ (по одному): чтение {}, запись {}", "Sequential: read {}, write {}\r\nRandom 4K (one at a time): read {}, write {}", tw: "循序：讀取 {}，寫入 {}\r\n隨機 4K（單佇列）：讀取 {}，寫入 {}", uk: "Послідовно: читання {}, запис {}\r\nВипадково 4 КБ (по одному): читання {}, запис {}", es: "Secuencial: lectura {}, escritura {}\r\nAleatorio 4K (de uno en uno): lectura {}, escritura {}", pt: "Sequencial: leitura {}, gravação {}\r\nAleatório 4K (um por vez): leitura {}, gravação {}", de: "Sequenziell: Lesen {}, Schreiben {}\r\nZufällig 4K (einzeln): Lesen {}, Schreiben {}", fr: "Séquentiel : lecture {}, écriture {}\r\nAléatoire 4K (un par un) : lecture {}, écriture {}", line(r.read), line(r.write), small(r.random_read), small(r.random_write))
}

pub fn done(h: HWND) {
    let Some(outcome) = OUTCOME.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    if let Some((_, thread)) = RUNNING.take() {
        let _ = thread.join();
    }
    unsafe { KillTimer(h, 1) };
    set_text(item(h, TEST), start_text());
    let words = match outcome {
        Ok(Some(r)) => text_of(&r),
        Ok(None) => t!("Отменено, временный файл удалён.", "Cancelled; the temporary file is gone.", tw: "已取消，暫存檔已刪除。", uk: "Скасовано, тимчасовий файл видалено.", es: "Cancelado; el archivo temporal se borró.", pt: "Cancelado; o arquivo temporário foi apagado.", de: "Abgebrochen; die temporäre Datei ist gelöscht.", fr: "Annulé ; le fichier temporaire est supprimé.").into(),
        Err(e) => {
            set_text(item(h, RESULT), "");
            return info(h, &format!("{}: {e}", t!("Проверка не удалась (в корне системного диска обычно нельзя создавать файлы без прав)", "The test failed (the top of a drive may not be writable without rights)", tw: "測試失敗（沒有權限時可能無法寫入磁碟根目錄）", uk: "Перевірка не вдалася (у корені диска може бути не можна писати без прав)", es: "La prueba falló (quizá no se pueda escribir en la raíz sin permisos)", pt: "O teste falhou (talvez não se possa gravar na raiz sem permissão)", de: "Test fehlgeschlagen (im Stammordner darf man evtl. nicht ohne Rechte schreiben)", fr: "Le test a échoué (la racine n’est peut-être pas accessible en écriture)")));
        }
    };
    set_text(item(h, RESULT), &words);
}

/// The window is going away: the test stops.
pub fn stop() {
    RUNNING.with_borrow(|r| r.iter().for_each(|r| r.0.cancel.store(true, Relaxed)));
}

/// Its thread is waited for, so that the file is closed (and gone) before the program ends.
pub fn wait() {
    if let Some((_, thread)) = RUNNING.take() {
        let _ = thread.join();
    }
}
