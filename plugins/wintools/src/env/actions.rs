//! What the buttons do to the staged variables and hosts lines.
use super::hosts::{Entry, Hosts};
use super::vars::{self, Var};
use super::view::*;
use super::{editors, paths, with};
use crate::gui::*;
use winrust_common::{t, tf};

/// The variable of the picked row.
fn picked_var(h: HWND) -> Option<(bool, Var)> {
    let row = *picked(item(h, LIST_VARS)).first()?;
    with(|a| {
        let &(system, i) = a.rows.get(row)?;
        Some((system, (if system { &a.system.now } else { &a.user.now }).get(i)?.clone()))
    })?
}

fn names_of(system: bool) -> Vec<String> {
    with(|a| (if system { &a.system.now } else { &a.user.now }).iter().map(|v| v.name.clone()).collect()).unwrap_or_default()
}

/// Puts `new` where `old` was (or adds it), keeping the list sorted by name.
pub(super) fn put_var(h: HWND, system: bool, old: Option<&str>, new: Option<Var>) {
    with(|a| {
        let set = if system { &mut a.system.now } else { &mut a.user.now };
        if let Some(old) = old {
            set.retain(|v| !vars::same_name(&v.name, old));
        }
        set.extend(new);
        set.sort_by_key(|v| v.name.to_uppercase());
    });
    unselect(item(h, LIST_VARS)); // the rows have moved
    refresh(h);
}

pub(super) fn add_var(h: HWND, system: bool) {
    let title = if system {
        t!("Новая системная переменная", "New system variable", tw: "新增系統變數", uk: "Нова системна змінна", es: "Nueva variable del sistema", pt: "Nova variável do sistema", de: "Neue Systemvariable", fr: "Nouvelle variable système")
    } else {
        t!("Новая своя переменная", "New user variable", tw: "新增使用者變數", uk: "Нова своя змінна", es: "Nueva variable de usuario", pt: "Nova variável de usuário", de: "Neue Benutzervariable", fr: "Nouvelle variable utilisateur")
    };
    let taken = names_of(system);
    let start = Var::new("", "", false);
    if let Some(v) = editors::variable(h, title, &start, |n| taken.iter().any(|t| vars::same_name(t, n))) {
        put_var(h, system, None, Some(v));
    }
}

pub(super) fn edit_var(h: HWND) {
    let Some((system, var)) = picked_var(h) else { return };
    let Some(value) = var.text() else {
        return info(h, type_only());
    };
    let new = if vars::is_list(&var.name, &value) {
        // the type stays; a %VAR% added to a plain string makes it expandable, or it would never work
        paths::edit(h, &var.name, &value).filter(|v| *v != value).map(|v| {
            let expand = var.ty == vars::EXPAND_SZ || v.matches('%').count() >= 2 && value.matches('%').count() < 2;
            Var::new(&var.name, &v, expand)
        })
    } else {
        let taken = names_of(system);
        let title = var.name.clone();
        editors::variable(h, &title, &var, |n| !vars::same_name(n, &var.name) && taken.iter().any(|t| vars::same_name(t, n)))
    };
    let Some(new) = new else { return };
    if new.text().is_some_and(|v| !vars::value_ok(&v)) {
        return info(h, t!("Значение слишком длинное (32767 знаков).", "The value is too long (32767 characters).", tw: "值過長（32767 字元）。", uk: "Значення задовге (32767 знаків).", es: "El valor es muy largo (32767 caracteres).", pt: "O valor é longo demais (32767 caracteres).", de: "Der Wert ist zu lang (32767 Zeichen).", fr: "La valeur est trop longue (32767 caractères)."));
    }
    // nothing but the same text and type: the stored bytes stay as they are
    if new.name != var.name || new.text() != var.text() || new.ty != var.ty {
        put_var(h, system, Some(&var.name), Some(new));
    }
}

pub(super) fn delete_var(h: HWND) {
    let Some((system, var)) = picked_var(h) else { return };
    // the copy made for Restore could not give such a value back to the elevated step
    if var.text().is_none() {
        return info(h, type_only());
    }
    let ask = tf!("{0} нужна самой Windows. Всё равно удалить?", "Windows itself needs {0}. Delete it anyway?", tw: "Windows 本身需要 {0}。仍要刪除？", uk: "{0} потрібна самій Windows. Все одно видалити?", es: "Windows necesita {0}. ¿Eliminarla igualmente?", pt: "O próprio Windows precisa de {0}. Excluir mesmo assim?", de: "Windows selbst braucht {0}. Trotzdem löschen?", fr: "Windows a besoin de {0}. Supprimer quand même ?", var.name);
    if !vars::vital(&var.name) || confirm(h, &ask) {
        put_var(h, system, Some(&var.name), None);
    }
}

