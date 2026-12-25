//! The columns of the three lists and the text of every cell.
use super::state::State;
use crate::{
    data::{addr, model::{self, ConnCol, ProgCol}, table::Conn},
    firewall::rules::{self, Block},
};
use winrust_common::t;

/// (column, title, width in logical pixels; 0 = the rest of the list).
pub type Column<T> = (T, &'static str, i32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BlockCol {
    Name,
    State,
    Path,
}

fn file() -> &'static str {
    t!("Файл", "File", pt: "Arquivo", es: "Archivo", de: "Datei", fr: "Fichier", tw: "檔案", uk: "Файл")
}

fn program() -> &'static str {
    t!("Программа", "Program", pt: "Programa", es: "Programa", de: "Programm", fr: "Programme", tw: "程式", uk: "Програма")
}

/// The speed columns are there only when Windows lets us count.
pub fn programs(speed: bool) -> Vec<Column<ProgCol>> {
    let mut v = vec![(ProgCol::Name, program(), 260), (ProgCol::Count, t!("Соединения", "Connections", pt: "Conexões", es: "Conexiones", de: "Verbindungen", fr: "Connexions", tw: "連線", uk: "З’єднання"), 110)];
    if speed {
        v.push((ProgCol::Down, t!("Приём", "Receiving", pt: "Recebendo", es: "Recibe", de: "Empfängt", fr: "Réception", tw: "接收", uk: "Приймання"), 100));
        v.push((ProgCol::Up, t!("Отправка", "Sending", pt: "Enviando", es: "Envía", de: "Sendet", fr: "Envoi", tw: "傳送", uk: "Надсилання"), 100));
    }
    v.push((ProgCol::Firewall, t!("Брандмауэр", "Firewall", pt: "Firewall", es: "Firewall", de: "Firewall", fr: "Pare-feu", tw: "防火牆", uk: "Брандмауер"), 120));
    v.push((ProgCol::Path, file(), 0));
    v
}

pub fn conns() -> Vec<Column<ConnCol>> {
    vec![
        (ConnCol::Proto, t!("Протокол", "Protocol", pt: "Protocolo", es: "Protocolo", de: "Protokoll", fr: "Protocole", tw: "通訊協定", uk: "Протокол"), 84),
        (ConnCol::Remote, t!("Удалённый адрес", "Remote address", pt: "Endereço remoto", es: "Dirección remota", de: "Remoteadresse", fr: "Adresse distante", tw: "遠端位址", uk: "Віддалена адреса"), 190),
        (ConnCol::Port, t!("Порт", "Port", pt: "Porta", es: "Puerto", de: "Port", fr: "Port", tw: "連接埠", uk: "Порт"), 120),
        (ConnCol::Host, t!("Имя", "Name", pt: "Nome", es: "Nombre", de: "Name", fr: "Nom", tw: "名稱", uk: "Ім’я"), 0),
        (ConnCol::State, t!("Состояние", "State", pt: "Estado", es: "Estado", de: "Status", fr: "État", tw: "狀態", uk: "Стан"), 140),
        (ConnCol::Local, t!("Локальный адрес", "Local address", pt: "Endereço local", es: "Dirección local", de: "Lokale Adresse", fr: "Adresse locale", tw: "本機位址", uk: "Локальна адреса"), 220),
    ]
}

pub fn blocks() -> Vec<Column<BlockCol>> {
    vec![(BlockCol::Name, program(), 240), (BlockCol::State, t!("Состояние", "State", pt: "Estado", es: "Estado", de: "Status", fr: "État", tw: "狀態", uk: "Стан"), 330), (BlockCol::Path, file(), 0)]
}

pub fn blocked() -> &'static str {
    t!("Заблокирована", "Blocked", pt: "Bloqueado", es: "Bloqueado", de: "Blockiert", fr: "Bloqué", tw: "已封鎖", uk: "Заблоковано")
}

fn block_state(b: &Block) -> &'static str {
    match (b.gone, b.out, b.inbound) {
        (true, ..) => t!("Файла больше нет", "The file is gone", pt: "O arquivo não existe mais", es: "El archivo ya no existe", de: "Datei nicht mehr vorhanden", fr: "Le fichier n’existe plus", tw: "檔案已不存在", uk: "Файлу більше немає"),
        (_, true, true) => blocked(),
        (_, true, false) => t!("Только исходящие", "Only outgoing", pt: "Só a saída", es: "Solo las salientes", de: "Nur ausgehend", fr: "Sortant seulement", tw: "僅限連出", uk: "Лише вихідні"),
        (_, false, true) => t!("Только входящие", "Only incoming", pt: "Só a entrada", es: "Solo las entrantes", de: "Nur eingehend", fr: "Entrant seulement", tw: "僅限連入", uk: "Лише вхідні"),
        _ => t!("Правило выключено в Windows", "The rule is switched off in Windows", pt: "Regra desativada no Windows", es: "Regla desactivada en Windows", de: "Regel in Windows ausgeschaltet", fr: "Règle désactivée dans Windows", tw: "規則已在 Windows 中關閉", uk: "Правило вимкнено у Windows"),
    }
}

