# wintools

One exe (`wintools.exe`) that holds Notepad, Calculator, Registry Editor, Event Viewer, Device Manager, Disk Management, the media
player, the notification card, Paint, Keep awake, the environment and hosts editor, drive health and window tools; the first argument picks the tool (`wintools <notepad|calc|regedit|events|devices|disks|player|notify|paint|awake|env|health|windows> [args]`).
The installer also registers it (not Paint: Windows' own is a Store app) as the stand-in for the Windows programs through IFEO (`redirect.rs`; `mmc.exe` only for
eventvwr/devmgmt/diskmgmt.msc, the rest passes through).
Test with `scripts\check.ps1 -p wintools`.

Disk and registry tools change a real system: `disks/` formats and deletes partitions, `regedit/` and `regperm.rs` write the
registry. Do not run those paths to try a change; test pure logic only. Every registry delete is backed up to a `.reg` first: keep that.

| File under `src/` | What |
|---|---|
| `main.rs` | argument dispatch; tool order = icon resource ids in `app.rc` |
| `../gui/src/gui/` (crate `winrust-gui`, also used by rust-network, rust-apps, rust-startup, rust-color) | the Win32 wrappers every tool uses: window, controls (`controls.rs`), dialogs (`dialogs.rs`) |
| `../gui/src/theme/`, `anim.rs`, `draw.rs`, `look_order.rs` | painting in the style from `common::style` (`theme/mod.rs`, `theme/paint.rs`); motion; hand-painted surfaces; RichEdit look order |
| `notepad/`, `../gui/src/richedit.rs` | tabbed RichEdit editor (`mod.rs`, `actions.rs`, `codec.rs`, `conflict.rs`, `state.rs`, `tabs.rs`) and the declarations `windows-sys` lacks |
| `notepad/look.rs`, `gutter.rs`, `lines.rs`, `syntax/`, `tom.rs` | colours and line numbers: `syntax/langs.rs` is the table of formats, `look.rs` colours only what is seen, through the Text Object Model with Undo suspended (`EM_SETCHARFORMAT` for a part is refused in plain-text mode, "temporary" colours do nothing) |
| `notepad/multi/` | several cursors: `ranges.rs` and `words.rs` (pure with tests: merging, edits, moving, next occurrence; UTF-16, a line ends with `\r`), `mod.rs` (state per tab, one `EM_REPLACESEL` for all so one Undo), `keys.rs` (subclass of the text control; the control does Backspace, Enter and Tab on the key, not the character), `paint.rs` (the other carets, over `WM_PAINT`) |
| `notepad/find/` | the find and replace bar (`bar.rs`), what it looks for and writes (`engine.rs`, pure with tests; the `regex` crate, line ends as `\n`, places in UTF-16 units), searching a long text on a thread (`job.rs`) |
| `notepad/big/` | files over 50 MB: read from the disk as they are looked at (`rows.rs` index, `find.rs` search in bytes, `lines.rs` regular expressions line by line). `Doc::big` tabs have no text control: `save` must never write from them |
| `notepad/window_tests.rs` | the real window; `WINRUST_SHOTS=<folder>` keeps pictures of it |
| `calc/` | standard, scientific, programmer, converter (`mod.rs`, `eval.rs`, `num.rs`: whole numbers kept exact, `units.rs`, `ui.rs`), graph (`graph.rs` pure with tests: x in the same parser, gaps at poles; `graph_view.rs` its canvas) and dates (`dates.rs` pure, `date_view.rs`) |
| `regedit/`, `regsearch.rs`, `regperm.rs` | registry editor (`mod.rs`, `ops.rs`, `value.rs`, `multi.rs`), search, permissions |
| `events.rs` | event log viewer |
| `devices.rs`, `devices/menu.rs`, `disks/` | Device Manager and its right-click menu, Disk Management (`disks/mod.rs`, `disks/ops.rs`, the picture in `disks/map.rs`) |
| `player/` | audio and video through Media Foundation (MFPlay): `mod.rs`, `gdip.rs`, `icons.rs`, `layout.rs`, `media.rs`, `paint.rs`, `playlist.rs`, `state.rs`, `wndproc.rs` |
| `notify/` | `notify <title> <text> [--open <file or link>]` card and history (`mod.rs`, `centre.rs`, `history.rs`, `toast.rs`) |
| `paint/` | the picture editor. Pure, with tests: `canvas.rs` (pixels, areas, blending), `layer.rs` (one action: tiles as they were and how much of each pixel is covered; every tool draws through it), `brush.rs`, `shapes.rs`, `fill.rs`, `history.rs` (undo), `transform.rs`, `selection.rs`, `view.rs` (zoom, scrolling, rendering), `sizes.rs`, `dib.rs`, `tools.rs` (names, letters, icons). The window: `state.rs`, `input.rs` (mouse), `sheet.rs` (the picture's window), `bar.rs`, `options.rs`, `commands.rs`, `texts.rs`, `text.rs`, `files.rs` (WIC), `clipboard.rs`, `window_tests.rs` |
| `awake/` | `awake [minutes\|off]`: keeps the PC from sleeping. `plan.rs` (pure: command line, times, the download watch, the choices file), `hold.rs` (power request, what ends it), `single.rs` (one per session, WM_COPYDATA), `tray.rs`, `ui.rs`, `mod.rs`. Choices in `%APPDATA%\WinRust\awake.txt` |
| `env/` | `env`: environment variables and hosts. Pure with tests: `vars.rs`, `hosts.rs` (byte-for-byte lines, the debloat block is read only), `job.rs`. `store.rs` (registry, file), `apply.rs` (conflict checks; elevated copy `env --apply <file> <sha256>`), `backup.rs` (`%APPDATA%\WinRust\env-backups`), window: `mod.rs`, `view.rs`, `actions.rs`, `save.rs`, `editors.rs`, `paths.rs`, `modal.rs`. Never press Save on a real system to try a change: tests use keys and files of their own |
| `health/` | `health`: the physical drives and a speed test. Pure with tests: `smart.rs` (NVMe log, ATA sectors, descriptors), `verdict.rs`, `speed.rs`. `read.rs` asks the drives: READ ONLY, never add a command that writes or starts a self-test. `report.rs` words, `run.rs` + `test_ui.rs` the speed test (own temporary file, deleted with its handle) |
| `health/warn/` | `health --check` (the task `WinRust drive check`, made by the installer): `compare.rs` and `state.rs` (pure with tests: what is news, `drive-health.tsv`), `words.rs`, `task.rs` (reads and enables/disables the task, never makes it), `ui.rs` (the switch). Never switch the task on a real system to try a change |
| `winmgr/` | `windows [--background]`: always on top, see-through, window layouts; lives in the tray. Pure with tests: `rules.rs` (which windows may be touched), `opacity.rs`, `fit.rs`, `matching.rs`, `format.rs` (both files). `change.rs` (changes to other windows, marked on them and undone at the end), `frame.rs`, `layouts.rs`, `sys.rs`, `keys.rs`, `start.rs` (one per session, HKCU Run `WinRustWindows`), window: `mod.rs`, `ui.rs`, `view.rs`, `actions.rs`, `tray.rs`. Never try it on real windows from a test: tests make their own. Files: `%APPDATA%\WinRust\windows.txt`, `window-layouts.tsv` |
| `testing.rs` | `pump` and `shot` for tests that open a real window (pictures go to `WINRUST_SHOTS`) |
| `guard.rs` | after repeated crashes the Windows program opens instead (`common::fallback`) |
| `redirect.rs` | standing in for Windows programs (IFEO) |
