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

**Inside files:** choose **Search inside files** (the last row, or Ctrl+F) or type `text:invoice`. It reads text and code, Word,
Excel, PowerPoint, OpenDocument, RTF, e-mail, e-books and PDFs with real text (not scans), and shows the line it found. The first
search of a folder takes longest; later ones only read what changed. The same `text:` works in the file manager's search box.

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
- **QR codes** on the screen are found as soon as the overlay is open; nothing has to be saved. The card shows what is in the code:
  `Q` copies it (of a Wi-Fi code the password), `O` opens a web address, Tab goes to the next code. Nothing opens by itself.
- **Scrolling capture:** select the part that scrolls and press `S`. It stops at the end of the page by itself; **Edit** opens the
  whole picture in the editor.
- **GIF:** the button on the notice after a recording, or bar settings, **Screenshots**, for any MP4.

## File manager

- **Rename several files:** select them and press F2.
- **Checksums:** **Checksums…** in the right-click menu of files or folders shows SHA-256, SHA-1, MD5, SHA-512 and CRC32.
  Paste the value from a download page to see at once whether it matches. **Save as…** writes a `.sha256` (or `.md5`,
  `.sfv`…) file; **Verify checksums** in the menu of such a file says which files are OK, changed or missing.
- **Secure delete:** right-click, **Secure delete**, **Overwrite and delete permanently…**. It says what it will do and No
  is the default. Overwriting cannot promise anything on an SSD or where snapshots, OneDrive or backups exist: full disk
  encryption is what protects. Hard-linked, compressed, encrypted, cloud, network, read-only and system files are left
  alone, with the reason.
- **Split view:** Ctrl+Shift+D. Tab or F6 switches sides, Ctrl+F5 copies and Ctrl+F6 moves the selection to the other side.
- **ZIP with a password:** the archive asks when it is opened; **Compress with password…** makes one (AES-256). Names of files
  inside a ZIP stay readable without the password: the format does not hide them. A 7z made there can hide them too.
- **7z and TAR** (also `.tar.gz`, `.tar.xz` and the like) open like folders, to look inside and take files out. A 7z with a
  password asks for it.
- **Compare and synchronize folders:** Ctrl+Shift+K with two folders selected or in split view, or the menu of a folder. Each
  difference shows what will be done to it: mirror one side, update both, or choose row by row (Space changes the action).
  A click on a column header sorts. Nothing happens before a summary and your yes. Replaced and deleted files go to the Recycle Bin; on drives without one, such
  as network drives, the question says that they are gone for good.
- **Tags:** Ctrl+Shift+E, or **Tags…** in the menu, puts words on files. They show beside the name (as coloured dots in the icon views), `tag:work` finds them, and
  the left pane lists them all. On NTFS drives they are kept inside the file and move with it; its date does not change.
- Files opened straight from an archive are copied to `%TEMP%\WinRust-zip` first, unencrypted, and removed after a day.

## Photo viewer

GIF, animated WebP and TIFF pages play or turn: P or Space pauses, Ctrl+Page Up / Page Down turns pages. Ctrl+C copies the
picture. `I` or Alt+Enter shows the details, Ctrl+Shift+C copies them.

- **Edit:** `X` crops, Ctrl+R resizes, Ctrl+S saves, also in another format, Ctrl+Z undoes. A replaced original goes to the
  Recycle Bin. The video inside a "motion photo" is not kept in the new file; replacing such a photo asks first.
- **Remove location data:** in the right-click menu and the details panel, as a cleaned copy or in the file itself. For JPEG,
  PNG, TIFF, WebP, GIF, HEIC and AVIF. What camera makers write in their own notes is not looked at.
- **Side by side:** `C` shows two pictures with the same zoom. Tab changes the side, the arrows step through it, `S` swaps
  them, Del deletes the chosen one.

## Notepad

- **View > Word wrap** (Alt+Z), **Line numbers** and **Syntax colours** are switches and stay as you leave them. A click on a
  number selects its line.
- **Colours** come with the file's name: JSON, XML and HTML, INI, TOML, YAML, Markdown, patches, PowerShell, batch, shell,
  Rust, C and C++, C#, Java, JavaScript, Go, Python, Ruby, PHP, Lua, SQL and CSS. Texts over 2 million characters and lines
  over 20,000 stay plain. Colours are never printed, copied or saved.
- **Ctrl+G** goes to a line. Lines are counted as the file has them, however the window breaks them.
- **Find and replace** (Ctrl+F, Ctrl+H) sit in a bar under the menus: match case (Alt+C), whole word (Alt+W) and regular
  expressions (Alt+R), with `$1` or `${name}` in the replacement. **Replace all** is one step for Ctrl+Z.