/// MIB_TCP_STATE in words for people.
fn state(c: &Conn) -> &'static str {
    match c.state {
        0 => "",
        2 => t!("Ожидает", "Listening", pt: "Escutando", es: "A la escucha", de: "Wartet", fr: "À l’écoute", tw: "接聽中", uk: "Очікує"),
        3 | 4 => t!("Подключается", "Connecting", pt: "Conectando", es: "Conectando", de: "Verbindet", fr: "Connexion…", tw: "連線中", uk: "Підключається"),
        5 => t!("Подключено", "Connected", pt: "Conectado", es: "Conectado", de: "Verbunden", fr: "Connecté", tw: "已連線", uk: "Підключено"),
        1 | 11 => t!("Закрыто", "Closed", pt: "Fechado", es: "Cerrado", de: "Geschlossen", fr: "Fermé", tw: "已關閉", uk: "Закрито"),
        _ => t!("Закрывается", "Closing", pt: "Fechando", es: "Cerrando", de: "Wird geschlossen", fr: "Fermeture", tw: "關閉中", uk: "Закривається"),
    }
}

/// "840 KB/s", "2.4 MB/s"; nothing for no traffic.
pub fn speed(bytes: u64) -> String {
    let kb = bytes.div_ceil(1024);
    match kb {
        0 => String::new(),
        1..1000 => format!("{kb} {}", t!("КБ/с", "KB/s", pt: "KB/s", es: "KB/s", de: "KB/s", fr: "Ko/s", tw: "KB/s", uk: "КБ/с")),
        _ => {
            let tenths = kb as u128 * 10 / 1024;
            let dot = t!(",", ".", pt: ",", es: ",", de: ",", fr: ",", tw: ".", uk: ",");
            format!("{}{dot}{} {}", tenths / 10, tenths % 10, t!("МБ/с", "MB/s", pt: "MB/s", es: "MB/s", de: "MB/s", fr: "Mo/s", tw: "MB/s", uk: "МБ/с"))
        }
    }
}

pub fn program_cell(s: &State, row: usize, col: ProgCol) -> String {
    let Some((shown, p)) = s.row(row) else { return String::new() };
    let rate = p.rate.unwrap_or_default();
    match col {
        ProgCol::Name => p.name.clone(),
        ProgCol::Count => shown.conns.len().to_string(),
        ProgCol::Down => speed(rate.0),
        ProgCol::Up => speed(rate.1),
        ProgCol::Firewall => if s.blocked(p) { blocked().into() } else { String::new() },
        ProgCol::Path => p.path.clone().unwrap_or_default(),
    }
}

pub fn conn_cell(s: &State, row: usize, col: ConnCol) -> String {
    let Some(c) = s.conn_at(row) else { return String::new() };
    match (col, c.remote) {
        (ConnCol::Proto, _) => model::proto(c).into(),
        (ConnCol::Remote, Some(r)) => r.ip().to_string(),
        (ConnCol::Port, Some(r)) => addr::port_text(r.port()),
        (ConnCol::Host, Some(r)) => s.hosts.get(&r.ip()).cloned().unwrap_or_default(),
        (ConnCol::State, _) => state(c).into(),
        // without another end the own port says what the socket is for
        (ConnCol::Local, None) => match addr::service(c.local.port()) {
            Some(name) => format!("{} ({name})", c.local),
            None => c.local.to_string(),
        },
        (ConnCol::Local, _) => c.local.to_string(),
        _ => String::new(),
    }
}

pub fn block_cell(s: &State, row: usize, col: BlockCol) -> String {
    let Some(b) = s.block_at(row) else { return String::new() };
    match col {
        BlockCol::Name => rules::file_name(&b.path).into(),
        BlockCol::State => block_state(b).into(),
        BlockCol::Path => b.path.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::speed;

    #[test]
    fn a_speed_is_short() {
        for (bytes, text) in [(0, ""), (1, "1 КБ/с"), (10 * 1024, "10 КБ/с"), (1000 * 1024, "0,9 МБ/с"), (5 * 1024 * 1024 / 2, "2,5 МБ/с")] {
            assert_eq!(speed(bytes), text);
        }
        assert!(speed(u64::MAX).ends_with(" МБ/с"));
    }
}
