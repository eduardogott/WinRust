//! One folder or shortcut to the Recycle Bin, or nothing: what the bin cannot take stays where it is.
use super::{Done, changed};
use crate::left::policy::low;
use std::{cell::Cell, fs::File, os::windows::fs::{MetadataExt, OpenOptionsExt}, path::Path, rc::Rc};
use windows::{Win32::{Foundation::{E_ABORT, MAX_PATH}, System::Com::{CLSCTX_ALL, CoCreateInstance}, UI::Shell::*}, core::{HRESULT, HSTRING, PCWSTR, Ref, Result, implement}};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY, FILE_SHARE_READ, FILE_SHARE_WRITE};
use winrust_common::t;

/// The folder open so that nobody can rename or delete it (no FILE_SHARE_DELETE) while something in it is removed.
fn hold(dir: &Path) -> Option<File> {
    let f = std::fs::OpenOptions::new().access_mode(FILE_LIST_DIRECTORY).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(dir).ok()?;
    let m = f.metadata().ok()?;
    (m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0).then_some(f)
}

/// Is `path` a real file or folder in a folder that is reached through no link? The folder above it is followed like
/// Windows would follow it, and must end where its name says.
pub(super) fn in_place(path: &str) -> bool {
    let p = Path::new(path);
    let own = p.symlink_metadata().is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0);
    let real = |d: &Path| d.canonicalize().is_ok_and(|c| low(c.to_string_lossy().trim_start_matches(r"\\?\")) == low(&d.to_string_lossy()));
    own && p.parent().is_some_and(real)
}

/// What the shell found when it came to the item.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Seen { Nothing, Moved, NoBin, Changed }

#[implement(IFileOperationProgressSink)]
struct Sink { path: String, seen: Rc<Cell<Seen>> }

impl IFileOperationProgressSink_Impl for Sink_Impl {
    /// The last moment before the shell acts. Without this flag the item would be deleted for good.
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        let bin = flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0;
        let seen = if !bin { Seen::NoBin } else if !in_place(&self.path) { Seen::Changed } else { return Ok(()) };
        self.seen.set(seen);
        Err(E_ABORT.into())
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        if hr.is_ok() && new.is_some() {
            self.seen.set(Seen::Moved);
        }
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) }
    fn ResetTimer(&self) -> Result<()> { Ok(()) }
    fn PauseTimer(&self) -> Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> Result<()> { Ok(()) }
}

fn shell_delete(path: &str, seen: &Rc<Cell<Seen>>) -> Result<()> {
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT | FOF_NOERRORUI | FOF_NO_CONNECTED_ELEMENTS | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let sink: IFileOperationProgressSink = Sink { path: path.into(), seen: seen.clone() }.into();
        op.DeleteItem(&item, &sink)?;
        op.PerformOperations()
    }
}