- **Several cursors:** Ctrl+D takes the next place of the same word, Ctrl+Shift+L all of them, Alt+click and Ctrl+Alt+Up / Down
  add a cursor. Copying and pasting go line by line to each; Esc leaves one.
- **Files over 50 MB** open at once, whatever their size, for reading: search, go to a line, select and copy (64 MB at a
  time). They are read from the disk as you scroll and cannot be changed there.

## Paint

**WinRust Paint** in Start (with the small tools), or `wintools paint picture.png`. It does not replace the Paint of Windows.

- **Tools:** pencil, brush, eraser, fill, text, lines, arrows and shapes; point at one and the status line names it and its key. The right
  mouse button uses the second colour, Shift keeps lines straight and sides equal, Alt picks a colour from the picture.
- **Selection:** drag to move it, with Ctrl to copy it; Esc puts it down. A pasted picture and new text can be moved the same way.
- **Sizes** are typed: `800 x 600`, `800 x` (the height follows) or `50%`. Files are saved as PNG, JPEG or BMP.

## PDF and scanner

`plugin-launcher install rust-pdf`, then **WinRust PDF** in Start or **Open with** on a PDF.

- **Reading:** search, contents, night mode; only the pages you look at are kept in memory.
- **Changing:** sort, turn, join, split and remove pages, mark, write and draw on them, passwords. **Black-out** really removes
  what is under it: such a page is saved as a picture.
- **Scanning:** finds network scanners (eSCL, AirScan) and those Windows knows, makes pages straight and leaves out empty ones, and
  can make the text searchable with the text recognition of Windows.

## Notes and Markdown

`plugin-launcher install rust-notes`.

- **WinRust Notes:** notebooks, sections and pages on the left, one page beside them. Pages save themselves and take their name from
  the first line. Paste pictures, drag pages to other sections, Ctrl+Shift+F searches all of them. Pages are plain `.md` files in
  `Documents\WinRust Notes`; another folder, such as a synchronized one, can be chosen in the menu.
- **WinRust Markdown:** one file in a window. Headings, lists, tasks, tables, links and pictures look finished while you write; the
  signs show only where the caret is. Ctrl+/ shows the source, Ctrl+\ the headings; it saves as HTML, too.
- Not there yet: printing, colours inside code blocks, sync of its own.

## Converter

**WinRust Converter** in the Start menu: video, sound and pictures into other formats. It uses FFmpeg, which is not part of
WinRust. The first time it offers to install it through winget (about 200 MB), or you choose an `ffmpeg.exe` you have.

- Drop files or folders into the window, pick a **Ready choice** (for example "To send: at most 10 MB"), press **Convert**.
- The tabs below hold every option: format, codec, quality or a wanted file size, size and turning, cutting, sound, subtitles,
  GIF, frames as pictures, own FFmpeg arguments. What makes no difference for your choice is grey.
- With files selected, the options change only for those. **Save...** keeps your own choice.
- **Join into one** puts several videos or sounds one after another.
- **Command** shows what FFmpeg is told; **Copy** takes it along.
- Your files are never changed, and nothing is overwritten: a second result gets "(2)".
- **Done by** can use the graphics card, if a short try shows that it works.

## Manual

**WinRust Manual**, on the desktop and in the Start menu. The first page starts every WinRust program (what is not installed is
grey), the others explain the bar, Start, search, screenshots, the file manager, shortcuts, updates and how to undo things.

## Window tools

`wintools windows`, **WinRust Window Tools** in the Start menu. It waits in the tray.

- **Always on top:** Win+Ctrl+T for the active window, or pick one in the list. A thin frame marks it (can be switched off).
- **See-through:** Win+Ctrl+PageDown makes the active window more see-through, Win+Ctrl+PageUp less; or use the slider
  (30 to 100 %).
- **Window layouts:** **Save layout** remembers where the open windows are, **Restore** puts them back, also from the tray.
  Programs that are not open are started only if you tick that box; they start without files or arguments. Windows on other
  virtual desktops are not included. A shortcut for the last layout can be set in **WinRust Shortcuts**.

Quitting it (tray menu) takes the frames away and puts every window back as it was: not on top, not see-through. Windows that
run as administrator cannot be changed.

## Keep awake, hosts and variables, drive health, calculator

All are in Start with the small tools.

- **Keep awake** (`wintools awake [minutes|off]`): the PC does not sleep, for a time, while a program runs or while the
  network is busy; it lives in the tray.
- **Environment and hosts** (`wintools env`): variables of the user and the system, PATH as a list, and the hosts file
  as a table. Nothing is written until **Save**; the state before is kept for **Restore…**. System parts ask for
  administrator rights.
