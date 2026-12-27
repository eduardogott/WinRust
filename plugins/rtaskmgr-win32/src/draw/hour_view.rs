//! "Last hour": five graphs over the same 60 minutes and, beside them, what was busy at the chosen moment.
use crate::{app::*, data::{*, hour::{self, Point}}, model::{fmt_cpu, fmt_disk_ru, fmt_mem_ru, fmt_net_ru}, ui::*};
use winapi::shared::windef::POINT;

const SIDE: f64 = 270.0;
/// Points further apart than this are not joined: the task manager was paused or the PC slept.
const GAP: f64 = 25.0;

pub struct HourLay {
    /// Label above, graph below, for each resource.
    pub graphs: [(R, R); 5],
    pub side: R,
}

pub fn hour_layout(m: R, s: f64) -> HourLay {
    let px = |v: f64| (v * s).round() as i32;
    let side_w = px(SIDE).min(m.w() / 2);
    let right = m.r - side_w - px(16.0);
    let (lab, gap, foot) = (px(18.0), px(6.0), px(18.0));
    let each = ((m.h() - foot - gap * 4) / 5).max(lab + px(12.0));
    let graphs = std::array::from_fn(|i| {
        let t = m.t + i as i32 * (each + gap);
        (R::new(m.l, t, right, t + lab), R::new(m.l, t + lab, right, t + each))
    });
    HourLay { graphs, side: R::new(m.r - side_w, m.t, m.r, m.b) }
}

/// The moment under x, in seconds since the start; the graph ends at `now`.
pub fn hour_time(g: R, x: i32, now: f64) -> f64 {
    now - f64::from(g.r - x.clamp(g.l, g.r)) / f64::from(g.w().max(1)) * hour::SPAN
}

fn title(r: usize) -> &'static str {
    match r {
        hour::CPU => t!("ЦП", "CPU", ja: "CPU", pt: "CPU", zh: "CPU", es: "CPU", de: "CPU", fr: "Processeur", tr: "CPU", tw: "CPU", uk: "ЦП"),
        hour::MEM => t!("Память", "Memory", ja: "メモリ", pt: "Memória", zh: "内存", es: "Memoria", de: "Arbeitsspeicher", fr: "Mémoire", tr: "Bellek", tw: "記憶體", uk: "Пам’ять"),
        hour::DISK => t!("Диск", "Disk", ja: "ディスク", pt: "Disco", zh: "磁盘", es: "Disco", de: "Datenträger", fr: "Disque", tr: "Disk", tw: "磁碟", uk: "Диск"),
        hour::NET => t!("Сеть", "Network", ja: "ネットワーク", pt: "Rede", zh: "网络", es: "Red", de: "Netzwerk", fr: "Réseau", tr: "Ağ", tw: "網路", uk: "Мережа"),
        hour::GPU => t!("ГП", "GPU", ja: "GPU", pt: "GPU", zh: "GPU", es: "GPU", de: "GPU", fr: "Processeur graphique", tr: "GPU", tw: "GPU", uk: "ГП"),
        _ => "",
    }
}

fn total(r: usize, p: &Point) -> String {
    let v = p.total[r];
    if r == hour::NET { fmt_net_ru(f64::from(v), true) } else { fmt_cpu(v) }
}

fn of_program(r: usize, v: f32) -> String {
    match r {
        hour::MEM => fmt_mem_ru(v as u64),
        hour::DISK => fmt_disk_ru(f64::from(v)),
        hour::NET => fmt_net_ru(f64::from(v), true),
        _ => fmt_cpu(v),
    }
}

/// "12 s ago", "14 min ago".
fn ago(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s < 60 {
        tf!("{s} с назад", "{s} s ago", ja: "{s} 秒前", pt: "há {s} s", zh: "{s} 秒前", es: "hace {s} s", de: "vor {s} s", fr: "il y a {s} s", tr: "{s} sn önce", tw: "{s} 秒前", uk: "{s} с тому")
    } else {
        let m = s / 60;
        tf!("{m} мин назад", "{m} min ago", ja: "{m} 分前", pt: "há {m} min", zh: "{m} 分钟前", es: "hace {m} min", de: "vor {m} Min.", fr: "il y a {m} min", tr: "{m} dk önce", tw: "{m} 分鐘前", uk: "{m} хв тому")
    }
}

