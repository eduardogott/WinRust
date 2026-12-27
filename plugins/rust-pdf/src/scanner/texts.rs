//! What the scanner window says.
use pdf_core::scan::Trouble;
use winrust_common::{t, tf};

pub fn title() -> &'static str {
    t!("Сканировать", "Scan", ja: "スキャン", pt: "Digitalizar", zh: "扫描", es: "Escanear", de: "Scannen", fr: "Numériser", tr: "Tara", tw: "掃描", uk: "Сканувати", ko: "스캔")
}

pub fn scan() -> &'static str {
    title()
}

pub fn close() -> &'static str {
    t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", uk: "Закрити", ko: "닫기")
}

pub fn scanners() -> &'static str {
    t!("Сканеры", "Scanners", ja: "スキャナー", pt: "Scanners", zh: "扫描仪", es: "Escáneres", de: "Scanner", fr: "Scanners", tr: "Tarayıcılar", tw: "掃描器", uk: "Сканери", ko: "스캐너")
}

pub fn address() -> &'static str {
    t!("Адрес сканера в сети", "Address of the scanner in the network", ja: "ネットワーク上のアドレス", pt: "Endereço do scanner na rede", zh: "扫描仪的网络地址", es: "Dirección del escáner en la red", de: "Adresse des Scanners im Netzwerk", fr: "Adresse du scanner sur le réseau", tr: "Tarayıcının ağdaki adresi", tw: "掃描器的網路位址", uk: "Адреса сканера в мережі", ko: "네트워크의 스캐너 주소")
}

pub fn look_hard() -> &'static str {
    t!("Искать во всей сети", "Search the whole network", ja: "ネットワーク全体を検索", pt: "Procurar em toda a rede", zh: "搜索整个网络", es: "Buscar en toda la red", de: "Ganzes Netzwerk absuchen", fr: "Chercher sur tout le réseau", tr: "Tüm ağda ara", tw: "搜尋整個網路", uk: "Шукати в усій мережі", ko: "전체 네트워크 검색")
}

pub fn looking() -> &'static str {
    t!("Поиск сканеров…", "Looking for scanners…", ja: "スキャナーを探しています…", pt: "Procurando scanners…", zh: "正在查找扫描仪…", es: "Buscando escáneres…", de: "Scanner werden gesucht…", fr: "Recherche de scanners…", tr: "Tarayıcılar aranıyor…", tw: "正在尋找掃描器…", uk: "Пошук сканерів…", ko: "스캐너를 찾는 중…")
}

pub fn sweeping() -> &'static str {
    t!("Опрашиваются все адреса сети…", "Asking every address of the network…", ja: "ネットワークの全アドレスを確認しています…", pt: "Consultando todos os endereços da rede…", zh: "正在查询网络中的每个地址…", es: "Consultando todas las direcciones de la red…", de: "Alle Adressen des Netzwerks werden gefragt…", fr: "Interrogation de toutes les adresses du réseau…", tr: "Ağdaki tüm adresler soruluyor…", tw: "正在查詢網路中的每個位址…", uk: "Опитуються всі адреси мережі…", ko: "네트워크의 모든 주소를 확인하는 중…")
}

pub fn none() -> &'static str {
    t!("Сканеры не найдены. Включён ли он и в той же ли сети?", "No scanner found. Is it on, and in the same network?", ja: "スキャナーが見つかりません。電源が入り、同じネットワークにありますか?", pt: "Nenhum scanner encontrado. Está ligado e na mesma rede?", zh: "未找到扫描仪。它是否已开机并在同一网络中？", es: "No se encontró ningún escáner. ¿Está encendido y en la misma red?", de: "Kein Scanner gefunden. Ist er an und im selben Netzwerk?", fr: "Aucun scanner trouvé. Est-il allumé et sur le même réseau ?", tr: "Tarayıcı bulunamadı. Açık ve aynı ağda mı?", tw: "找不到掃描器。是否已開機並在同一網路？", uk: "Сканерів не знайдено. Чи він увімкнений і в тій самій мережі?", ko: "스캐너를 찾지 못했습니다. 켜져 있고 같은 네트워크에 있나요?")
}

pub fn choose() -> &'static str {
    t!("Выберите сканер или введите адрес", "Choose a scanner or type its address", ja: "スキャナーを選ぶかアドレスを入力してください", pt: "Escolha um scanner ou digite o endereço", zh: "请选择扫描仪或输入地址", es: "Elija un escáner o escriba la dirección", de: "Wählen Sie einen Scanner oder geben Sie seine Adresse ein", fr: "Choisissez un scanner ou saisissez son adresse", tr: "Bir tarayıcı seçin veya adresini yazın", tw: "請選擇掃描器或輸入位址", uk: "Виберіть сканер або введіть адресу", ko: "스캐너를 선택하거나 주소를 입력하세요")
}

