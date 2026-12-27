//! The words and numbers of the speed test window.
use super::engine::{Live, Stage};
use super::http::Fail;
use winrust_common::{t, tf};

pub fn title() -> &'static str {
    t!("Проверка скорости", "Speed test", ja: "速度テスト", pt: "Teste de velocidade", zh: "网速测试", es: "Prueba de velocidad", de: "Geschwindigkeitstest", fr: "Test de débit", tw: "網路速度測試", uk: "Перевірка швидкості")
}

pub fn notice() -> &'static str {
    t!("Пока вы не нажали «Начать», никуда ничего не отправляется. Проверка обращается к Cloudflare (speed.cloudflare.com), который видит ваш IP-адрес. Она идёт около 25 секунд и расходует трафик: примерно 250 МБ при 100 Мбит/с, не больше 2 ГБ. Результаты остаются на этом компьютере.",
        "Nothing is sent until you press Start. The test contacts Cloudflare (speed.cloudflare.com), which sees your IP address. It takes about 25 seconds and uses data: roughly 250 MB at 100 Mbit/s, never more than 2 GB. Results stay on this PC.",
        pt: "Nada é enviado até você pressionar Iniciar. O teste acessa a Cloudflare (speed.cloudflare.com), que vê o seu endereço IP. Leva cerca de 25 segundos e consome dados: cerca de 250 MB a 100 Mbit/s, nunca mais de 2 GB. Os resultados ficam neste PC.",
        es: "No se envía nada hasta que pulse Iniciar. La prueba contacta con Cloudflare (speed.cloudflare.com), que ve su dirección IP. Tarda unos 25 segundos y gasta datos: unos 250 MB a 100 Mbit/s, nunca más de 2 GB. Los resultados se quedan en este PC.",
        de: "Ohne „Start“ wird nichts gesendet. Der Test verbindet sich mit Cloudflare (speed.cloudflare.com); Cloudflare sieht dabei Ihre IP-Adresse. Er dauert etwa 25 Sekunden und verbraucht Datenvolumen: rund 250 MB bei 100 Mbit/s, nie mehr als 2 GB. Die Ergebnisse bleiben auf diesem PC.",
        fr: "Rien n’est envoyé tant que vous n’appuyez pas sur Démarrer. Le test contacte Cloudflare (speed.cloudflare.com), qui voit votre adresse IP. Il dure environ 25 secondes et consomme des données : environ 250 Mo à 100 Mbit/s, jamais plus de 2 Go. Les résultats restent sur ce PC.",
        tw: "按下「開始」之前不會傳送任何資料。測試會連線到 Cloudflare（speed.cloudflare.com），對方會看到您的 IP 位址。約需 25 秒並使用流量：100 Mbit/s 時約 250 MB，最多 2 GB。結果只保存在這台電腦上。",
        uk: "Поки ви не натиснули «Почати», нічого не надсилається. Перевірка звертається до Cloudflare (speed.cloudflare.com), який бачить вашу IP-адресу. Триває близько 25 секунд і витрачає трафік: приблизно 250 МБ на 100 Мбіт/с, не більше 2 ГБ. Результати лишаються на цьому комп’ютері.")
}

pub fn metered() -> &'static str {
    t!("⚠ Windows считает это подключение лимитным: проверка может стоить денег.", "⚠ Windows counts this connection as metered: the test can cost money.", pt: "⚠ O Windows considera esta conexão limitada: o teste pode custar dinheiro.", es: "⚠ Windows considera esta conexión de uso medido: la prueba puede costar dinero.", de: "⚠ Windows behandelt diese Verbindung als getaktet: Der Test kann Geld kosten.", fr: "⚠ Windows considère cette connexion comme limitée : le test peut coûter de l’argent.", tw: "⚠ Windows 將此連線視為計量付費：測試可能產生費用。", uk: "⚠ Windows вважає це підключення лімітним: перевірка може коштувати грошей.")
}

pub fn metered_ask() -> &'static str {
    t!("Подключение лимитное. Всё равно проверить? Уйдёт до 2 ГБ.", "This connection is metered. Test anyway? It can use up to 2 GB.", pt: "Esta conexão é limitada. Testar mesmo assim? Pode usar até 2 GB.", es: "La conexión es de uso medido. ¿Probar de todos modos? Puede gastar hasta 2 GB.", de: "Die Verbindung ist getaktet. Trotzdem testen? Es können bis zu 2 GB anfallen.", fr: "La connexion est limitée. Tester quand même ? Jusqu’à 2 Go peuvent être utilisés.", tw: "此連線為計量付費。仍要測試嗎？最多使用 2 GB。", uk: "Підключення лімітне. Усе одно перевірити? Піде до 2 ГБ.")
}

