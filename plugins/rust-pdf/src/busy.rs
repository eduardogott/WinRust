//! Work that takes longer, on its own thread, one at a time. What it says and what comes of it arrives in the window again.
use crate::state::*;
use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use winrust_common::t;
use winrust_gui::gui::*;

pub const WM_BUSY: u32 = WM_APP + 2;

type Thing = Box<dyn Any + Send>;
enum News { More(Thing), End(Option<Thing>) }
struct Work { each: Box<dyn FnMut(Thing)>, after: Box<dyn FnOnce(Thing)>, stop: Arc<AtomicBool> }

thread_local!(static WORK: RefCell<Option<Work>> = const { RefCell::new(None) });

/// What the work has to tell on its way, and whether it should end.
pub struct Tell<P> { main: isize, pub stop: Arc<AtomicBool>, what: PhantomData<fn(P)> }

impl<P: Send + 'static> Tell<P> {
    pub fn more(&self, p: P) {
        post(self.main, News::More(Box::new(p)));
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Relaxed)
    }
}

fn post(main: isize, n: News) {
    let b = Box::into_raw(Box::new(n));
    if unsafe { PostMessageW(main as HWND, WM_BUSY, 0, b as LPARAM) } == 0 {
        drop(unsafe { Box::from_raw(b) });
    }
}

/// `each` and `after` run in the window's thread. Nothing happens while other work goes on.
pub fn run<P: Send + 'static, T: Send + 'static>(what: &str, work: impl FnOnce(&Tell<P>) -> T + Send + 'static, mut each: impl FnMut(P) + 'static, after: impl FnOnce(T) + 'static) {
    if WORK.with_borrow(|w| w.is_some()) {
        return say(t!("Сначала должна закончиться текущая работа (Esc — прервать)", "Something else is still being done (Esc stops it)", ja: "別の処理を実行中です (Esc で中止)", pt: "Outra tarefa ainda está em andamento (Esc interrompe)", zh: "另一项工作仍在进行（按 Esc 停止）", es: "Aún hay otra tarea en curso (Esc la detiene)", de: "Es läuft noch etwas anderes (Esc bricht ab)", fr: "Une autre tâche est en cours (Échap l’interrompt)", tr: "Başka bir işlem sürüyor (Esc durdurur)", tw: "另一項工作仍在進行（按 Esc 停止）", uk: "Спершу має завершитися поточна робота (Esc — перервати)", ko: "다른 작업이 진행 중입니다(Esc로 중지)"));
    }
    let stop = Arc::new(AtomicBool::new(false));
    let tell = Tell { main: main_h() as isize, stop: stop.clone(), what: PhantomData };
    WORK.set(Some(Work {
        each: Box::new(move |p| if let Ok(p) = p.downcast() { each(*p) }),
        after: Box::new(move |t| if let Ok(t) = t.downcast() { after(*t) }),
        stop,
    }));
    with(|a| a.busy = true);
    say(what);
    let main = tell.main;
    let begun = std::thread::Builder::new().stack_size(16 << 20).spawn(move || {
        let r = pdf_core::guarded(|| Box::new(work(&tell)) as Thing);
        post(tell.main, News::End(r));
    });
    if begun.is_err() {
        post(main, News::End(None));
    }
}

pub fn news(lp: LPARAM) {
    match *unsafe { Box::from_raw(lp as *mut News) } {
        News::More(p) => {
            // taken out meanwhile: it may show a message, and then more news come in
            if let Some(mut w) = WORK.take() {
                (w.each)(p);
                WORK.set(Some(w));
            }
        }
        News::End(r) => {
            let w = WORK.take();
            with(|a| {
                a.busy = false;
                a.notice.clear();
            });
            match (w, r) {
                (Some(w), Some(r)) => (w.after)(r),
                _ => say(t!("Не удалось: внутренняя ошибка", "That did not work: an internal error", ja: "失敗しました: 内部エラー", pt: "Não funcionou: erro interno", zh: "操作失败：内部错误", es: "No se pudo: error interno", de: "Das hat nicht geklappt: interner Fehler", fr: "Échec : erreur interne", tr: "Olmadı: iç hata", tw: "作業失敗：內部錯誤", uk: "Не вдалося: внутрішня помилка", ko: "실패: 내부 오류")),
            }
            titles();
        }
    }
}

/// true: there was something to stop.
pub fn stop() -> bool {
    WORK.with_borrow(|w| w.as_ref().map(|w| w.stop.store(true, Relaxed))).is_some()
}