pub fn feed() -> &'static str {
    t!("Откуда", "Paper from", ja: "給紙元", pt: "Origem do papel", zh: "纸张来源", es: "Origen del papel", de: "Papierquelle", fr: "Source du papier", tr: "Kağıt kaynağı", tw: "紙張來源", uk: "Звідки", ko: "용지 위치")
}

pub fn feeds() -> [&'static str; 3] {
    [
        t!("Стекло", "Glass", ja: "ガラス面", pt: "Vidro", zh: "平板", es: "Cristal", de: "Vorlagenglas", fr: "Vitre", tr: "Cam", tw: "平台", uk: "Скло", ko: "유리판"),
        t!("Автоподатчик", "Feeder", ja: "自動給紙", pt: "Alimentador", zh: "进纸器", es: "Alimentador", de: "Einzug", fr: "Chargeur", tr: "Besleyici", tw: "送紙器", uk: "Автоподавач", ko: "급지대"),
        t!("Автоподатчик, обе стороны", "Feeder, both sides", ja: "自動給紙 (両面)", pt: "Alimentador, frente e verso", zh: "进纸器，双面", es: "Alimentador, ambas caras", de: "Einzug, beide Seiten", fr: "Chargeur, recto verso", tr: "Besleyici, iki yüz", tw: "送紙器，雙面", uk: "Автоподавач, обидва боки", ko: "급지대, 양면"),
    ]
}

pub fn colour() -> &'static str {
    t!("Цвет", "Colour", ja: "カラー", pt: "Cor", zh: "颜色", es: "Color", de: "Farbe", fr: "Couleur", tr: "Renk", tw: "色彩", uk: "Колір", ko: "색")
}

pub fn colours() -> [&'static str; 2] {
    [
        t!("Цветное", "In colour", ja: "カラー", pt: "Colorido", zh: "彩色", es: "En color", de: "Farbig", fr: "En couleur", tr: "Renkli", tw: "彩色", uk: "Кольорове", ko: "컬러"),
        t!("Оттенки серого", "Greyscale", ja: "グレースケール", pt: "Tons de cinza", zh: "灰度", es: "Escala de grises", de: "Graustufen", fr: "Niveaux de gris", tr: "Gri tonlama", tw: "灰階", uk: "Відтінки сірого", ko: "회색조"),
    ]
}

pub fn resolution() -> &'static str {
    t!("Разрешение", "Resolution", ja: "解像度", pt: "Resolução", zh: "分辨率", es: "Resolución", de: "Auflösung", fr: "Résolution", tr: "Çözünürlük", tw: "解析度", uk: "Роздільність", ko: "해상도")
}

pub fn paper() -> &'static str {
    t!("Бумага", "Paper", ja: "用紙", pt: "Papel", zh: "纸张", es: "Papel", de: "Papier", fr: "Papier", tr: "Kağıt", tw: "紙張", uk: "Папір", ko: "용지")
}

pub fn whole() -> &'static str {
    t!("Вся область", "The whole area", ja: "全体", pt: "Área inteira", zh: "整个区域", es: "Toda el área", de: "Ganze Fläche", fr: "Toute la surface", tr: "Tüm alan", tw: "整個區域", uk: "Уся область", ko: "전체 영역")
}

pub fn straight() -> &'static str {
    t!("Выравнивать и поворачивать страницы", "Straighten pages and turn them the right way up", ja: "傾きと向きを自動で直す", pt: "Endireitar as páginas e girá-las para a posição certa", zh: "自动校正倾斜和方向", es: "Enderezar las páginas y girarlas al derecho", de: "Seiten gerade richten und richtig herum drehen", fr: "Redresser les pages et les mettre à l’endroit", tr: "Sayfaları düzelt ve doğru yöne çevir", tw: "自動校正傾斜和方向", uk: "Вирівнювати й повертати сторінки", ko: "페이지를 똑바로 펴고 바른 방향으로 돌리기")
}

pub fn skip_empty() -> &'static str {
    t!("Пропускать пустые страницы", "Leave out empty pages", ja: "白紙ページを除く", pt: "Ignorar páginas em branco", zh: "跳过空白页", es: "Omitir páginas en blanco", de: "Leere Seiten weglassen", fr: "Ignorer les pages vides", tr: "Boş sayfaları atla", tw: "略過空白頁", uk: "Пропускати порожні сторінки", ko: "빈 페이지 제외")
}