pub fn start() -> &'static str {
    t!("Начать", "Start", ja: "開始", pt: "Iniciar", zh: "开始", es: "Iniciar", de: "Start", fr: "Démarrer", tw: "開始", uk: "Почати")
}

pub fn cancel() -> &'static str {
    t!("Отменить", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tw: "取消", uk: "Скасувати")
}

pub fn close() -> &'static str {
    t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tw: "關閉", uk: "Закрити")
}

pub fn clear() -> &'static str {
    t!("Очистить…", "Clear…", ja: "消去…", pt: "Limpar…", zh: "清除…", es: "Borrar…", de: "Leeren…", fr: "Effacer…", tw: "清除…", uk: "Очистити…")
}

pub fn clear_ask() -> &'static str {
    t!("Удалить все прошлые результаты?", "Delete all past results?", pt: "Excluir todos os resultados anteriores?", es: "¿Borrar todos los resultados anteriores?", de: "Alle früheren Ergebnisse löschen?", fr: "Supprimer tous les anciens résultats ?", tw: "要刪除所有過去的結果嗎？", uk: "Видалити всі попередні результати?")
}

pub fn not_written() -> &'static str {
    t!("Не удалось изменить файл результатов.", "The results file could not be changed.", pt: "Não foi possível alterar o arquivo de resultados.", es: "No se pudo cambiar el archivo de resultados.", de: "Die Ergebnisdatei ließ sich nicht ändern.", fr: "Impossible de modifier le fichier des résultats.", tw: "無法變更結果檔案。", uk: "Не вдалося змінити файл результатів.")
}

/// (ping, jitter, download, upload)
pub fn names() -> [&'static str; 4] {
    [t!("Пинг", "Ping", pt: "Ping", es: "Ping", de: "Ping", fr: "Ping", tw: "延遲", uk: "Пінг"),
        t!("Джиттер", "Jitter", pt: "Jitter", es: "Fluctuación", de: "Jitter", fr: "Gigue", tw: "抖動", uk: "Джитер"),
        t!("Загрузка", "Download", pt: "Download", es: "Descarga", de: "Download", fr: "Réception", tw: "下載", uk: "Завантаження"),
        t!("Отдача", "Upload", pt: "Upload", es: "Subida", de: "Upload", fr: "Envoi", tw: "上傳", uk: "Віддавання")]
}

/// The date and network columns of the past results.
pub fn when_and_where() -> [&'static str; 2] {
    [t!("Когда", "When", pt: "Quando", es: "Cuándo", de: "Wann", fr: "Quand", tw: "時間", uk: "Коли"), t!("Сеть", "Network", pt: "Rede", es: "Red", de: "Netzwerk", fr: "Réseau", tw: "網路", uk: "Мережа")]
}

pub fn ms() -> &'static str {
    t!("мс", "ms", pt: "ms", es: "ms", de: "ms", fr: "ms", tw: "ms", uk: "мс")
}

pub fn mbit() -> &'static str {
    t!("Мбит/с", "Mbit/s", pt: "Mbit/s", es: "Mbit/s", de: "Mbit/s", fr: "Mbit/s", tw: "Mbit/s", uk: "Мбіт/с")
}

/// Three digits at most after rounding matter; the decimal sign is the language's.
pub fn number(v: f64) -> String {
    let s = if v < 100.0 { format!("{v:.1}") } else { format!("{v:.0}") };
    s.replace('.', t!(",", ".", pt: ",", es: ",", de: ",", fr: ",", tw: ".", uk: ","))
}

fn megabytes(used: u64) -> String {
    format!("{} {}", used / 1_000_000, t!("МБ", "MB", pt: "MB", es: "MB", de: "MB", fr: "Mo", tw: "MB", uk: "МБ"))
}

