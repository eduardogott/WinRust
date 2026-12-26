//! The words of the comparison window.

use super::{plan::{Act, State, Summary, Why}, scan::Stop};
use crate::*;

pub(crate) fn label() -> &'static str { t!("Сравнить и синхронизировать папки…", "Compare and sync folders…", ja: "フォルダーの比較と同期…", pt: "Comparar e sincronizar pastas…", zh: "比较并同步文件夹…", es: "Comparar y sincronizar carpetas…", de: "Ordner vergleichen und synchronisieren…", fr: "Comparer et synchroniser les dossiers…", tr: "Klasörleri karşılaştır ve eşitle…", tw: "比較並同步資料夾…", uk: "Порівняти та синхронізувати теки…") }
pub(super) fn pick() -> &'static str { t!("Вторая папка для сравнения", "Folder to compare with", ja: "比較するフォルダー", pt: "Pasta para comparar", zh: "要比较的文件夹", es: "Carpeta con la que comparar", de: "Ordner zum Vergleichen", fr: "Dossier à comparer", tr: "Karşılaştırılacak klasör", tw: "要比較的資料夾", uk: "Тека для порівняння") }
pub(super) fn not_folders() -> &'static str { t!("Сравнивать можно только обычные папки (не архивы и не телефоны).", "Only ordinary folders can be compared (not archives or phones).", ja: "比較できるのは通常のフォルダーだけです (アーカイブや携帯電話は不可)。", pt: "Só pastas comuns podem ser comparadas (não arquivos compactados nem celulares).", zh: "只能比较普通文件夹（不支持压缩文件和手机）。", es: "Solo se pueden comparar carpetas normales (ni archivos comprimidos ni teléfonos).", de: "Nur gewöhnliche Ordner lassen sich vergleichen (keine Archive oder Telefone).", fr: "Seuls les dossiers ordinaires se comparent (ni archives ni téléphones).", tw: "只能比較一般資料夾（不支援壓縮檔和手機）。", uk: "Порівнювати можна лише звичайні теки (не архіви й не телефони).") }
pub(super) fn overlapping() -> &'static str { t!("Это одна и та же папка, или одна лежит внутри другой.", "These are the same folder, or one is inside the other.", ja: "同じフォルダーか、一方が他方の中にあります。", pt: "É a mesma pasta, ou uma está dentro da outra.", zh: "这是同一个文件夹，或一个位于另一个之内。", es: "Es la misma carpeta, o una está dentro de la otra.", de: "Es ist derselbe Ordner, oder einer liegt im anderen.", fr: "C'est le même dossier, ou l'un est dans l'autre.", tr: "Bunlar aynı klasör ya da biri diğerinin içinde.", tw: "這是同一個資料夾，或其中一個位於另一個之內。", uk: "Це одна й та сама тека, або одна лежить усередині іншої.") }