pub fn scanning() -> &'static str {
    t!("Сканируется… (Esc — прервать)", "Scanning… (Esc stops it)", ja: "スキャンしています… (Esc で中止)", pt: "Digitalizando… (Esc interrompe)", zh: "正在扫描…（按 Esc 停止）", es: "Escaneando… (Esc lo detiene)", de: "Wird gescannt… (Esc bricht ab)", fr: "Numérisation… (Échap l’interrompt)", tr: "Taranıyor… (Esc durdurur)", tw: "正在掃描…（按 Esc 停止）", uk: "Сканується… (Esc — перервати)", ko: "스캔 중…(Esc로 중지)")
}

pub fn waking() -> &'static str {
    t!("Сканер просыпается…", "The scanner is waking up…", ja: "スキャナーが起動しています…", pt: "O scanner está acordando…", zh: "扫描仪正在唤醒…", es: "El escáner se está activando…", de: "Der Scanner wacht auf…", fr: "Le scanner sort de veille…", tr: "Tarayıcı uyanıyor…", tw: "掃描器正在喚醒…", uk: "Сканер прокидається…", ko: "스캐너가 깨어나는 중…")
}

pub fn pages(n: usize) -> String {
    tf!("Страниц в документе: {n}. Сканирование продолжается…", "Pages in the document: {n}. Still scanning…", ja: "文書のページ数: {n}。スキャンを続けています…", pt: "Páginas no documento: {n}. Ainda digitalizando…", zh: "文档页数：{n}。仍在扫描…", es: "Páginas en el documento: {n}. Aún se escanea…", de: "Seiten im Dokument: {n}. Es wird weiter gescannt…", fr: "Pages dans le document : {n}. Numérisation en cours…", tr: "Belgedeki sayfa: {n}. Tarama sürüyor…", tw: "文件頁數：{n}。仍在掃描…", uk: "Сторінок у документі: {n}. Сканування триває…", ko: "문서의 페이지: {n}. 계속 스캔하는 중…")
}

pub fn skipped(n: usize) -> String {
    tf!("Пропущено пустых страниц: {n}", "Empty pages left out: {n}", ja: "除いた白紙ページ: {n}", pt: "Páginas em branco ignoradas: {n}", zh: "已跳过空白页：{n}", es: "Páginas en blanco omitidas: {n}", de: "Weggelassene leere Seiten: {n}", fr: "Pages vides ignorées : {n}", tr: "Atlanan boş sayfa: {n}", tw: "已略過空白頁：{n}", uk: "Пропущено порожніх сторінок: {n}", ko: "제외한 빈 페이지: {n}")
}

