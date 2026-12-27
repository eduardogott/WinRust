# common (`winrust-common`)

Code shared by every program and by the installer. Look here before writing a helper: process, registry, service, window, search and
MFT code usually exists. Test with `scripts\check.ps1 -p winrust-common`.

Use it with `#[macro_use] extern crate winrust_common;` at the crate root.

## Texts

- `t!(ru, en, ja: .., pt: .., zh: .., ..)` is a text in the current language; `tf!` is `format!` with the same arms (checked at compile time).
  A language without its arm shows English.
- Languages: en, ru, ja, pt, zh, cs, es, de, fr, tr, zh-TW (`tw:`), ko, uk. The list is `Lang` in `src/i18n.rs` (re-exported from `src/lib.rs`); the choice is in `%ProgramData%\WinRust\lang.txt`.
- `lang!()` and `en!()` return Russian under `cfg!(test)`, so unit tests keep Russian expectations. Use them, not `lang()`, in code that has tests.
- Static tables of texts go through `tables.rs` (keyed by the English text; exempt from ADR-0001 line limits as a lookup data table).

## Modules

| Path under `src/` | What |
|---|---|
| `lib.rs`, `i18n.rs` | crate root, i18n macros, `Lang` / `lang.txt` switching, `utf8_console`, shared small helpers |
| `style/` | UI style (`style.txt`), cache, bar/palette/glass/themes/backdrop/fonts, Windows-looks colours, the 98 / 7 bevels and gloss (`mod.rs`, `storage.rs`, `cache.rs`, `bar.rs`, `palette.rs`, `glass.rs`, `themes.rs`, `backdrop.rs`, `corners.rs`, `fonts.rs`, `windows_looks.rs`, `classic.rs`). `style()` is what this program shows (`own.rs`: rust-explorer can have its own), `bar_style()` what the bar shows |
| `shortcuts/` | centralized keyboard shortcut registry (`%APPDATA%\WinRust\shortcuts.txt`), `get`/`cached`/`reload`, conflict checks (`mod.rs`, `catalog.rs`, `store.rs`). Guide: `docs/agents/shortcuts.md` |
| `install/`, `store/` | WinRust install/update/stale-copy helpers (`install/{mod,updates,stale}.rs`) and Store package index/install (`store/{mod,index,install}.rs`) |
| `reg.rs`, `startup.rs`, `svc.rs`, `proc.rs` | registry, Run/StartupApproved helpers, services, processes without starting `reg.exe` / `sc.exe` / PowerShell |
| `autostart/` | everything that starts with Windows (`source.rs` the places, `services.rs`, `tasks.rs`, `packages.rs`, `unusual.rs`, `command.rs`): reading it and the reversible switch; rtaskmgr's Startup page and rust-startup |
| `journal.rs` | format of the installer's change journal (old value first); pure, with tests |
| `mft.rs`, `mft_walk.rs`, `mft_runs.rs` | NTFS MFT reader and data-run decoding, directory-walk fallback for ReFS/other file systems (rust-search, wiztree, rs-du) |
| `disk/` | what WinRust Disk and rs-du make of a scan: identical files (`same.rs`), files opened for reading without following links or downloading from the cloud (`reader.rs`), what grew since an earlier scan (`growth.rs`, `folders.rs`, `shots.rs`) |
| `search/`, `apps/`, `content/`, `extract/` | rust-search pipe client and exclusion/pin rules (`search/{mod,rules}.rs`), search filters such as `size:>10mb` and their dates (`search/{filter/,when,filtered}.rs`), Start Menu / AppsFolder catalog (`apps/{mod,shell}.rs`, feature `apps`), search inside files (`content/`: the `text:` line in `query.rs`, which files in `files.rs`, the cache, the snippet), text extraction (`extract/`: a module per format) |
| `power_mode.rs` | Windows' power mode (efficiency / balanced / performance), the undocumented overlay calls |
| `launch/`, `settings/`, `power.rs`, `desktop.rs`, `fg.rs`, `place.rs` | shell-less versions of what Explorer normally does (`launch/{mod,paths}.rs`, `settings/{mod,explorer}.rs`) |
| `window_list.rs`, `bar_displays.rs` | which windows and displays the bar and Alt+Tab use (pure rules) |
| `net_bytes.rs` | network bytes per process from an ETW session (administrator only): rtaskmgr-win32, rust-network |
| `numbers.rs` | commas and percents as typed into the two calculators (wintools, rust-search) |
| `folders.rs` | known folders as Windows reports them, and which temp folders may be emptied (never what `%TEMP%` alone says) |
| `held.rs` | `Held`: a folder the user can change, kept from being swapped for a link while an elevated program works in it |
| `files.rs`, `wallpaper.rs` | file-manager commands subset, age-aware Temp cleaning (`clean_dir`), the desktop wallpaper bitmap |
| `msg.rs` | `msg::next`: GetMessageW for every message loop. Never write `GetMessageW(..) > 0`: a UAC prompt can fail one call and end the program (#1533) |
| `frames.rs` | `frames::next(h, id)`: one `WM_TIMER` after the next screen frame. Use it for animation instead of a 15 / 16 ms `SetTimer` |
| `quiet.rs` | the "Do not disturb" switch shared by the bar and the notification centre |
| `crash.rs` | `log_panics(name)`, first in `main`: writes a panic to `%LOCALAPPDATA%\WinRust\<name>-crash.log` |
| `fallback.rs` | a stand-in that crashed three times in a day steps aside for the Windows program (`%LOCALAPPDATA%\WinRust\fallback.txt`) |
| `vulkan.rs` | `crashed()`: a Vulkan driver crashed one of our programs before, so rust-glass draws without Vulkan (#1727); notes such a crash in `%LOCALAPPDATA%\WinRust\vulkan-crash.txt` |
| `mods.rs` | `.txt` mods (see `mods/README.md`) |
| `brightness.rs` | brightness of the built-in panel |
| `records/` | what the programs write down about the user: the only table of these files (`table.rs`, `texts.rs`), the choices of Settings > "Stored on this PC" (`store.rs`), clearing and forgetting (`files.rs`, `lines.rs`). A program asks `records::remember(id)` before it writes one; a new file of this kind gets a row in the table and in `CODE_SIGNING.md` |
| `backup/` | all settings in one file, for Settings > "Settings backup": the table of every setting (`table.rs`) and of what never travels and why (`never.rs`), what a value may be (`kinds.rs`), the file and its parser for untrusted input (`format.rs`), what differs (`plan.rs`), all-or-nothing writing (`disk.rs`), the copy for undo (`undo.rs`), the names of the groups (`topics.rs`) |
| `mem.rs`, `eco.rs`, `audio.rs`, `utf16.rs` | memory lists, efficiency mode, Core Audio (feature `audio`), UTF-16 rules |
| `dwrite/` | shared DirectWrite + Direct2D text rendering and measurement onto GDI DCs (`mod.rs`, `engine.rs`, `render.rs`, feature `dwrite`), with GDI fallback; `draw_runs` for many texts in one pass |

## A new setting needs a row

Whatever a program keeps on disk or in the registry is in one of two tables:

- `backup/table.rs` (`ROWS`): a setting, or something the user wrote. It gets an id that never changes, a topic, its place and the
  narrowest `Kind` that fits: the file it comes back from may be anybody's. A value that names a program, a folder or an address goes
  into a topic of class `Runs`, what the user wrote or marked into `Personal`. A new shared file also goes into `style::SHARED_FILES`.
- `backup/never.rs` (`NEVER`), with the reason: caches, histories, positions on this PC's displays, install state, keys, and anything
  that would give code trust on another PC.

A test fails for a `topbar-*.txt` file or a shared file that is in neither. Do not change what an id means: files with it are out there.
Raise `format::VERSION` only when an older WinRust would misread the file.

## Rules

- Keep modules free of window and program state: they are used by several exes.
- Logic with no Windows call stays pure and gets a test in the same file.
- A program reads its arguments with `launch::args()`: `std::env::args()` panics on a file name with half a surrogate pair.
- A new public module is added to `src/lib.rs`; a Cargo feature is used only when a dependency is heavy (`audio`, `dwrite`, `apps`, `radios`).
