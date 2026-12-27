use super::*;

pub(super) struct Panel {
    pub(super) bar: Rect,
    counter: Rect,
    strip: Rect, // the buttons share it
    side: bool,  // one below another
}

impl Panel {
    fn buttons(&self, n: usize) -> Vec<Rect> {
        let (s, n) = (self.strip, n as i32);
        (0..n).map(|i| if self.side {
            Rect { top: s.top + s.h() * i / n, bottom: s.top + s.h() * (i + 1) / n, ..s }
        } else {
            Rect { left: s.left + s.w() * i / n, right: s.left + s.w() * (i + 1) / n, ..s }
        }).collect()
    }
}

/// What the buttons do, left to right.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Act { Auto, Manual, Finish, Copy, Edit, Save, Pin, Cancel }

fn acts(phase: Phase) -> &'static [Act] {
    if phase == Phase::Export { &[Act::Copy, Act::Edit, Act::Save, Act::Pin, Act::Cancel] } else { &[Act::Auto, Act::Manual, Act::Finish, Act::Cancel] }
}

pub(super) fn layout(area: Rect, screen: Rect, scale: f32) -> Panel {
    let px = |n: i32| (scale * n as f32).round() as i32;
    let (pad, gap, bh) = (px(5), px(10), px(32));
    let (cw, bw) = (px(198), px(86));
    let horizontal = (cw + 5 * bw + 2 * pad, bh + 2 * pad);
    let vertical = (cw + 2 * pad, bh * 6 + 2 * pad);
    let (w, h) = horizontal;
    let above = area.top - gap - h;
    let below = area.bottom + gap;
    let beside = area.right + gap + vertical.0 <= screen.right || area.left - gap - vertical.0 >= screen.left;
    let side = above<screen.top && below + h>screen.bottom && beside && vertical.1 <= screen.h();
    let (x, y, width, height) = if side {
        let x = if area.right + gap + vertical.0 <= screen.right { area.right + gap } else { area.left - gap - vertical.0 };
        let y = ((area.top + area.bottom - vertical.1) / 2).clamp(screen.top, screen.bottom - vertical.1);
        (x, y, vertical.0, vertical.1)
    } else {
        let x = ((area.left + area.right - w) / 2).clamp(screen.left, (screen.right - w).max(screen.left));
        let y = if below + h <= screen.bottom { below } else if above >= screen.top { above } else { screen.top + gap };
        (x, y, w, h)
    };
    let bar = Rect::from_corners((x, y), (x + width, y + height));
    let counter = Rect::from_corners((x + pad, y + pad), (x + pad + cw, y + pad + bh));
    let strip = if side {
        Rect { top: counter.bottom, bottom: counter.bottom + 5 * bh, ..counter }
    } else {
        Rect { left: counter.right, right: counter.right + 5 * bw, ..counter }
    };
    Panel { bar, counter, strip, side }
}


enum Output { Copy, Edit, Save, Pin }

unsafe fn failed(hw: HWND, message: &'static str) {
    SESSION.with_borrow_mut(|slot| {
        if let Some(s) = slot { s.set_phase(hw, Phase::Export, message); }
    });
}

unsafe fn output(hw: HWND, kind: Output) {
    let path = if matches!(kind, Output::Save) {
        let Some(path) = crate::settings::pick_file(hw, true, "PNG (*.png)\0*.png\0", "png", "WinRust.png") else { return };
        Some(path)
    } else { None };
    let app = ST.with_borrow(|slot| slot.as_ref().map(|s| s.app.clone())).unwrap_or_default();
    let Some((bmp, area, screen, h)) = SESSION.with_borrow(|slot| {
        let s = slot.as_ref()?;
        Some((s.bitmap()?, s.view.rect, s.screen, s.image.height() as i32))
    }) else {
        failed(hw, t!("Не удалось создать длинный снимок", "Could not create scrolling capture", zh: "无法创建长截屏画布", tw: "無法建立長截圖畫布", ja: "スクロール画像を作成できません", pt: "Não foi possível criar a captura", cs: "Nelze vytvořit dlouhý snímek", es: "No se pudo crear la captura larga", de: "Scrollaufnahme konnte nicht erstellt werden", fr: "Création de la capture impossible", tr: "Uzun görüntü oluşturulamadı", ko: "스크롤 캡처를 만들 수 없습니다"));
        return;
    };
    let ok = match kind {
        Output::Copy => crate::copy_bitmap(bmp),
        // the overlay goes first: the editor must not open behind it
        Output::Edit => {
            ShowWindow(hw, SW_HIDE);
            let ok = actions::edit(bmp, &app);
            if !ok { ShowWindow(hw, SW_SHOW); }
            ok
        }
        Output::Save => {
            let ok = crate::shot::encode(bmp, std::path::Path::new(path.as_ref().unwrap()),"png");
            DeleteObject(bmp);
            ok
        }
        Output::Pin => {
            pin::spawn_long(bmp, area, screen, h);
            true
        }
    };
    if ok {
        DestroyWindow(hw);
        if matches!(kind, Output::Copy | Output::Save) { crate::shot::success(path.as_deref().unwrap_or("")); }
    } else {
        failed(hw, t!("Не удалось экспортировать длинный снимок. Повторите попытку.", "Could not export scrolling capture. Try again.", zh: "长截屏导出失败，请重试", tw: "長截圖匯出失敗，請重試", ja: "スクロール画像の出力に失敗しました。再試行してください", pt: "Falha ao exportar. Tente novamente.", cs: "Export snímku se nezdařil. Zkuste to znovu.", es: "Error al exportar. Inténtalo de nuevo.", de: "Export fehlgeschlagen. Erneut versuchen.", fr: "Échec de l’exportation. Réessayez.", tr: "Aktarılamadı, tekrar deneyin.", ko: "긴 캡처 내보내기 실패. 다시 시도하세요"));
    }
}

