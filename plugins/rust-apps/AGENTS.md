# rust-apps: the app uninstaller

Lists the programs of the Uninstall keys and the user's Store apps, runs a program's own uninstaller, then offers what it
left behind. Window code and theme come from `plugins/wintools/gui`; the Uninstall keys, the command parser, sizes and
.reg export are in `common/` (`programs/`, `regtree.rs`, `guard.rs`), shared with rust-settings and WinRust Disk.

| Path in `src/` | What |
|---|---|
| `ui/main_window.rs`, `ui/programs.rs`, `ui/rows.rs` | the window and its commands; the list; filter and sort (pure) |
| `ui/flow.rs` | uninstall, wait, look for leftovers, on workers |
| `ui/found.rs`, `ui/ask.rs`, `ui/sheet.rs` | the leftovers window; the question before a removal; the modal window both use |
| `ui/table.rs`, `ui/icons.rs` | list view calls; program icons |
| `uninst/` | starts the uninstall command and tells when it is done |
| `store.rs` | Store apps: list and remove |
| `left/names.rs`, `left/policy.rs` | when a name matches; what may go at all (pure, tested) |
| `left/subject.rs`, `scan.rs`, `keys.rs`, `links.rs`, `tasks.rs` | what is known of a program; looking for its leftovers |
| `remove/` | the removal: `recycle.rs`, `backup.rs`, the administrator copy (`elevate.rs`, `wire.rs`) |

## Rules
- A leftover is offered only on strong evidence; when in doubt `policy.rs` says no. Change it together with its tests.
- Everything that removes asks `policy.rs` again right before, in the administrator copy too. That copy believes nothing
  it is told: it shows the list itself.
- Nothing is deleted for good: files go to the Recycle Bin, keys and tasks are saved under
  `%LOCALAPPDATA%\WinRust\uninstaller-backup` first.

## Never on a real system while testing
Do not press Uninstall on a program or app you want to keep, and do not confirm a removal in the leftovers window.