fn failure(f: Fail) -> String {
    match f {
        Fail::Http(429) => t!("Cloudflare отказал: слишком много проверок. Попробуйте позже.", "Cloudflare refused: too many tests. Try again later.", pt: "A Cloudflare recusou: testes demais. Tente mais tarde.", es: "Cloudflare lo rechazó: demasiadas pruebas. Inténtelo más tarde.", de: "Cloudflare hat abgelehnt: zu viele Tests. Später erneut versuchen.", fr: "Cloudflare a refusé : trop de tests. Réessayez plus tard.", tw: "Cloudflare 拒絕：測試次數過多，請稍後再試。", uk: "Cloudflare відмовив: забагато перевірок. Спробуйте пізніше.").into(),
        Fail::Http(code) => tf!("Сервер ответил ошибкой HTTP {code}.", "The server answered with HTTP {code}.", pt: "O servidor respondeu com HTTP {code}.", es: "El servidor respondió HTTP {code}.", de: "Der Server antwortete mit HTTP {code}.", fr: "Le serveur a répondu HTTP {code}.", tw: "伺服器回應 HTTP {code}。", uk: "Сервер відповів помилкою HTTP {code}."),
        Fail::Net(code) => tf!("Нет связи с speed.cloudflare.com (ошибка {code}). Проверьте подключение.", "speed.cloudflare.com cannot be reached (error {code}). Check the connection.", pt: "Não foi possível acessar speed.cloudflare.com (erro {code}). Verifique a conexão.", es: "No se puede acceder a speed.cloudflare.com (error {code}). Revise la conexión.", de: "speed.cloudflare.com ist nicht erreichbar (Fehler {code}). Verbindung prüfen.", fr: "speed.cloudflare.com est injoignable (erreur {code}). Vérifiez la connexion.", tw: "無法連線到 speed.cloudflare.com（錯誤 {code}）。請檢查連線。", uk: "Немає зв’язку з speed.cloudflare.com (помилка {code}). Перевірте підключення."),
    }
}

/// The line under the graph, also for who cannot see the graph.
pub fn status(live: &Live) -> String {
    let used = megabytes(live.used);
    match live.stage {
        Stage::Idle => String::new(),
        Stage::Ping => t!("Измеряю пинг…", "Measuring ping…", pt: "Medindo o ping…", es: "Midiendo el ping…", de: "Ping wird gemessen…", fr: "Mesure du ping…", tw: "正在測量延遲…", uk: "Вимірюю пінг…").into(),
        Stage::Down => tf!("Измеряю загрузку… израсходовано {used}", "Measuring download… {used} used", pt: "Medindo o download… {used} usados", es: "Midiendo la descarga… {used} gastados", de: "Download wird gemessen… {used} verbraucht", fr: "Mesure de la réception… {used} utilisés", tw: "正在測量下載… 已使用 {used}", uk: "Вимірюю завантаження… витрачено {used}"),
        Stage::Up => tf!("Измеряю отдачу… израсходовано {used}", "Measuring upload… {used} used", pt: "Medindo o upload… {used} usados", es: "Midiendo la subida… {used} gastados", de: "Upload wird gemessen… {used} verbraucht", fr: "Mesure de l’envoi… {used} utilisés", tw: "正在測量上傳… 已使用 {used}", uk: "Вимірюю віддавання… витрачено {used}"),
        Stage::Done => {
            let (down, up, ping) = (number(live.down_result.unwrap_or(0.0)), number(live.up_result.unwrap_or(0.0)), number(live.ping.unwrap_or(0.0)));
            tf!("Готово: загрузка {down} Мбит/с, отдача {up} Мбит/с, пинг {ping} мс. Израсходовано {used}.", "Done: download {down} Mbit/s, upload {up} Mbit/s, ping {ping} ms. {used} used.", pt: "Concluído: download {down} Mbit/s, upload {up} Mbit/s, ping {ping} ms. {used} usados.", es: "Listo: descarga {down} Mbit/s, subida {up} Mbit/s, ping {ping} ms. {used} gastados.", de: "Fertig: Download {down} Mbit/s, Upload {up} Mbit/s, Ping {ping} ms. {used} verbraucht.", fr: "Terminé : réception {down} Mbit/s, envoi {up} Mbit/s, ping {ping} ms. {used} utilisés.", tw: "完成：下載 {down} Mbit/s，上傳 {up} Mbit/s，延遲 {ping} ms。已使用 {used}。", uk: "Готово: завантаження {down} Мбіт/с, віддавання {up} Мбіт/с, пінг {ping} мс. Витрачено {used}.")
        }
        Stage::Cancelled => tf!("Отменено. Израсходовано {used}.", "Cancelled. {used} used.", pt: "Cancelado. {used} usados.", es: "Cancelado. {used} gastados.", de: "Abgebrochen. {used} verbraucht.", fr: "Annulé. {used} utilisés.", tw: "已取消。已使用 {used}。", uk: "Скасовано. Витрачено {used}."),
        Stage::Failed(f) => failure(f),
    }
}