pub(super) fn state(s: State) -> &'static str {
    match s {
        State::OnlyLeft => t!("только слева", "only left", ja: "左のみ", pt: "só à esquerda", zh: "仅左侧", es: "solo izquierda", de: "nur links", fr: "à gauche seul", tw: "僅左側", uk: "лише ліворуч"),
        State::OnlyRight => t!("только справа", "only right", ja: "右のみ", pt: "só à direita", zh: "仅右侧", es: "solo derecha", de: "nur rechts", fr: "à droite seul", tw: "僅右側", uk: "лише праворуч"),
        State::NewerLeft => t!("слева новее", "newer left", ja: "左が新しい", pt: "esquerda mais nova", zh: "左侧较新", es: "más nuevo izq.", de: "links neuer", fr: "plus récent à g.", tw: "左側較新", uk: "ліворуч новіший"),
        State::NewerRight => t!("справа новее", "newer right", ja: "右が新しい", pt: "direita mais nova", zh: "右侧较新", es: "más nuevo der.", de: "rechts neuer", fr: "plus récent à d.", tw: "右側較新", uk: "праворуч новіший"),
        State::Differs => t!("различаются", "differs", ja: "異なる", pt: "diferente", zh: "不同", es: "distinto", de: "verschieden", fr: "différent", tw: "不同", uk: "відрізняються"),
        State::Same => t!("одинаковые", "same", ja: "同じ", pt: "igual", zh: "相同", es: "igual", de: "gleich", fr: "identique", tw: "相同", uk: "однакові"),
        State::Kind => t!("файл и папка", "file vs folder", ja: "ファイルとフォルダー", pt: "arquivo e pasta", zh: "文件与文件夹", es: "archivo y carpeta", de: "Datei/Ordner", fr: "fichier/dossier", tw: "檔案與資料夾", uk: "файл і тека"),
        State::Unknown(Why::NoAccess) => t!("нет доступа", "no access", ja: "アクセス不可", pt: "sem acesso", zh: "无法访问", es: "sin acceso", de: "kein Zugriff", fr: "accès refusé", tw: "無法存取", uk: "немає доступу"),
        State::Unknown(Why::Link) => t!("ссылка", "link", ja: "リンク", pt: "link", zh: "链接", es: "vínculo", de: "Verknüpfung", fr: "lien", tw: "連結", uk: "посилання"),
        State::Unknown(Why::SameName) => t!("имена различаются лишь регистром", "names differ in case only", ja: "大文字と小文字だけが違う名前", pt: "nomes só diferem em maiúsculas", zh: "名称仅大小写不同", es: "nombres que solo difieren en mayúsculas", de: "Namen nur in Groß/klein verschieden", fr: "noms différant par la casse", tw: "名稱僅大小寫不同", uk: "назви різняться лише регістром"),
        State::Unknown(Why::BadName) => t!("непонятное имя внутри", "unreadable name inside", ja: "読めない名前を含む", pt: "nome ilegível dentro", zh: "内含无法识别的名称", es: "nombre ilegible dentro", de: "unlesbarer Name darin", fr: "nom illisible à l'intérieur", tw: "內含無法識別的名稱", uk: "нечитабельна назва всередині"),
        State::Unknown(Why::Unread) => t!("не прочитан", "couldn't read", ja: "読み取れません", pt: "não foi possível ler", zh: "无法读取", es: "no se pudo leer", de: "nicht lesbar", fr: "illisible", tw: "無法讀取", uk: "не прочитано"),
    }
}

pub(super) fn act(a: Act) -> &'static str {
    match a {
        Act::Nothing => "·",
        Act::CopyRight => "→",
        Act::CopyLeft => "←",
        Act::DeleteLeft => t!("✕ слева", "✕ left", ja: "✕ 左", pt: "✕ esq.", zh: "✕ 左", es: "✕ izq.", de: "✕ links", fr: "✕ gauche", tw: "✕ 左", uk: "✕ ліворуч"),
        Act::DeleteRight => t!("✕ справа", "✕ right", ja: "✕ 右", pt: "✕ dir.", zh: "✕ 右", es: "✕ der.", de: "✕ rechts", fr: "✕ droite", tw: "✕ 右", uk: "✕ праворуч"),
    }
}

