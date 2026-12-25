//! "Copy to the other pane" and "Move to the other pane".
use super::*;

pub(crate) fn copy_label() -> &'static str {
    t!("Копировать в другую панель", "Copy to the other pane", ja: "もう一方のウィンドウにコピー", pt: "Copiar para o outro painel", zh: "复制到另一个窗格", es: "Copiar al otro panel", de: "In den anderen Bereich kopieren", fr: "Copier dans l’autre volet", tr: "Diğer bölmeye kopyala", tw: "複製到另一個窗格", ko: "다른 창으로 복사", uk: "Копіювати в іншу панель")
}

pub(crate) fn move_label() -> &'static str {
    t!("Переместить в другую панель", "Move to the other pane", ja: "もう一方のウィンドウに移動", pt: "Mover para o outro painel", zh: "移动到另一个窗格", es: "Mover al otro panel", de: "In den anderen Bereich verschieben", fr: "Déplacer dans l’autre volet", tr: "Diğer bölmeye taşı", tw: "移動到另一個窗格", ko: "다른 창으로 이동", uk: "Перемістити в іншу панель")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Refusal { NoFolder, SameFolder, Archive }

/// Why nothing can be sent into `to`, the folder of the other pane.
fn refused(to: &Path, from: &[PathBuf], searching: bool, archive: bool) -> Option<Refusal> {
    if archive { return Some(Refusal::Archive); }
    if searching || this_pc(to) || !to.is_absolute() { return Some(Refusal::NoFolder); }
    from.iter().all(|p| p.parent().is_some_and(|f| pins::same_path(f, to))).then_some(Refusal::SameFolder)
}

fn why(no: Refusal) -> &'static str {
    match no {
        Refusal::NoFolder => t!("В другой панели не открыта папка, в которую можно копировать.", "The other pane doesn't show a folder that files can be put into.", ja: "もう一方のウィンドウには、ファイルを置けるフォルダーが表示されていません。", pt: "O outro painel não mostra uma pasta que possa receber arquivos.", zh: "另一个窗格未显示可放入文件的文件夹。", es: "El otro panel no muestra una carpeta en la que se puedan poner archivos.", de: "Der andere Bereich zeigt keinen Ordner, der Dateien aufnehmen kann.", fr: "L’autre volet n’affiche pas un dossier pouvant recevoir des fichiers.", tr: "Diğer bölmede dosya konabilecek bir klasör açık değil.", tw: "另一個窗格未顯示可放入檔案的資料夾。", uk: "В іншій панелі не відкрито теку, у яку можна копіювати."),
        Refusal::SameFolder => t!("В обеих панелях открыта одна и та же папка.", "Both panes show the same folder.", ja: "両方のウィンドウに同じフォルダーが表示されています。", pt: "Os dois painéis mostram a mesma pasta.", zh: "两个窗格显示的是同一个文件夹。", es: "Los dos paneles muestran la misma carpeta.", de: "Beide Bereiche zeigen denselben Ordner.", fr: "Les deux volets affichent le même dossier.", tr: "İki bölmede de aynı klasör açık.", tw: "兩個窗格顯示的是同一個資料夾。", uk: "В обох панелях відкрито ту саму теку."),
        Refusal::Archive => t!("В другой панели открыт архив: в него нельзя добавлять файлы.", "The other pane shows an archive: files can't be added to it.", ja: "もう一方のウィンドウにはアーカイブが表示されています。ファイルは追加できません。", pt: "O outro painel mostra um arquivo compactado: não é possível adicionar arquivos a ele.", zh: "另一个窗格显示的是压缩文件，无法向其中添加文件。", es: "El otro panel muestra un archivo comprimido: no se le pueden añadir archivos.", de: "Der andere Bereich zeigt ein Archiv: Dateien lassen sich nicht hinzufügen.", fr: "L’autre volet affiche une archive : impossible d’y ajouter des fichiers.", tr: "Diğer bölmede bir arşiv açık: içine dosya eklenemez.", tw: "另一個窗格顯示的是壓縮檔，無法新增檔案。", uk: "В іншій панелі відкрито архів: до нього не можна додавати файли."),
    }
}

/// The selection of the current pane goes to the other one's folder.
pub(crate) fn send_selected(h: HWND, cut: bool) {
    let paths = if current() { selected() } else { crate::selected().2 };
    send(h, &paths, cut);
}

/// Copies or moves `paths`, items of the current pane, into the folder of the other one: the same way as a paste, so taken
/// names are asked about and Undo works. Out of an archive things are only copied.
pub(crate) fn send(h: HWND, paths: &[PathBuf], cut: bool) {
    if !on() || paths.is_empty() { return; }
    let (from_first, to) = if current() { (false, cur_dir()) } else { (true, dir()) };
    let to_search = !from_first && ui::searching(); // the first pane shows hits from anywhere
    if let Some(no) = refused(&to, paths, to_search, zipx::split_zip(&to).is_some()) { return warn(h, why(no)); }
    let packed = zip_names(paths).is_some();
    let paths = match real_paths(paths) { Ok(p) => p, Err(e) => return warn(h, &e) };
    transfer(h, paths, &to, cut && !packed, 0);
    reload(h); // what the shell did at once; a job of ours reads both panes again when it ends
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_go_only_into_a_real_other_folder() {
        let from = [PathBuf::from(r"C:\a\x.txt"), PathBuf::from(r"C:\a\sub")];
        assert_eq!(refused(Path::new(r"C:\b"), &from, false, false), None);
        assert_eq!(refused(Path::new(r"C:\A"), &from, false, false), Some(Refusal::SameFolder)); // names do not differ by case
        assert_eq!(refused(Path::new(THIS_PC), &from, false, false), Some(Refusal::NoFolder));
        assert_eq!(refused(Path::new(""), &from, false, false), Some(Refusal::NoFolder));
        assert_eq!(refused(Path::new(r"C:\b"), &from, true, false), Some(Refusal::NoFolder)); // search hits are no folder
        assert_eq!(refused(Path::new(r"C:\b\c.zip"), &from, false, true), Some(Refusal::Archive));
        // hits of a search, one of them elsewhere: that one can go
        assert_eq!(refused(Path::new(r"C:\a"), &[PathBuf::from(r"C:\a\x"), PathBuf::from(r"C:\z\y")], false, false), None);
    }
}