impl App {
    pub(super) fn draw_hour(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay, pinned: Option<f64>) {
        let th = g.th;
        let l = hour_layout(lay.perf_main, g.s);
        let now = d.now();
        let over = l.graphs.iter().find(|gr| gr.1.contains(ui.mouse.0, ui.mouse.1) || gr.0.contains(ui.mouse.0, ui.mouse.1));
        let at = pinned.or_else(|| over.map(|gr| hour_time(gr.1, ui.mouse.0, now)));
        let chosen = d.hour.nearest(at.unwrap_or(now)).map(|i| &d.hour.points[i]);
        let colors = [th.accent, Rgb(175, 82, 222), Rgb(48, 209, 88), Rgb(255, 159, 10), Rgb(100, 210, 255)];
        let x_of = |gr: R, at: f64| gr.r - ((now - at) / hour::SPAN * f64::from(gr.w())).round() as i32;

        for (r, &(label, graph)) in l.graphs.iter().enumerate() {
            let top = if r == hour::NET { d.hour.points.iter().map(|p| p.total[r]).fold(125_000.0, f32::max) } else { 100.0 };
            let value = chosen.map_or_else(String::new, |p| total(r, p));
            g.text(label, title(r), Font::Small, th.dim);
            g.text_right(label, &value, Font::Small, th.text);
            g.fill(graph, th.bg.lerp(if th.dark { Rgb(0, 0, 0) } else { Rgb(255, 255, 255) }, 0.12));
            g.with_clip(graph.inset(1), || {
                let y_of = |v: f32| graph.b - 1 - ((v / top).clamp(0.0, 1.0) * (graph.h() - 2) as f32) as i32;
                let mut line: Vec<POINT> = Vec::with_capacity(d.hour.points.len());
                let mut last = f64::MIN;
                let flush = |line: &mut Vec<POINT>| {
                    if let (Some(first), Some(end)) = (line.first().copied(), line.last().copied()) {
                        let mut shape = line.clone();
                        shape.push(POINT { x: end.x, y: graph.b });
                        shape.push(POINT { x: first.x, y: graph.b });
                        g.polygon(&shape, th.bg.lerp(colors[r], 0.28));
                        g.polyline(line, colors[r], g.px(1.5).max(1));
                    }
                    line.clear();
                };
                for p in &d.hour.points {
                    if p.at - last > GAP {
                        flush(&mut line);
                        // a point stands for the ten seconds before it
                        line.push(POINT { x: x_of(graph, p.at - hour::STEP), y: y_of(p.total[r]) });
                    }
                    line.push(POINT { x: x_of(graph, p.at), y: y_of(p.total[r]) });
                    last = p.at;
                }
                flush(&mut line);
            });
            g.frame(graph, th.bg.lerp(colors[r], 0.6));
            if let Some(p) = chosen.filter(|_| at.is_some()) {
                g.vline(x_of(graph, p.at).clamp(graph.l, graph.r - 1), graph.t, graph.b, th.text);
            }
        }
        let last = l.graphs[4].1;
        let foot = R::new(last.l, last.b, last.r, last.b + g.px(18.0));
        g.text(foot, &ago(hour::SPAN), Font::Small, th.dim);
        g.text_right(foot, "0", Font::Small, th.dim);

        let side = l.side;
        let line = g.px(18.0);
        let mut y = side.t;
        let mut row = |left: &str, right: &str, font: Font, color: Rgb, gap: i32| {
            y += gap;
            let right_w = if right.is_empty() { 0 } else { g.text_w(right, font) + g.px(8.0) };
            g.text(R::new(side.l, y, side.r - right_w, y + line), left, font, color);
            g.text_right(R::new(side.r - right_w, y, side.r, y + line), right, font, color);
            y += line;
        };
        let Some(p) = chosen else {
            let empty = t!("Пока пусто: точка добавляется каждые 10 секунд, пока работает диспетчер задач.", "Nothing yet: a point is added every 10 seconds while Task Manager runs.", ja: "まだ記録がありません。タスク マネージャーの実行中、10 秒ごとに追加されます。", pt: "Ainda vazio: um ponto é adicionado a cada 10 segundos enquanto o Gerenciador de Tarefas está em execução.", zh: "暂无数据：任务管理器运行时每 10 秒记录一次。", es: "Aún vacío: se añade un punto cada 10 segundos mientras el Administrador de tareas está abierto.", de: "Noch leer: Solange der Task-Manager läuft, kommt alle 10 Sekunden ein Punkt dazu.", fr: "Encore vide : un point est ajouté toutes les 10 secondes tant que le Gestionnaire des tâches fonctionne.", tr: "Henüz boş: Görev Yöneticisi çalışırken her 10 saniyede bir nokta eklenir.", tw: "尚無資料：工作管理員執行時每 10 秒記錄一次。", uk: "Поки порожньо: точка додається кожні 10 секунд, поки працює Диспетчер завдань.");
            g.text_wrapped(side, empty, Font::Ui, th.dim);
            return;
        };
        let (h, m, s) = p.clock;
        row(&format!("{h:02}:{m:02}:{s:02}"), &ago(now - p.at), Font::Semibold, th.text, 0);
        for r in 0..5 {
            row(title(r), &total(r, p), Font::Semibold, colors[r], g.px(6.0));
            for (name, v) in &p.top[r] {
                row(name, &of_program(r, *v), Font::Small, th.text, 0);
            }
            if r == hour::NET && d.etw.is_none() {
                let why = t!("по программам — нужен администратор", "per program: administrator needed", ja: "プログラム別は管理者権限が必要", pt: "por programa: requer administrador", zh: "按程序统计需要管理员权限", es: "por programa: se necesita administrador", de: "je Programm: Administrator nötig", fr: "par programme : administrateur requis", tr: "program bazında: yönetici gerekli", tw: "依程式統計需要系統管理員", uk: "за програмами — потрібен адміністратор");
                row(why, "", Font::Small, th.dim, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphs_and_the_list_do_not_overlap() {
        for (w, h, s) in [(600, 440, 1.0), (1200, 900, 2.0), (300, 200, 1.0)] {
            let l = hour_layout(R::new(0, 0, w, h), s);
            assert!(l.graphs.iter().all(|(a, b)| a.b <= b.t && b.r < l.side.l));
            assert!(l.graphs.windows(2).all(|p| p[0].1.b <= p[1].0.t));
        }
        let g = R::new(100, 0, 460, 10);
        assert_eq!((hour_time(g, 460, 7200.0), hour_time(g, 280, 7200.0), hour_time(g, -5, 7200.0)), (7200.0, 5400.0, 3600.0));
    }
}
