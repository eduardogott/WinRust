# rust-convert (WinRust Converter)

A window for FFmpeg, which is not part of WinRust: it is found on the PC or installed with winget after the user agreed.

`core/` (`convert-core`) has no Windows calls and is tested on any system: `cargo test -p convert-core` runs a real FFmpeg from the PATH on small
files it makes (`tests/real.rs`: every codec in every container, every preset, all filters at once). Change nothing there without running it.

| File | What |
|---|---|
| `core/src/opts.rs` | the table of all options (`FIELDS`) and `Opts`, which keeps only what differs from the default |
| `core/src/shown.rs` | which options matter for the current choice (the form greys the rest) and which codecs a format can hold |
| `core/src/args.rs` | `plan`: options to command lines, one or two passes; `join.rs` several files into one; `extras.rs` subtitles, title, own arguments |
| `core/src/{filters,video,audio,image}.rs` | the filter graph (sizes are worked out here), encoders and their settings |
| `core/src/{probe,caps,progress,names,time,presets}.rs` | reading ffprobe, `-encoders`, `-progress`; free names; the ready choices |
| `src/tools.rs`, `src/install.rs` | finding and running FFmpeg, trying the graphics card's encoders; winget |
| `src/work.rs` | the queue on its own thread: writes to `<name>.unfinished.<ext>`, renames at the end, deletes it after a stop or a failure |
| `src/keep.rs` | `%APPDATA%\WinRust\convert.txt` (folders, last options), `convert-presets.txt` (own choices) |
| `src/ui/` | the window; `form.rs` makes the controls of a page out of `FIELDS` |
| `texts/*.txt` | all texts, a file per language with the same keys (tests compare them) |

- A new option: a row in `FIELDS`, its use in `args.rs` or a helper, a line in `shown.rs` if it does not always matter, and its texts (`key`, `key?`, `key.value`).
- Nothing that exists is overwritten, and the source is never touched.
- `args::LOCAL` stays before every input: a "video" can be a playlist with addresses in it.