fn locked_message(h: HWND) {
    info(h, t!("Эти строки добавил плагин «Отключить лишнее»: уберите блок там же.", "These lines were added by the 'Turn off the junk' plugin: remove the block there.", tw: "這些行由「關閉多餘功能」外掛加入：請在該處移除。", uk: "Ці рядки додав плагін «Вимкнути зайве»: приберіть блок там само.", es: "Estas líneas las añadió el complemento «Quitar lo que sobra»: quite el bloque allí.", pt: "Estas linhas foram adicionadas pelo plugin 'Desativar o lixo': remova o bloco por lá.", de: "Diese Zeilen stammen vom Plugin „Unnötiges abschalten“: Entfernen Sie den Block dort.", fr: "Ces lignes viennent du module « Désactiver le superflu » : retirez le bloc depuis celui-ci."));
}

/// The lines of the file behind the picked rows, and whether any of them is another tool's.
fn picked_lines(h: HWND) -> (Vec<usize>, bool) {
    let rows = picked(item(h, LIST_HOSTS));
    with(|a| {
        let lines: Vec<usize> = rows.iter().filter_map(|&r| a.lines.get(r).copied()).collect();
        let locked = lines.iter().any(|&l| a.hosts.lines.get(l).is_some_and(|l| l.locked));
        (lines, locked)
    })
    .unwrap_or_default()
}

fn change_hosts(h: HWND, f: impl FnOnce(&mut Hosts)) {
    with(|a| {
        f(&mut a.hosts);
        a.hosts_dirty = a.hosts.bytes() != a.hosts_was;
    });
    refresh(h);
}

pub(super) fn add_or_edit_host(h: HWND, add: bool) {
    let (line, start) = if add {
        (0, Entry { on: true, address: "127.0.0.1".into(), names: vec![], comment: String::new() })
    } else {
        let (lines, locked) = picked_lines(h);
        if locked {
            return locked_message(h);
        }
        let Some((line, e)) = lines.first().and_then(|&l| Some((l, with(|a| a.hosts.entry_at(l))??))) else { return };
        (line, e)
    };
    if with(|a| a.hosts_error.is_some()) != Some(false) {
        return;
    }
    let title = if add {
        t!("Новая запись hosts", "New hosts entry", tw: "新增 hosts 項目", uk: "Новий запис hosts", es: "Nueva entrada de hosts", pt: "Nova entrada do hosts", de: "Neuer hosts-Eintrag", fr: "Nouvelle entrée hosts")
    } else {
        t!("Запись hosts", "Hosts entry", tw: "hosts 項目", uk: "Запис hosts", es: "Entrada de hosts", pt: "Entrada do hosts", de: "hosts-Eintrag", fr: "Entrée hosts")
    };
    let mut at = None;
    let done = editors::host(h, title, &start, |e| {
        with(|a| {
            if add { a.hosts.add(e).map(|i| at = Some(i)) } else { a.hosts.change(line, e) }
        })
        .unwrap_or(Ok(()))
    });
    if done {
        change_hosts(h, |_| {});
        if let Some(row) = at.and_then(|l| with(|a| a.lines.iter().position(|&x| x == l))?) {
            select(item(h, LIST_HOSTS), row);
        }
    }
}

pub(super) fn delete_or_toggle_hosts(h: HWND, delete: bool) {
    let (lines, locked) = picked_lines(h);
    if locked {
        return locked_message(h);
    }
    change_hosts(h, |hosts| if delete { hosts.remove(&lines) } else { lines.iter().for_each(|&l| hosts.toggle(l)) });
    if delete {
        unselect(item(h, LIST_HOSTS)); // else the next Delete takes the line that moved up
    }
}

fn type_only() -> &'static str {
    t!("Значения такого типа здесь только показываются.", "A value of this type is only shown here.", tw: "此類型的值僅供顯示。", uk: "Значення такого типу тут лише показуються.", es: "Un valor de este tipo solo se muestra aquí.", pt: "Um valor deste tipo só é exibido aqui.", de: "Werte dieses Typs werden hier nur angezeigt.", fr: "Une valeur de ce type est seulement affichée.")
}
