# rust-search (`rs`)

An own Cargo project (not in the workspace): it needs `panic = "unwind"` so that service threads cannot take the process down.
It has its own `target\` and `Cargo.lock`. Test with `cargo test` in this folder or `scripts\check.ps1`.

Windows Search stays on next to it; only the switch in the component's settings **disables it** and blocks SearchHost. Do not run `rs --serve`, `rs --install` or `rs-launcher` unless a person asked.

## Two programs

- `rs.exe` (`src/main.rs` + `src/{index,ntfs,search,install}.rs`): `rs <term>` searches file names. `rs --serve` keeps the index in memory, follows the USN journal and
  answers queries over one named pipe per NTFS drive. `rs --install` makes the server a SYSTEM scheduled task. Index slot = MFT record number.
- `rs-launcher.exe` (`src/bin/rs-launcher/`): the Alt+Space search card, Run mode, the mod runtime and the mod store window, split into focused submodules (`main`, `state`, `lifecycle`, `long_search`, `launch`, `mods`, `hotkeys`, `input`, `wndproc`, `menu`, `purge`, `format`, `ime`, `render_purge`, `render`).

The client side of the pipe is in `common/src/search.rs`; topbar uses it too.

| File / folder under `src/` | What |
|---|---|
| `main.rs`, `index.rs`, `ntfs.rs`, `search.rs`, `install.rs` | `rs.exe` named-pipe server, compact MFT index, USN journal tailing, query engine, and scheduled-task install |
| `filtered.rs` | searches with filters (`size:>10mb modified:week folder:src ext:pdf type:image -ext:tmp "two words"`; syntax: `common/src/search/filter/`): name and folder first, then size and date of what is left, one second per answer; the client asks again until it is whole |
| `meta.rs`, `record.rs` | reads size and date from file records (`FSCTL_GET_NTFS_FILE_RECORD`), keeps what a broad search read for two minutes (12 bytes per record number), forgets what the journal says has changed |
| `bin/rs-launcher/` | `rs-launcher.exe` UI, window procedure, input/IME, launch/mods/hotkeys, context menu, purge flow, and GDI/GDI+ rendering |
| `bin/rs-launcher/long_search.rs` | the card's filter searches: partial answers, the footer's progress, size and date of the rows |
| `bin/rs-launcher/text_search.rs` | the card's `text:` search (engine: `common/src/content/`), the "Search inside files" row and Ctrl+F, the two-line row of a hit |
| `watch.rs` | breaks off a pipe client that sends no request or does not read its answer |
| `common.rs` | NTFS drive list and helpers shared by both programs |
| `quick.rs`, `quick/units.rs` | instant rows above file results: calculator, unit conversion (`10 km in miles`), Windows tools and settings by name |
| `recent.rs` | search history |
| `run.rs`, `run/suggest.rs` | Run mode (Win+R through topbar), history, and suggestion ranking |
| `regsweep.rs` | registry traces of a deleted file: scan, back up to a `.reg`, then delete |
| `mods_rt.rs`, `mods_rt/{dispatch,pace}.rs` | the runtime: `every` / `at` timers, `on` events, hooks, search rows, and text expansion |
| `script.rs`, `script/{host,syntax,engine}.rs`, `script_host.rs` | the Rhai mod language, syntax preprocessor, sandboxed engine, and Win32 host bindings |
| `signed.rs` | checks `mods/verified.txt` against `mods/verified.sig` ("checked by a moderator") |
| `store_win.rs`, `store_win/{wnd,paint}.rs` | the mod store window, drawn by hand |
| `apps_win.rs`, `apps_win/paint.rs` | the WinRust app store window |
| `issue_win.rs` | in-app issue reporting dialog |

## The pipe protocol

`rs.exe` and its clients are updated separately. A request is the typed text, then one exclusion per line; a reply is one path per line.
Anything new in a reply must be a line that starts with `... `: older clients skip those. A text with filters ends with
`... looked at 5 of 10`; its absence tells a client that the service is from before filters. An older service finds nothing for a
text with a `:` or a `"`, as no file name holds them.

## Mods

`.rhai` mods run in a sandbox (`script.rs` and `script/{host,engine}.rs` decide what they may do); `.txt` mods (`common/src/mods.rs`) can run any command.
`mods/index.txt` must list every mod. Files in `mods/` are signed by the owner only after review: do not edit `verified.*` or run `scripts\sign-mods.ps1`.
