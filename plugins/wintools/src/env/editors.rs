//! The boxes that edit one variable or one line of the hosts file.
use super::hosts::{self, Entry, Invalid};
use super::modal::{self, checked, item, label};
use super::vars::{self, Var};
use crate::gui::*;
use winrust_common::t;

const NAME: usize = 1001;
const VALUE: usize = 1002;
const EXPAND: usize = 1003;
const ON: usize = 1004;

/// None = cancelled. `taken` says whether another variable of this scope has the name.
pub fn variable(owner: HWND, title: &str, start: &Var, taken: impl Fn(&str) -> bool) -> Option<Var> {
    let mut result = None;
    let value = start.text().unwrap_or_default();
    modal::run(
        owner,
        title,
        620,
        260,
        |h| {
            label(h, t!("Имя", "Name", tw: "名稱", uk: "Назва", es: "Nombre", pt: "Nome", de: "Name", fr: "Nom"), 16, 12, 560);
            let name = modal::edit(h, NAME, &start.name, 16, 32, 570);
            label(h, t!("Значение", "Value", tw: "值", uk: "Значення", es: "Valor", pt: "Valor", de: "Wert", fr: "Valeur"), 16, 68, 560);
            let v = modal::edit(h, VALUE, &value, 16, 88, 570);
            let expand = t!("Подставлять %ПЕРЕМЕННЫЕ% (REG_EXPAND_SZ)", "Expand %VARIABLES% in it (REG_EXPAND_SZ)", tw: "展開其中的 %變數%（REG_EXPAND_SZ）", uk: "Підставляти %ЗМІННІ% (REG_EXPAND_SZ)", es: "Expandir %VARIABLES% (REG_EXPAND_SZ)", pt: "Expandir %VARIÁVEIS% (REG_EXPAND_SZ)", de: "%VARIABLEN% darin ersetzen (REG_EXPAND_SZ)", fr: "Développer les %VARIABLES% (REG_EXPAND_SZ)");
            modal::check(h, EXPAND, expand, start.ty == vars::EXPAND_SZ, 16, 124, 570);
            modal::ok_cancel(h);
            if start.name.is_empty() { name } else { v }
        },
        |h, id, _| {
            if id != IDOK as usize {
                return None;
            }
            let (name, value) = (text(item(h, NAME)).trim().to_string(), text(item(h, VALUE)));
            let problem = if !vars::name_ok(&name) {
                Some(t!("Имя пустое, слишком длинное или содержит «=».", "The name is empty, too long or contains '='.", tw: "名稱為空、過長或包含「=」。", uk: "Назва порожня, задовга або містить «=».", es: "El nombre está vacío, es muy largo o contiene '='.", pt: "O nome está vazio, longo demais ou contém '='.", de: "Der Name ist leer, zu lang oder enthält '='.", fr: "Le nom est vide, trop long ou contient « = »."))
            } else if taken(&name) {
                Some(t!("Такая переменная уже есть.", "There is a variable with this name already.", tw: "已有同名的變數。", uk: "Така змінна вже є.", es: "Ya existe una variable con ese nombre.", pt: "Já existe uma variável com esse nome.", de: "Eine Variable mit diesem Namen gibt es schon.", fr: "Une variable porte déjà ce nom."))
            } else if !vars::value_ok(&value) {
                Some(t!("Значение слишком длинное (32767 знаков) или многострочное.", "The value is too long (32767 characters) or has line breaks.", tw: "值過長（32767 字元）或含換行。", uk: "Значення задовге (32767 знаків) або містить перенесення рядків.", es: "El valor es muy largo (32767 caracteres) o tiene saltos de línea.", pt: "O valor é longo demais (32767 caracteres) ou tem quebras de linha.", de: "Der Wert ist zu lang (32767 Zeichen) oder enthält Zeilenumbrüche.", fr: "La valeur est trop longue (32767 caractères) ou contient des retours à la ligne."))
            } else {
                None
            };
            if let Some(p) = problem {
                info(h, p);
                return None;
            }
            result = Some(Var::new(&name, &value, checked(h, EXPAND)));
            Some(true)
        },
    );
    result
}

