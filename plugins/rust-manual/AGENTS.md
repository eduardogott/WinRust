# rust-manual (WinRust Manual)

One window: the launcher of every WinRust program, and a manual for the parts without a window of their own. The installer puts its icon on
the desktop of all users with the first install only (`src/install/tools/apps.rs`): an icon somebody deleted does not come back.

| File | What |
|---|---|
| `texts/*.txt` | everything the window says, a file per language, all with the same keys and lines (a test compares them); the format is in `src/texts.rs` |
| `src/texts.rs`, `src/page.rs` | reading the texts; where tiles stand, arrow keys, scrolling (pure, tested) |
| `src/apps.rs` | the table of programs: path, arguments, icon number; which topic belongs to which component |
| `src/wnd.rs`, `src/paint.rs` | state, mouse, keys; drawing, which also notes what can be clicked |

- A new program needs a row in `APPS` and an `@id | name | what it does` line in every text file.
- Key combinations are written `{topbar.snip}` (ids of `common/src/shortcuts/catalog.rs`): the page shows what is set on this PC. Smooth's keys are its own
  and are written out.
- Describe only what exists: check the program before you change its page.