- **Drive health** (`wintools health`): what each drive reports about itself, in plain words, and a speed test with a
  temporary file. It only reads; some drives need the shield button, and USB adapters often tell nothing.
  **Warn me when a drive gets worse** looks once a day and shows a notification only when something changed.
- **Calculator:** **Ctrl+5** draws graphs of up to four functions of x, **Ctrl+6** counts between dates.

## Disk tools

- **WinRust Disk:** Del moves a file or folder to the Recycle Bin, `T` shows what types of files fill the disk.
- **Duplicates:** `D` in WinRust Disk, or `rs-du --dup D:\Photos`. One copy of each always stays, and every other one is compared with
  it byte by byte right before it goes to the Recycle Bin.
- **What grew:** `G` in WinRust Disk, or `rs-du --grew`. It compares with an earlier day, so there is something to see from the
  second day you scan the drive on. Folders of 10 MB and more are noted once a day and kept for 5 weeks.
- **rs-du:** what the cleaner takes from your own files waits 7 days in a quarantine. `u` in the cleaner or `rs-du --undo`
  brings it back; `rs-du --keep-days 30` changes the time.

## Task Manager

- **Last hour** (Performance page, or press H): CPU, memory, disk, network and GPU over the last 60 minutes. Point at or
  click any moment to see which programs were busiest then. Kept in memory only, so it covers the time Task Manager has been
  running (window or tray).

## Four new tools

Install them from the WinRust window, or `plugin-launcher install rust-network rust-apps rust-startup rust-color`. They are in
Start.

- **WinRust Network:** which programs connect where, and how much they send and receive. **Block** adds a Windows Firewall rule
  for the program (Windows asks for an administrator); unblock takes it away, and so does removing the tool.
  **Data use** shows today, this month and last month, kept 13 months on this PC: the whole PC always, per program while the window
  runs as administrator; only what goes through while WinRust Network runs. Optional (off): a note when a program goes online
  for the first time, with **Show** and **Block**; a small background process looks every 5 seconds, so very short connections
  can slip by.
- **WinRust Network, Speed test…** (Ctrl+T): ping, download and upload against Cloudflare's servers. Nothing is sent before you
  press **Start**; it says how much data it uses. The last results stay on the PC.
- **WinRust Uninstaller, Updates:** lists what winget can update and installs the ticked ones one after another. Needs
  winget ("App Installer"); goes on the network only when you open it and agree.
- **WinRust Uninstaller:** double-click a program to run its own uninstaller. Then it lists what was left. What surely belongs
  to the program is ticked; look at the rest yourself. Files go to the Recycle Bin, registry keys and tasks are saved first in
  `%LOCALAPPDATA%\WinRust\uninstaller-backup`.
- **WinRust Startup:** everything that starts with Windows. Turn entries off and on, or delete them (a copy is kept in
  `%LOCALAPPDATA%\WinRust\startup-backup`). **Tell me about new entries** is off until you switch it on.
- **WinRust Color Picker:** takes a colour from anywhere on the screen, with a magnifier, and copies it in the format you
  choose. Win+Shift+C works while it is running.

## All settings in one file

**Settings**, **Settings backup** saves the settings of all WinRust programs to one file and brings them back here or on another
PC. You see what would change and tick what you want. Links to programs start unticked, because they can start something.
**Undo** puts the old settings back. Not in the file: programs pinned to the bar, settings of mods, logs and tags on files.

## When an update misbehaves

**Go back to v…** in **Settings**, **WinRust Updates** (also in the installer window, in WinRust Updater, and as
`plugin-launcher previous --yes`) brings back the programs as they were before the last update and restarts them. Your settings
stay. The version you left is not installed again until you update by hand or a newer one is out.

## When a tool crashes

If one of the programs that stand in for Windows' own (Notepad, Calculator, Task Manager and so on) crashes three times within a
day, the Windows one opens in its place, with your file. A message says so; after a day, or after an update, ours is tried again.

## Restore Windows

**Restore Windows** in the installer window (or `plugin-launcher restore --yes` as administrator) removes every component, puts
back what was changed, then looks through Windows for anything left and clears it. It lists what it could not put back. Apps
removed with `purge` do not come back: get them from the Microsoft Store.

## Stored on this PC

**Settings**, **Stored on this PC** lists what WinRust writes down about you: launches, searches, visited folders, logs. Each
row can be looked at, cleared, switched off, or forgotten after 1, 7, 30 or 90 days. The files are listed in
[CODE_SIGNING.md](../CODE_SIGNING.md).