pub fn invalid_text(i: Invalid) -> &'static str {
    match i {
        Invalid::Address => t!("Это не адрес IPv4 или IPv6.", "This is not an IPv4 or IPv6 address.", tw: "這不是 IPv4 或 IPv6 位址。", uk: "Це не адреса IPv4 чи IPv6.", es: "No es una dirección IPv4 o IPv6.", pt: "Isto não é um endereço IPv4 ou IPv6.", de: "Das ist keine IPv4- oder IPv6-Adresse.", fr: "Ce n’est pas une adresse IPv4 ou IPv6."),
        Invalid::Name => t!("Имена: латинские буквы, цифры, «-», «_» и точки (другие буквы — в punycode).", "Names: letters a–z, digits, '-', '_' and dots (other letters as punycode).", tw: "名稱僅限英文字母、數字、-、_ 與點（其他文字請用 punycode）。", uk: "Імена: латинські літери, цифри, «-», «_» і крапки (інші — в punycode).", es: "Nombres: letras a–z, dígitos, '-', '_' y puntos (otras letras en punycode).", pt: "Nomes: letras a–z, dígitos, '-', '_' e pontos (outras letras em punycode).", de: "Namen: Buchstaben a–z, Ziffern, '-', '_' und Punkte (andere als Punycode).", fr: "Noms : lettres a–z, chiffres, « - », « _ » et points (autres en punycode)."),
        Invalid::TooManyNames => t!("Windows читает не больше 9 имён в строке.", "Windows reads no more than 9 names on one line.", tw: "Windows 每行最多讀取 9 個名稱。", uk: "Windows читає не більше 9 імен у рядку.", es: "Windows no lee más de 9 nombres por línea.", pt: "O Windows lê no máximo 9 nomes por linha.", de: "Windows liest höchstens 9 Namen je Zeile.", fr: "Windows lit au plus 9 noms par ligne."),
        Invalid::Comment => t!("Комментарий слишком длинный или его буквы не подходят к кодировке файла.", "The comment is too long, or its letters do not fit the file's encoding.", tw: "註解過長，或其文字與檔案編碼不符。", uk: "Коментар задовгий або його літери не підходять до кодування файлу.", es: "El comentario es muy largo o sus letras no caben en la codificación del archivo.", pt: "O comentário é longo demais ou não cabe na codificação do arquivo.", de: "Der Kommentar ist zu lang oder passt nicht zur Kodierung der Datei.", fr: "Le commentaire est trop long ou ne convient pas à l’encodage du fichier."),
    }
}

/// `apply` writes the entry into the file and says what is wrong with it, if anything.
pub fn host(owner: HWND, title: &str, start: &Entry, mut apply: impl FnMut(&Entry) -> Result<(), Invalid>) -> bool {
    modal::run(
        owner,
        title,
        560,
        330,
        |h| {
            label(h, t!("Адрес", "Address", tw: "位址", uk: "Адреса", es: "Dirección", pt: "Endereço", de: "Adresse", fr: "Adresse"), 16, 12, 500);
            let address = modal::edit(h, NAME, &start.address, 16, 32, 510);
            label(h, t!("Имена (через пробел)", "Names (separated by spaces)", tw: "名稱（以空格分隔）", uk: "Імена (через пробіл)", es: "Nombres (separados por espacios)", pt: "Nomes (separados por espaços)", de: "Namen (durch Leerzeichen getrennt)", fr: "Noms (séparés par des espaces)"), 16, 68, 500);
            modal::edit(h, VALUE, &start.names.join(" "), 16, 88, 510);
            label(h, t!("Комментарий", "Comment", tw: "註解", uk: "Коментар", es: "Comentario", pt: "Comentário", de: "Kommentar", fr: "Commentaire"), 16, 124, 500);
            modal::edit(h, EXPAND, &start.comment, 16, 144, 510);
            modal::check(h, ON, t!("Включено", "Switched on", tw: "啟用", uk: "Увімкнено", es: "Activada", pt: "Ativada", de: "Eingeschaltet", fr: "Activée"), start.on, 16, 184, 500);
            modal::ok_cancel(h);
            address
        },
        |h, id, _| {
            if id != IDOK as usize {
                return None;
            }
            let entry = hosts::typed(checked(h, ON), &text(item(h, NAME)), &text(item(h, VALUE)), &text(item(h, EXPAND)));
            match entry.and_then(|e| apply(&e)) {
                Ok(()) => Some(true),
                Err(i) => {
                    info(h, invalid_text(i));
                    None
                }
            }
        },
    )
}