unsafe fn run(hw: HWND, act: Act) {
    // a key may ask for what this phase has no button for
    if !SESSION.with_borrow(|slot| slot.as_ref().is_some_and(|s| acts(s.phase).contains(&act))) { return; }
    match act {
        Act::Cancel => { DestroyWindow(hw); }
        Act::Copy => output(hw, Output::Copy),
        Act::Edit => output(hw, Output::Edit),
        Act::Save => output(hw, Output::Save),
        Act::Pin => output(hw, Output::Pin),
        Act::Finish => tick(hw, true),
        Act::Auto | Act::Manual => SESSION.with_borrow_mut(|slot| if let Some(s) = slot {
            s.set_phase(hw, if act == Act::Auto { Phase::Auto } else { Phase::Manual }, "");
        }),
    }
}

fn name(act: Act) -> &'static str {
    match act {
        Act::Copy => t!("Копировать", "Copy", zh: "复制", tw: "複製", ja: "コピー", pt: "Copiar", cs: "Kopírovat", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", ko: "복사", uk: "Копіювати"),
        Act::Edit => t!("Изменить", "Edit", zh: "编辑", tw: "編輯", ja: "編集", pt: "Editar", cs: "Upravit", es: "Editar", de: "Bearbeiten", fr: "Modifier", tr: "Düzenle", ko: "편집", uk: "Змінити"),
        Act::Save => t!("В PNG", "Save PNG", zh: "另存为 PNG", tw: "另存為 PNG", ja: "PNG 保存", pt: "Salvar PNG", cs: "Uložit PNG", es: "Guardar PNG", de: "Als PNG", fr: "En PNG", tr: "PNG kaydet", ko: "PNG 저장", uk: "У PNG"),
        Act::Pin => t!("Закрепить", "Pin", zh: "贴图", tw: "釘圖", ja: "ピン留め", pt: "Fixar", cs: "Připnout", es: "Fijar", de: "Anheften", fr: "Épingler", tr: "Sabitle", ko: "고정", uk: "Закріпити"),
        Act::Cancel => t!("Отмена", "Cancel", zh: "取消", tw: "取消", ja: "キャンセル", pt: "Cancelar", cs: "Zrušit", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", ko: "취소", uk: "Скасувати"),
        Act::Auto => t!("Авто", "Auto scroll", zh: "自动滚动", tw: "自動捲動", ja: "自動", pt: "Automático", cs: "Auto", es: "Automático", de: "Automatisch", fr: "Auto", tr: "Otomatik", ko: "자동 스크롤", uk: "Авто"),
        Act::Manual => t!("Вручную", "Manual", zh: "手动滚轮", tw: "手動滾輪", ja: "手動", pt: "Manual", cs: "Ručně", es: "Manual", de: "Manuell", fr: "Manuel", tr: "Elle", ko: "수동 스크롤", uk: "Вручну"),
        Act::Finish => t!("Стоп", "Stop", zh: "停止", tw: "停止", ja: "停止", pt: "Parar", cs: "Zastavit", es: "Parar", de: "Stopp", fr: "Arrêter", tr: "Durdur", ko: "중지", uk: "Стоп"),
    }
}

unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(hw, &mut ps);
    SESSION.with_borrow(|slot | ST.with_borrow(|state|{
        let (Some(s), Some(st)) = (slot, state) else { return };
        let p = pal();
        let px = |d: f32|(d * st.scale).round() as i32;
        let brush = CreateSolidBrush(p.accent);
        FillRect(dc, &ps.rcPaint, brush);
        DeleteObject(brush);
        let panel = &s.panel;
        draw_rrect(dc, panel.bar, p.bg, Some(p.line), px(10.));
        let old = SelectObject(dc, st.f_ui);
        SetBkMode(dc, TRANSPARENT as i32);
        let draw = |rect: Rect, txt: &str, col: u32| {
            SetTextColor(dc, col);
            DrawTextW(dc, crate::wide(txt).as_ptr(), -1, &mut to_win_rect(rect), DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        };
        let mut info = format!("{} px · {} {}", s.image.height(), s.image.frames, t!("кадр.", "frames", zh: "张", tw: "張", ja: "枚", pt: "quadros", cs: "snímků", es: "tomas", de: "Bilder", fr: "images", tr: "kare", ko: "장"));
        if !s.status.is_empty() {
            info = format!("{} px · {}", s.image.height(), s.status);
        }
        draw(panel.counter, &info, p.text);
        let selected = match s.phase { Phase::Export => Act::Copy, Phase::Auto => Act::Auto, Phase::Manual => Act::Manual, Phase::Paused => Act::Finish };
        let list = acts(s.phase);
        for (i, (&act, r)) in list.iter().zip(panel.buttons(list.len())).enumerate() {
            if act == selected || s.hover == Some(i) {
                draw_rrect(dc, r, if act == selected { p.accent } else { p.hover }, None, px(7.));
            }
            let word = if act == Act::Finish && s.phase == Phase::Paused {
                // nothing is running any more that could be stopped
                t!("Готово", "Finish", zh: "完成", tw: "完成", ja: "完了", pt: "Concluir", cs: "Hotovo", es: "Terminar", de: "Fertig", fr: "Terminer", tr: "Bitir", ko: "완료", uk: "Готово")
            } else {
                name(act)
            };
            draw(r, word, if act == selected { on_accent() } else { p.text });
        }
        SelectObject(dc, old);
    }));
    EndPaint(hw, &ps);
}

pub(in crate::clip) unsafe fn dispatch(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pt = ((lp & 0xffff) as i16 as i32, (lp>>16) as i16 as i32);
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(hw),
        WM_SETCURSOR => { SetCursor(LoadCursorW(null_mut(), IDC_ARROW)); return 1; }
        WM_TIMER if wp == TICK => tick(hw, false),
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN => {
            let hit = SESSION.with_borrow_mut(|slot| {
                let s = slot.as_mut()?;
                let hit = s.panel.buttons(acts(s.phase).len()).iter().position(|r|msg != WM_MOUSELEAVE && r.contains(pt));
                if s.hover != hit {
                    s.hover = hit;
                    InvalidateRect(hw, &to_win_rect(s.panel.bar), 0);
                    if hit.is_some() {
                        TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE, hwndTrack: hw, dwHoverTime: 0});
                    }
                }
                hit
            });
            let act = hit.and_then(|i| SESSION.with_borrow(|slot| slot.as_ref().and_then(|s| acts(s.phase).get(i).copied())));
            if let Some(act) = act.filter(|_| msg == WM_LBUTTONDOWN) { run(hw, act); }
        }
        // Windows normally routes the real wheel through the open region.
        // Forward it only when the user's wheel policy targets the focus window.
        WM_MOUSEWHEEL => SESSION.with_borrow(|slot| {
            if let Some(s) = slot && matches!(s.phase, Phase::Auto | Phase::Manual) && s.view.rect.contains(pt)
                && let Some(t) = s.target(POINT { x: pt.0, y: pt.1}) && t != hw {
                PostMessageW(t, msg, wp, lp);
            }
        }),
        WM_KEYDOWN if lp & (1 << 30) == 0 => {
            let ready = SESSION.with_borrow(|slot|slot.as_ref().is_some_and(|s|s.phase == Phase::Export));
            match wp as u16 {
                VK_RETURN | VK_ESCAPE if !ready => tick(hw, true),
                VK_RETURN => run(hw, Act::Copy),
                VK_ESCAPE => run(hw, Act::Cancel),
                k if ready && GetKeyState(VK_CONTROL as i32) < 0 => match k {
                    VK_C => run(hw, Act::Copy), VK_E => run(hw, Act::Edit), VK_S => run(hw, Act::Save), VK_T => run(hw, Act::Pin), _ => {}
                },
                _ => {}
            }
        }
        _ => return DefWindowProcW(hw, msg, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_stay_outside_the_viewport_above_below_or_beside_it() {
        let screen = Rect::from_corners((-1920, 0), (0, 1080));
        for area in [Rect::from_corners((-1750, 700), (-250, 1080)),
                     Rect::from_corners((-1740, 0), (-80, 920)),
                     Rect::from_corners((-1920, 0), (-550, 1080))] {
            let panel = layout(area, screen, 1.5);
            assert!(!panel.bar.intersects(area));
            assert_eq!(panel.bar.clamp_to(screen), panel.bar);
            for n in [4, 5] {
                for b in panel.buttons(n) { assert_eq!(b.clamp_to(panel.bar), b); }
            }
        }
    }
}
