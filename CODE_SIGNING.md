# Code signing policy

**Status:** the releases of this repository are **not signed with a Windows code-signing certificate**, so Windows SmartScreen may warn about them. They are protected in two other ways:

- Updates install only when their manifest is signed with this repository's own update key and the file's SHA-256 matches. How the key is made and kept: [docs/releasing.md](docs/releasing.md).
- Releases are built by the [Release workflow](.github/workflows/release.yml), not on a personal PC, and carry a build attestation: `gh attestation verify WinRust.exe --repo eduardogott/WinRust` shows which commit a file was built from.

The original project, [HuhDept/WinRust](https://github.com/HuhDept/WinRust), signs its own releases with its own key; this repository's builds do not accept them as updates.

## Privacy

WinRust has no telemetry, analytics or accounts. It connects to the network only as follows:

| When | Where | What for |
|---|---|---|
| The installer window opens, or you check for updates | GitHub (this repository's releases) | to see whether a newer version exists |
| At boot and every hour, once a component is installed | GitHub (this repository's releases) | automatic updates, off with `WinRust.exe autoupdate off`. A build made without the update key never asks |
| Windows reports that there is no internet, while the WinRust bar runs | TCP connection to `1.1.1.1` or `8.8.8.8`, port 443, no data sent | to check the network icon against reality |
| You open the mod store or install a mod | GitHub (`raw.githubusercontent.com`) | the mod list and mod files |
| You use the app store | GitHub for the app list and block list; the download address given in the app's manifest | to show and install community apps |
| A mod that you installed asks for data | only the hosts named in the mod's `net:` permission | whatever the mod does |
| You set an upload address for screenshots | that address only | to upload your screenshot. Nothing is sent without it |
| You open the scan window of WinRust PDF | your local network only | to find scanners (mDNS) and to scan; "Search the whole network" asks every address of your network |
| You press "Updates..." in the uninstaller and agree | the sources configured in winget | to list and install updates of your apps |
| You turn on the weekly `winget upgrade` | the sources configured in winget | to update your apps |
| You press "Start" in the speed test of WinRust Network | Cloudflare (`speed.cloudflare.com`), HTTPS, no cookies or identifiers | to measure ping, download and upload speed (at most 1 GB each way) |
| You agree to install FFmpeg in WinRust Converter | winget, from the [Gyan.FFmpeg](https://www.gyan.dev/ffmpeg/builds/) package (GitHub); without winget only that page opens in your browser | the converter needs FFmpeg, which is not part of WinRust. FFmpeg itself is told to read local files only |

As with any web request, the servers above see your IP address. Their own privacy policies apply, for example [GitHub's](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

Community `.txt` mods run arbitrary commands and can use the network in any way. Read a mod before you install it.

### What stays on your PC

WinRust programs write down some of what you do, to put frequent things first, reopen what was open or undo a change. These files stay on the PC. **Settings > Stored on this PC** (`rust-settings.exe stored`) shows each of them with its size and age. There you can look at a file, clear it, switch most of them off, or have them forgotten after 1, 7, 30 or 90 days.

| What | Written by | File |
|---|---|---|
| App launch counts | topbar, rs-launcher | `%APPDATA%\topbar-usage.txt` |
| Recently used apps and when | topbar | `%APPDATA%\topbar-recent.txt` |
| Apps seen on the dock | topbar | `%ProgramData%\WinRust\dock-seen.txt` |
| Screenshots opened in the editor, when saving to a file is off | topbar | `%TEMP%\Screenshot *.png` |
| The last 30 files opened from search | rs-launcher | `%LOCALAPPDATA%\WinRust\search-history.tsv` |
| Win+R commands | rs-launcher | `%LOCALAPPDATA%\WinRust\run-history.txt` |
| Paths of the files a `text:` search read and a fingerprint of their letters (not the text) | rs-launcher, rs, rust-explorer | `%LOCALAPPDATA%\rs-search\content.bin` |
| Registry entries that the full delete in search removed, to restore them | rs-launcher | `%LOCALAPPDATA%\rs-search\registry-backups\*.reg` |
| Visited folders, their view and sort order | rust-explorer | `%APPDATA%\rust-explorer\folders.txt` |
| Tags on files: the tags and the paths of the tagged files, with a backup copy | rust-explorer | `%APPDATA%\WinRust\rust-explorer-tags.txt` (and `.bak`; the tags are also kept in an NTFS stream of each file) |
| Files opened from archives | rust-explorer | `%TEMP%\WinRust-zip` |
| Automatic copies of the desktop's icon layout, with the names of the icons | rust-explorer | `%LOCALAPPDATA%\WinRust\IconLayouts` (not the layouts you saved) |
| System load and the busiest program once a minute, for 7 days | rtaskmgr | `%APPDATA%\rtaskmgr\history.csv` |
| Error counts and wear of each drive as last read, with a hash instead of the serial number, only while the drive warning is installed | wintools | `%LOCALAPPDATA%\WinRust\drive-health.tsv` |
| The last 1000 notifications of WinRust programs | wintools | `%LOCALAPPDATA%\WinRust\notifications.tsv` |
| Saved window layouts: each window's program, title and place (only what you save) | wintools | `%APPDATA%\WinRust\window-layouts.tsv` |
| The last 30 colours picked or copied | rust-color | `%APPDATA%\WinRust\colors.txt` |
| Notepad's open tabs, with text that was never saved | wintools | `%LOCALAPPDATA%\WinRust\notepad-session` |
| Names and sizes of the folders of 10 MB and more, once a day when you scan a drive, for 5 weeks | wiztree | `%LOCALAPPDATA%\WinRust\disk\sizes-*.tsv` |
| Registry keys as they were before a delete in the registry editor | wintools | `%LOCALAPPDATA%\WinRust\regedit-backups` |
| Registry keys and tasks that a removed program left behind, as they were before you removed them | rust-apps | `%LOCALAPPDATA%\WinRust\uninstaller-backup` |
| WinRust settings as they were before a restore, with reminders and pins, to undo it | rust-settings | `%LOCALAPPDATA%\WinRust\settings-backup` |
| What was in the startup list, to tell when something new is added | rust-startup | `%LOCALAPPDATA%\WinRust\startup-seen.txt` |
| Paths of programs and how much data each moved per day, for 13 months (counted only while WinRust Network runs) | rust-network | `%LOCALAPPDATA%\WinRust\network-usage.tsv` |
| Paths of programs that have been online, only if "tell me when a program goes online for the first time" is on | rust-network | `%LOCALAPPDATA%\WinRust\network-seen.txt` |
| The last 50 speed test results: time, numbers and the network card's name, never an address | rust-network | `%LOCALAPPDATA%\WinRust\network-speed.tsv` |
| Copies of startup entries that were deleted, to put them back | rust-startup | `%LOCALAPPDATA%\WinRust\startup-backup` |
| What mods save (encrypted for mods that may read the clipboard or searches) and their logs. Removing a mod deletes both | rs-launcher | `%APPDATA%\WinRust\mods\data`, `%APPDATA%\WinRust\mods\logs` |
| Which replacement program crashed and when, for the last day, to open the Windows one instead | wintools, rtaskmgr, rust-explorer | `%LOCALAPPDATA%\WinRust\fallback.txt` |
| The converter's last options and folders, and your own choices | rust-convert | `%APPDATA%\WinRust\convert.txt`, `convert-presets.txt` |
| Crash reports | all programs | `%LOCALAPPDATA%\WinRust\*-crash.log`, `%APPDATA%\rtaskmgr\crash.log` |
| Logs of the shell and of the bar's pinned programs | rs-shell, reshell, topbar | `%LOCALAPPDATA%\rs-shell\log.txt`, `%LOCALAPPDATA%\reshell\log.txt`, `%APPDATA%\topbar-taskband\pins.log` |
| What the last disk cleanup deleted | rs-du | `%LOCALAPPDATA%\rs-du\clean-log.txt`, `clean-log.1.txt` |

"Clear everything" leaves Notepad's tabs and the data of mods alone, because they may be the only copy: each has its own button, with a warning. Settings, pins, reminders and layouts you saved are not on this page.

The search service (`rs`) also keeps an index of the names of all files on your drives (names and folders, not contents) in the profile of the Windows system account (`%SystemRoot%\System32\config\systemprofile\AppData\Local\rs-search\index-*.bin`). It follows the disk, and only administrators can read it. Uninstalling search stops the service and deletes the index.

The disk cleaner (`rs-du`) moves some of what it cleans to a quarantine, `.rs-du-quarantine` in the root of each cleaned drive, for 7 days unless you choose another number. Only administrators can open it. Its list of where each file came from is next to `rs-du.exe`. Bring files back or delete them with `u` in the cleaner or with `rs-du --undo`.

## System changes and removal

What each component changes in Windows is listed in the [README](README.md#what-gets-installed). Components can be removed in the installer or with `WinRust.exe uninstall <name>`. The exception is **purge**, which removes bundled Windows apps and cannot be undone.