/// Empty: nothing to say.
pub fn trouble(t: &Trouble) -> String {
    match t {
        Trouble::Stopped => "",
        Trouble::Silent(why) => return tf!("Сканер не отвечает: {why}", "The scanner does not answer: {why}", ja: "スキャナーが応答しません: {why}", pt: "O scanner não responde: {why}", zh: "扫描仪没有响应：{why}", es: "El escáner no responde: {why}", de: "Der Scanner antwortet nicht: {why}", fr: "Le scanner ne répond pas : {why}", tr: "Tarayıcı yanıt vermiyor: {why}", tw: "掃描器沒有回應：{why}", uk: "Сканер не відповідає: {why}", ko: "스캐너가 응답하지 않습니다: {why}"),
        Trouble::NoScanner => t!("По этому адресу нет сканера, который понимает eSCL (AirScan)", "There is no scanner at this address that speaks eSCL (AirScan)", ja: "このアドレスに eSCL (AirScan) 対応のスキャナーはありません", pt: "Não há neste endereço um scanner que fale eSCL (AirScan)", zh: "此地址没有支持 eSCL (AirScan) 的扫描仪", es: "En esta dirección no hay ningún escáner que hable eSCL (AirScan)", de: "Unter dieser Adresse ist kein Scanner, der eSCL (AirScan) spricht", fr: "Aucun scanner parlant eSCL (AirScan) à cette adresse", tr: "Bu adreste eSCL (AirScan) konuşan bir tarayıcı yok", tw: "此位址沒有支援 eSCL (AirScan) 的掃描器", uk: "За цією адресою немає сканера, що розуміє eSCL (AirScan)", ko: "이 주소에는 eSCL(AirScan)을 지원하는 스캐너가 없습니다"),
        Trouble::Off => t!("Сканирование по сети у этого устройства выключено или занято", "Scanning over the network is switched off on this device, or in use", ja: "この機器のネットワークスキャンは無効か使用中です", pt: "A digitalização pela rede está desativada neste aparelho ou em uso", zh: "此设备的网络扫描已关闭或正在使用", es: "El escaneo por red está desactivado en este equipo o en uso", de: "Das Scannen über das Netzwerk ist an diesem Gerät ausgeschaltet oder belegt", fr: "La numérisation par le réseau est désactivée sur cet appareil, ou occupée", tr: "Bu aygıtta ağ üzerinden tarama kapalı ya da kullanımda", tw: "此裝置的網路掃描已關閉或正在使用", uk: "Сканування мережею на цьому пристрої вимкнено або зайнято", ko: "이 장치의 네트워크 스캔이 꺼져 있거나 사용 중입니다"),
        Trouble::Login => t!("Сканер требует входа, а эта программа его не поддерживает", "The scanner asks for a login, which this program does not support", ja: "スキャナーがログインを要求していますが、このプログラムは対応していません", pt: "O scanner pede login, o que este programa não oferece", zh: "扫描仪要求登录，本程序不支持", es: "El escáner pide iniciar sesión, y este programa no lo admite", de: "Der Scanner verlangt eine Anmeldung, die dieses Programm nicht kennt", fr: "Le scanner demande une connexion, que ce programme ne gère pas", tr: "Tarayıcı oturum açma istiyor; bu program desteklemiyor", tw: "掃描器要求登入，本程式不支援", uk: "Сканер вимагає входу, а ця програма його не підтримує", ko: "스캐너가 로그인을 요구하지만 이 프로그램은 지원하지 않습니다"),
        Trouble::EmptyFeeder => t!("В автоподатчике нет бумаги", "There is no paper in the feeder", ja: "自動給紙に用紙がありません", pt: "Não há papel no alimentador", zh: "进纸器中没有纸", es: "No hay papel en el alimentador", de: "Im Einzug liegt kein Papier", fr: "Il n’y a pas de papier dans le chargeur", tr: "Besleyicide kağıt yok", tw: "送紙器中沒有紙", uk: "В автоподавачі немає паперу", ko: "급지대에 용지가 없습니다"),
        Trouble::Busy => t!("Сканер занят", "The scanner is busy", ja: "スキャナーは使用中です", pt: "O scanner está ocupado", zh: "扫描仪正忙", es: "El escáner está ocupado", de: "Der Scanner ist beschäftigt", fr: "Le scanner est occupé", tr: "Tarayıcı meşgul", tw: "掃描器忙碌中", uk: "Сканер зайнятий", ko: "스캐너가 사용 중입니다"),
        Trouble::Asleep => t!("Сканер спит и не проснулся: нажмите на нём любую кнопку", "The scanner is asleep and did not wake up: press any button on it", ja: "スキャナーがスリープから復帰しません。本体のボタンを押してください", pt: "O scanner está em repouso e não acordou: aperte qualquer botão nele", zh: "扫描仪处于睡眠状态且未唤醒：请按其上任意按钮", es: "El escáner está en reposo y no despertó: pulse cualquier botón en él", de: "Der Scanner schläft und ist nicht aufgewacht: Drücken Sie eine Taste an ihm", fr: "Le scanner est en veille et ne s’est pas réveillé : appuyez sur un de ses boutons", tr: "Tarayıcı uykuda ve uyanmadı: üzerindeki bir düğmeye basın", tw: "掃描器處於睡眠且未喚醒：請按其上任一按鈕", uk: "Сканер спить і не прокинувся: натисніть на ньому будь-яку кнопку", ko: "스캐너가 절전 상태에서 깨어나지 않습니다. 스캐너의 아무 버튼이나 누르세요"),
        Trouble::Refused(n) => return tf!("Сканер не принял задание (код {n}). Попробуйте другое разрешение или бумагу", "The scanner did not take the job (code {n}). Try another resolution or paper", ja: "スキャナーが要求を受け付けませんでした (コード {n})。別の解像度か用紙を試してください", pt: "O scanner não aceitou o pedido (código {n}). Tente outra resolução ou papel", zh: "扫描仪未接受任务（代码 {n}）。请尝试其他分辨率或纸张", es: "El escáner no aceptó el trabajo (código {n}). Pruebe otra resolución o papel", de: "Der Scanner hat den Auftrag nicht angenommen (Code {n}). Versuchen Sie eine andere Auflösung oder ein anderes Papier", fr: "Le scanner a refusé la tâche (code {n}). Essayez une autre résolution ou un autre papier", tr: "Tarayıcı işi kabul etmedi (kod {n}). Başka bir çözünürlük veya kağıt deneyin", tw: "掃描器未接受工作（代碼 {n}）。請嘗試其他解析度或紙張", uk: "Сканер не прийняв завдання (код {n}). Спробуйте іншу роздільність або папір", ko: "스캐너가 작업을 받아들이지 않았습니다(코드 {n}). 다른 해상도나 용지를 시도하세요"),
    }.into()
}
