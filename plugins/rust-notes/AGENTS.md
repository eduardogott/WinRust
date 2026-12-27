# rust-notes: notebooks and a Markdown editor

`rust-notes.exe`: the window with the notebooks. `rust-notes.exe <file.md>`, `rust-notes.exe --markdown`: one Markdown file in a window of its
own ("WinRust Markdown"). A page of a notebook is a plain `.md` file, a section and a notebook are folders.

| Part | What |
|---|---|
| `core/` (`notes-core`) | everything that needs no window, tested on any system: which kind each line is (`lines/`), marks within a line (`inline`), which letters are shown (`shown`), tables, the text with caret, undo and all its commands (`doc/`), finding (`find`), links (`links`), HTML (`html`), notebooks on the disk (`store/`) |
| `src/edit/` | the page: `gfx.rs` DirectWrite and Direct2D, `rows.rs` how a line looks, `view.rs` what is seen, `paint.rs`, `mouse.rs`, `keys.rs` (the table of shortcuts) |
| `src/book/` | the pane on the left: `tree.rs`, `drag.rs`, `search.rs`; `mod.rs` making, naming, moving, deleting |
| `src/files.rs`, `rescue.rs` | opening, saving, what another program changed, the copy for the time after a crash |
| `src/state.rs` | `App`: use `with`, never keep a borrow over a call that sends messages; `edit` for every change of the text |
| `src/names.rs` | commands with their names, keys and menus; `commands.rs` does them |

- **The text is the file.** The editor shows Markdown, it never rewrites what was not touched; line ends, BOM and the last line break stay
  (`store/file.rs`). A command changes only the lines it is about.
- Marks (`**`, `#`) are hidden except in the part the caret is in. A place in the text and a place on the screen are different: go through `Shown`.
- Saving looks whether the file is still the one that was read. In a notebook a conflict keeps both pages, with a file it asks.
- Pictures are opened only from this PC's drives, never from a network address or the web: a page from somebody else must not call home.
  Links open with Ctrl+click; programs are never started by a link.
- The typing path must stay fast with files of a few MB: no work over the whole text in `paint` or `keys`.
- Not done: printing, colours within code blocks, screen readers.
- Wine lacks DirectWrite's hit tests: there the caret and the mouse do not work; look at those on Windows.
