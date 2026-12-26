# rust-startup

Everything that starts with Windows in one window, and (`--watch`) a note when something new appears. Reading and the
reversible switch live in `common/src/autostart/` (shared with rtaskmgr's Startup page); the window is `winrust-gui`.

| File under `src/` | What |
|---|---|
| `main.rs`, `single.rs` | `--watch`, `--apply <on\|off\|delete> <place> <id>` (elevated copy), `--show <id>`; one window per session |
| `entry/` | a row: title, target file (`target.rs`), version and icon (`info.rs`), signature (`trust.rs`), Task Scheduler and shortcuts (`com.rs`) |
| `change/` | what may be changed, the attempt, the elevated attempt (`elevated.rs`), the copy saved before a delete (`backup.rs`) |
| `seen/` | what was there last time: pure diff and file format (`mod.rs`), `%LOCALAPPDATA%\WinRust\startup-seen.txt` (`store.rs`) |
| `ui/` | window (`mod.rs`), loading threads (`load.rs`, `received.rs`), list, details, buttons (`actions.rs`, `menu.rs`), filter and sort (`state.rs`, pure) |
| `watch/` | the watcher: change notifications (`signals.rs`), the Run value `WinRustStartup` (`setting.rs`), the note (`card*.rs`) |

Rules: the elevated copy takes only an action, a place and a hash, and looks the entry up itself. Commands read from the
system are shown, never run. Off is always the switch Windows itself has; nothing is deleted without a copy.

Never on a real system while testing: switching or deleting entries that are not your own test values, above all services
and tasks. Tests write only values named `winrust-*test*` under HKCU.
