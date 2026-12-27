# rust-pdf: PDF reader, editor and scanner

`rust-pdf.exe [file.pdf]`, `rust-pdf.exe --scan`. Own Cargo project (`panic = "unwind"`, Rust 1.92, let-chains allowed): a damaged
PDF makes the reading library panic, and that must cost one page, not the window. Every call into the libraries goes through `guarded`.

| Part | What |
|---|---|
| `core/` (`pdf-core`) | everything that needs no window, tested on any system (`cargo test` there): reading and drawing (`file`, `draw`), text and search (`text`, `find`), links and contents (`links`), marks (`mark`), writing (`write`), network scanners and what their pages need (`scan`) |
| `core/src/desk/` | the open document: pages, order, marks, undo (`doc`), where pages lie (`place`), which pictures are kept (`pictures`), selection and search (`reading`) |
| `core/src/worker.rs` | the thread that draws and reads; an answer carries the marks it was drawn with, so an old picture is never shown for a new state |
| `src/` | the window. `state.rs` holds `App` (use `with`, never keep a borrow over a call that sends messages), `sheet.rs` the pages, `busy.rs` the one long job at a time |
| `src/scanner/` | the scan window: `net.rs` eSCL over WinHTTP, `local.rs` scanners with a driver (WinRT, address prefix `wia:`) |

- **Black-out removes.** A page with black-out is written as a picture without its text, never as a rectangle over it. Keep the tests
  that read the saved file back.
- Saving writes a new file beside the old one and swaps them (`write::replace`); the file is not left half written.
- A scanner's answers come from the network: sizes are limited, addresses it names must be its own (`scan`), nothing is asked of
  addresses outside the local network unless typed.
- Choices are in `%APPDATA%\WinRust\pdf.txt` (`options.rs`); a new line that does not belong to one device goes into `common/src/backup/table.rs`.
- Text recognition is Windows' own (`ocr.rs`); it puts invisible words over the picture.