/// COM must be running on this thread, and the path must have passed the rules.
pub fn recycle(path: &str) -> Done {
    if path.encode_utf16().count() >= MAX_PATH as usize - 1 {
        return Err(t!("Путь слишком длинный для корзины", "The path is too long for the Recycle Bin", ja: "パスが長すぎてごみ箱に移動できません", pt: "O caminho é longo demais para a Lixeira", zh: "路径太长，无法移到回收站", es: "La ruta es demasiado larga para la Papelera de reciclaje", de: "Der Pfad ist zu lang für den Papierkorb", fr: "Le chemin est trop long pour la Corbeille", tr: "Yol, Geri Dönüşüm Kutusu için çok uzun", tw: "路徑過長，無法移至資源回收筒", ko: "경로가 너무 길어 휴지통으로 옮길 수 없습니다", uk: "Шлях надто довгий для кошика").into());
    }
    // every folder above it, without the drive itself; they stay open until the item is gone
    let above: Vec<&Path> = Path::new(path).ancestors().skip(1).filter(|a| a.parent().is_some()).collect();
    let held: Vec<File> = above.iter().map_while(|a| hold(a)).collect();
    if held.len() != above.len() || !in_place(path) {
        return Err(changed());
    }
    let seen = Rc::new(Cell::new(Seen::Nothing));
    let r = shell_delete(path, &seen);
    let gone = Path::new(path).symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    match (seen.get(), gone, r) {
        (_, true, _) => Ok(()),
        (Seen::NoBin, ..) => Err(t!("Не помещается в корзину или у диска её нет, оставлено на месте", "It does not fit in the Recycle Bin, or the drive has none: left in place", ja: "ごみ箱に入りきらないか、ドライブにごみ箱がないため、そのまま残しました", pt: "Não cabe na Lixeira ou a unidade não tem uma: mantido no lugar", zh: "回收站放不下，或该驱动器没有回收站：已保留原处", es: "No cabe en la Papelera de reciclaje o la unidad no tiene: se dejó en su sitio", de: "Passt nicht in den Papierkorb, oder das Laufwerk hat keinen: nicht entfernt", fr: "Ne tient pas dans la Corbeille, ou le lecteur n’en a pas : laissé en place", tr: "Geri Dönüşüm Kutusu'na sığmıyor veya sürücüde kutu yok: yerinde bırakıldı", tw: "資源回收筒容納不下，或該磁碟機沒有資源回收筒：已保留在原處", ko: "휴지통에 들어가지 않거나 드라이브에 휴지통이 없어 그대로 두었습니다", uk: "Не вміщується в кошик або диск його не має, залишено на місці").into()),
        (Seen::Changed, ..) => Err(changed()),
        (_, _, Err(e)) if e.code() != E_ABORT => Err(e.message()),
        _ => Err(t!("Не удалено: файл открыт в другой программе или нет доступа", "Not removed: a file is open in another program, or access was denied", ja: "削除できません: ファイルが別のプログラムで開かれているか、アクセスが拒否されました", pt: "Não removido: um arquivo está aberto em outro programa ou o acesso foi negado", zh: "未删除：文件在另一程序中打开，或访问被拒绝", es: "No se quitó: un archivo está abierto en otro programa o se denegó el acceso", de: "Nicht entfernt: Eine Datei ist in einem anderen Programm geöffnet, oder der Zugriff wurde verweigert", fr: "Non supprimé : un fichier est ouvert dans un autre programme ou l’accès est refusé", tr: "Kaldırılmadı: bir dosya başka bir programda açık veya erişim engellendi", tw: "未移除：檔案正由其他程式開啟，或存取遭拒", ko: "제거하지 않음: 다른 프로그램에서 파일이 열려 있거나 액세스가 거부되었습니다", uk: "Не видалено: файл відкрито в іншій програмі або немає доступу").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_reached_through_a_junction_is_not_in_place() {
        let base = std::env::temp_dir().canonicalize().unwrap().join(format!("rust-apps-bin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("real").join("Foo")).unwrap();
        let s = |p: &str| base.join(p).to_string_lossy().trim_start_matches(r"\\?\").to_string();
        assert!(in_place(&s(r"real\Foo")) && !in_place(&s(r"real\Bar")));
        assert!(hold(Path::new(&s("real"))).is_some() && hold(Path::new(&s("none"))).is_none());
        // a junction as the item itself, as its direct parent and higher up
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J", &s("link"), &s("real")]).output().is_ok_and(|o| o.status.success());
        if made && std::fs::symlink_metadata(s("link")).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0) {
            std::fs::create_dir_all(s(r"real\Foo\Deep")).unwrap();
            assert!(!in_place(&s("link")) && !in_place(&s(r"link\Foo")) && !in_place(&s(r"link\Foo\Deep")));
            assert!(hold(Path::new(&s("link"))).is_none());
            let _ = std::fs::remove_dir(s("link"));
        }
        std::fs::remove_dir_all(&base).unwrap();
    }
}
