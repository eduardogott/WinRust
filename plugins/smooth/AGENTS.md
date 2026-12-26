# smooth

[Smooth](https://github.com/fursonek/smooth) 0.6.0 (commit `f8599a8`, GPL-3.0) by its contributors, with WinRust's parts in it. An own Cargo
project: Rust 1.90, `panic = "unwind"`, and here `cargo fmt` **is** used. `film/` and `.github/` of the original were left out. `CONTRIBUTING.md` and
`docs/` are the original's and describe how it is built.

Do not start it unless asked: it hides the taskbar. `smooth --try` leaves the taskbar alone, `smooth --restore` brings it back.

## What differs from the original

Keep this list true, and the changes small: it is what has to be carried over to a newer Smooth.

| What | Where |
|---|---|
| Files are found by rust-search (all NTFS disks), the Windows index only when that has nothing | `platform/src/files.rs`, `files` in `shell/src/jobs.rs` |
| The clipboard list and its pictures are encrypted (DPAPI, this Windows account). Other programs get a copy the moment something is dragged out or opened; it goes at start, at exit and with the item | `platform/src/sealed.rs`, `shell/src/vault.rs`, `image::png` |
| Win+Shift+S, Win+Shift+R and Print Screen open `rust-snip.exe` when it lies next to `smooth.exe`; setting `general.snip_keys` | `platform/src/snip.rs`, `keys.rs`, `snipped` in `shell/src/clips.rs`; the other end is `plugins/topbar/src/clip/alone.rs` |
| No own updates: a release of the original would replace this program | `BY_ITSELF` in `core/src/release.rs` |
| `smooth --leave`: undo what was written outside its folder, without questions, for WinRust's uninstaller | `shell/src/install.rs` |

`winrust-common` is the one crate taken from outside this folder. A new text needs a line in all 15 files of `core/src/lang` (a test asks for it).

## Take over a newer Smooth

`git diff` the original's `f8599a8` with the new commit, apply that here with `git apply --directory=plugins/smooth --3way`, then change the commit above.
