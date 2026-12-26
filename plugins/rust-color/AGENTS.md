# rust-color

Colour picker: a magnifier over a still picture of all monitors, the colour in the common formats, shades, WCAG contrast, the last
30 colours. `--pick` picks at once without a window; `--background` only waits for the hotkey (`color.pick`, default Win+Shift+C).

One process per user session (mutex `Local\WinRustColor`); a second start posts to the first. The process stays without a window only
when "keep running" is on: HKCU Run value `WinRustColor`, which the installer deletes on uninstall (keep that exact name).
History: `%APPDATA%\WinRust\colors.txt` (also a row in `common/src/records`); choices: `%APPDATA%\WinRust\color-picker.txt`.

Test with `scripts\check.ps1 -p rust-color`. On a real system do not turn on "keep running" (it writes the Run value), and remember
that picking takes over the whole screen and replaces the clipboard.

| File under `src/` | What |
|---|---|
| `main.rs` | arguments, single instance, message loop |
| `app.rs` | state and what the user's actions do (set, copy, pick, stay) |
| `colour/` | pure colour maths: conversions (`mod.rs`), `format.rs`, `parse.rs`, `names.rs` (CSS), `contrast.rs`, `shades.rs` |
| `pick/` | picking: `frame.rs` (screen capture), `lens.rs` (magnifier geometry and pixels, no Windows calls), `paint.rs`, `mod.rs` (window, input) |
| `wnd/` | main window (`mod.rs`), controls and texts (`controls.rs`), filling and placing them (`show.rs`) |
| `layout.rs`, `paint.rs`, `swatches.rs`, `menu.rs`, `toast.rs` | rectangles; hand-painted parts; shade and history cells; context menus; the "Copied" note |
| `store/` | history and settings files, written by a worker thread |
| `resident.rs` | hotkey registration and the Run value |
| `clipboard.rs` | text to the clipboard |

The capture is what GDI gives: SDR values on HDR monitors, black where a program forbids capture, colours before Night light.