/// The question before anything changes. `gone`: sides without a Recycle Bin that lose files.
pub(super) fn question(s: &Summary, size: &str, gone: &[&Path]) -> String {
    let mut text = tf!("Новых копий: {}\nЗамен: {}\nУдалений: {}\nОбъём копирования: {}", "New copies: {}\nReplaced: {}\nDeleted: {}\nData to copy: {}", ja: "新規コピー: {}\n置き換え: {}\n削除: {}\nコピー量: {}", pt: "Cópias novas: {}\nSubstituídos: {}\nExcluídos: {}\nDados a copiar: {}", zh: "新复制：{}\n替换：{}\n删除：{}\n复制数据量：{}", es: "Copias nuevas: {}\nReemplazados: {}\nEliminados: {}\nDatos a copiar: {}", de: "Neue Kopien: {}\nErsetzt: {}\nGelöscht: {}\nZu kopieren: {}", fr: "Nouvelles copies : {}\nRemplacés : {}\nSupprimés : {}\nDonnées à copier : {}", tw: "新複製：{}\n取代：{}\n刪除：{}\n複製資料量：{}", uk: "Нових копій: {}\nЗамін: {}\nВидалень: {}\nОбсяг копіювання: {}", s.new, s.over, s.delete, size);
    text += "\n\n";
    if gone.is_empty() {
        text += t!("Заменённые и удалённые файлы попадут в Корзину.", "Replaced and deleted files go to the Recycle Bin.", ja: "置き換え・削除されるファイルはごみ箱に移動します。", pt: "Os arquivos substituídos e excluídos vão para a Lixeira.", zh: "被替换和删除的文件将移至回收站。", es: "Los archivos reemplazados y eliminados van a la Papelera.", de: "Ersetzte und gelöschte Dateien kommen in den Papierkorb.", fr: "Les fichiers remplacés et supprimés vont à la Corbeille.", tw: "被取代和刪除的檔案會移至資源回收筒。", uk: "Замінені та видалені файли потраплять до Кошика.");
    } else {
        for p in gone {
            text += &tf!("ВНИМАНИЕ: у «{}» нет Корзины. Заменённые и удалённые там файлы пропадут НАВСЕГДА.\n", "WARNING: there is no Recycle Bin for \"{}\". Files replaced or deleted there are gone for good.\n", ja: "警告: 「{}」にはごみ箱がありません。置き換え・削除されたファイルは完全に失われます。\n", pt: "ATENÇÃO: não há Lixeira para \"{}\". Arquivos substituídos ou excluídos ali são perdidos definitivamente.\n", zh: "警告：“{}”没有回收站。在此替换或删除的文件将永久丢失。\n", es: "ATENCIÓN: no hay Papelera para \"{}\". Los archivos reemplazados o eliminados allí se pierden definitivamente.\n", de: "ACHTUNG: Für „{}“ gibt es keinen Papierkorb. Dort ersetzte oder gelöschte Dateien sind endgültig weg.\n", fr: "ATTENTION : pas de Corbeille pour « {} ». Les fichiers remplacés ou supprimés y sont perdus définitivement.\n", tw: "警告：「{}」沒有資源回收筒。在此取代或刪除的檔案將永久遺失。\n", uk: "УВАГА: для «{}» немає Кошика. Замінені та видалені там файли зникнуть НАЗАВЖДИ.\n", p.display());
        }
    }
    text + "\n" + t!("Продолжить?", "Go ahead?", ja: "実行しますか?", pt: "Continuar?", zh: "是否继续？", es: "¿Continuar?", de: "Fortfahren?", fr: "Continuer ?", tr: "Devam edilsin mi?", tw: "是否繼續？", uk: "Продовжити?")
}

pub(super) fn why(stop: Stop) -> Option<String> {
    match stop {
        Stop::Cancelled => None,
        Stop::Unreadable(p) => Some(tf!("Не удалось прочитать папку: {}", "Couldn't read the folder: {}", ja: "フォルダーを読み取れません: {}", pt: "Não foi possível ler a pasta: {}", zh: "无法读取文件夹：{}", es: "No se pudo leer la carpeta: {}", de: "Ordner nicht lesbar: {}", fr: "Impossible de lire le dossier : {}", tw: "無法讀取資料夾：{}", uk: "Не вдалося прочитати теку: {}", p.display())),
        Stop::TooMany => Some(t!("Слишком много файлов: сравните папки меньше.", "Too many files: compare smaller folders.", ja: "ファイルが多すぎます。より小さいフォルダーを比較してください。", pt: "Arquivos demais: compare pastas menores.", zh: "文件过多：请比较较小的文件夹。", es: "Demasiados archivos: compare carpetas más pequeñas.", de: "Zu viele Dateien: Vergleichen Sie kleinere Ordner.", fr: "Trop de fichiers : comparez des dossiers plus petits.", tw: "檔案過多：請比較較小的資料夾。", uk: "Забагато файлів: порівняйте менші теки.").into()),
    }
}

pub(super) fn busy() -> &'static str { t!("Дождитесь окончания текущей операции и повторите.", "Wait for the running operation to finish, then try again.", ja: "実行中の操作が終わってから、もう一度お試しください。", pt: "Aguarde o término da operação atual e tente novamente.", zh: "请等待当前操作完成后重试。", es: "Espera a que termine la operación en curso y vuelve a intentarlo.", de: "Warten Sie, bis der laufende Vorgang beendet ist, und versuchen Sie es erneut.", fr: "Attendez la fin de l’opération en cours, puis réessayez.", tw: "請等目前的作業完成後再試一次。", uk: "Дочекайтеся завершення поточної операції та повторіть спробу.") }

