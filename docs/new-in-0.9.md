# New in v0.9.0: how to use it

None of this has run on a real Windows PC yet: it was built and tested from Linux, partly under Wine. If something is off,
start with the small things here before relying on them.

## Search (Alt+Space)

| Type | Finds |
|---|---|
| `report size:>10mb` | by size: `>`, `<`, `>=`, `<=`, or a range `1mb..5mb` |
| `modified:week`, `modified:>7d` | by the date of the last change |
| `folder:downloads` | only inside folders with that name |
| `ext:pdf` | by file extension |
| `type:image` | images, video, audio, documents, archives, programs, folders |
| `"two words"`, `-draft`, `-ext:tmp` | the exact words; without a word or a filter |
| `5 kg to lb`, `20 c to f`, `3 gb to mb` | a converted value: Enter copies it |

The keys also work in the language of the interface (`tamanho:`, `размер:`, `größe:`...).

**Clipboard history** is in the mod store (type `mods`). What it remembers is encrypted for your Windows account, it skips
what password managers copy, and removing the mod deletes its data.

## Taskbar and calendar

- **Microphone and camera:** an icon appears on the bar while a program uses either one; its tooltip names the program.
  Click the microphone to mute it. Win+Shift+K does the same from anywhere.
- **Volume of each program:** the button next to the volume slider in the quick settings.
- **Repeating reminders:** the repeat button beside the text field in the calendar, or on a reminder that is there already.
- **Calendar files:** bar settings, **Date and time**, **Calendar files (.ics)**. More in [calendar-files.md](calendar-files.md).

## Screenshots and recordings

- **Delay:** press `D` in the overlay and pick 3, 5 or 10 seconds, for menus that close when you press a key.
- **Label** and **Steps** in the toolbar of a selection: type text on the picture, or number the clicks 1, 2, 3...
- **GIF:** the button on the notice after a recording, or bar settings, **Screenshots**, for any MP4.

## File manager

- **Rename several files:** select them and press F2.
- **Split view:** Ctrl+Shift+D. Tab or F6 switches sides, Ctrl+F5 copies and Ctrl+F6 moves the selection to the other side.
- **ZIP with a password:** the archive asks when it is opened; **Compress with password…** makes one (AES-256). Names of files
  inside a ZIP stay readable without the password: the format does not hide them.
- **7z and TAR** (also `.tar.gz`, `.tar.xz` and the like) open like folders, to look inside and take files out. A 7z with a
  password still opens in the default program.
- Files opened straight from an archive are copied to `%TEMP%\WinRust-zip` first, unencrypted, and removed after a day.

## Photo viewer

GIF, animated WebP and TIFF pages play or turn: P or Space pauses, Ctrl+Page Up / Page Down turns pages. Ctrl+C copies the
picture. `I` or Alt+Enter shows the details, Ctrl+Shift+C copies them.

## Disk tools

- **WinRust Disk:** Del moves a file or folder to the Recycle Bin, `T` shows what types of files fill the disk.
- **rs-du:** what the cleaner takes from your own files waits 7 days in a quarantine. `u` in the cleaner or `rs-du --undo`
  brings it back; `rs-du --keep-days 30` changes the time.

## When an update misbehaves

**Go back to v…** in **Settings**, **WinRust Updates** (also in the installer window, in WinRust Updater, and as
`plugin-launcher previous --yes`) brings back the programs as they were before the last update and restarts them. Your settings
stay. The version you left is not installed again until you update by hand or a newer one is out.

## Stored on this PC

**Settings**, **Stored on this PC** lists what WinRust writes down about you: launches, searches, visited folders, logs. Each
row can be looked at, cleared, switched off, or forgotten after 1, 7, 30 or 90 days. The files are listed in
[CODE_SIGNING.md](../CODE_SIGNING.md).