/// The headers of the list, in the order of its columns.
pub(super) fn columns() -> [&'static str; 5] {
    [
        t!("Имя", "Name", ja: "名前", pt: "Nome", zh: "名称", cs: "Název", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім'я"),
        t!("Слева", "Left", ja: "左", pt: "Esquerda", zh: "左侧", cs: "Vlevo", es: "Izquierda", de: "Links", fr: "Gauche", tr: "Sol", tw: "左側", ko: "왼쪽", uk: "Ліворуч"),
        t!("Действие", "Action", ja: "操作", pt: "Ação", zh: "操作", cs: "Akce", es: "Acción", de: "Aktion", fr: "Action", tr: "Eylem", tw: "動作", ko: "작업", uk: "Дія"),
        t!("Справа", "Right", ja: "右", pt: "Direita", zh: "右侧", cs: "Vpravo", es: "Derecha", de: "Rechts", fr: "Droite", tr: "Sağ", tw: "右側", ko: "오른쪽", uk: "Праворуч"),
        t!("Различие", "Difference", ja: "相違", pt: "Diferença", zh: "差异", cs: "Rozdíl", es: "Diferencia", de: "Unterschied", fr: "Différence", tr: "Fark", tw: "差異", ko: "차이", uk: "Відмінність"),
    ]
}

/// The rows of buttons; the number says which button of its row.
pub(super) fn presets() -> [(usize, &'static str); 4] {
    [
        (0, t!("Зеркало →", "Mirror →", ja: "ミラー →", pt: "Espelhar →", zh: "镜像 →", es: "Reflejar →", de: "Spiegeln →", fr: "Miroir →", tw: "鏡像 →", uk: "Дзеркало →")),
        (1, t!("← Зеркало", "← Mirror", ja: "← ミラー", pt: "← Espelhar", zh: "← 镜像", es: "← Reflejar", de: "← Spiegeln", fr: "← Miroir", tw: "← 鏡像", uk: "← Дзеркало")),
        (2, t!("Обновить обе", "Update both", ja: "両方を更新", pt: "Atualizar ambas", zh: "更新两侧", es: "Actualizar ambas", de: "Beide ergänzen", fr: "Mettre à jour les deux", tw: "更新兩側", uk: "Оновити обидві")),
        (3, t!("Ничего", "Nothing", ja: "何もしない", pt: "Nada", zh: "全不处理", es: "Nada", de: "Nichts", fr: "Rien", tw: "全不處理", uk: "Нічого")),
    ]
}

pub(super) fn actions() -> [(usize, &'static str); 4] {
    [
        (0, t!("Копировать →", "Copy →", ja: "コピー →", pt: "Copiar →", zh: "复制 →", es: "Copiar →", de: "Kopieren →", fr: "Copier →", tw: "複製 →", uk: "Копіювати →")),
        (1, t!("← Копировать", "← Copy", ja: "← コピー", pt: "← Copiar", zh: "← 复制", es: "← Copiar", de: "← Kopieren", fr: "← Copier", tw: "← 複製", uk: "← Копіювати")),
        (2, t!("Удалить", "Delete", ja: "削除", pt: "Excluir", zh: "删除", es: "Eliminar", de: "Löschen", fr: "Supprimer", tw: "刪除", uk: "Видалити")),
        (3, t!("Пропустить", "Skip", ja: "スキップ", pt: "Ignorar", zh: "跳过", es: "Omitir", de: "Auslassen", fr: "Ignorer", tw: "略過", uk: "Пропустити")),
    ]
}

pub(super) fn bottom() -> [(usize, &'static str); 4] {
    [
        (0, t!("Одинаковые", "Show same", ja: "同じも表示", pt: "Mostrar iguais", zh: "显示相同项", es: "Ver iguales", de: "Gleiche zeigen", fr: "Voir identiques", tw: "顯示相同項", uk: "Однакові")),
        (1, t!("Сравнить содержимое", "Compare contents", ja: "内容を比較", pt: "Comparar conteúdo", zh: "比较内容", es: "Comparar contenido", de: "Inhalt vergleichen", fr: "Comparer le contenu", tw: "比較內容", uk: "Порівняти вміст")),
        (2, t!("Синхронизировать…", "Synchronize…", ja: "同期…", pt: "Sincronizar…", zh: "同步…", es: "Sincronizar…", de: "Synchronisieren…", fr: "Synchroniser…", tw: "同步…", uk: "Синхронізувати…")),
        (3, t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tw: "關閉", uk: "Закрити")),
    ]
}
