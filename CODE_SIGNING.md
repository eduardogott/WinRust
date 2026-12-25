# Code signing policy

**Status:** WinRust releases are **not code-signed yet**, so Windows SmartScreen may warn about them. We intend to apply to the SignPath Foundation. If accepted, this applies to signed releases:

> Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)

## Team

| Role | Who |
|---|---|
| Committers (write access) | [Lemxy](https://github.com/Lemxy), [Gh0st2222](https://github.com/Gh0st2222), [theguy000](https://github.com/theguy000), [ValkyrieOS](https://github.com/ValkyrieOS) |
| Reviewers (changes from non-committers) | the committers above |
| Approvers (each signing request) | [Lemxy](https://github.com/Lemxy) |

## Privacy

WinRust has no telemetry, analytics or accounts. It connects to the network only as follows:

| When | Where | What for |
|---|---|---|
| The installer window opens, or you check for updates | GitHub (this repository's releases) | to see whether a newer version exists |
| At boot and daily, once a component is installed | GitHub (this repository's releases) | automatic updates. Turn off with `WinRust.exe autoupdate off` |
| Windows reports that there is no internet, while the WinRust bar runs | TCP connection to `1.1.1.1` or `8.8.8.8`, port 443, no data sent | to check the network icon against reality |
| You open the mod store or install a mod | GitHub (`raw.githubusercontent.com`) | the mod list and mod files |
| You use the app store | GitHub for the app list and block list; the download address given in the app's manifest | to show and install community apps |
| A mod that you installed asks for data | only the hosts named in the mod's `net:` permission | whatever the mod does |
| You set an upload address for screenshots | that address only | to upload your screenshot. Nothing is sent without it |
| You turn on the weekly `winget upgrade` | the sources configured in winget | to update your apps |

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
| Paths of the files a `text:` search read and a fingerprint of their letters (not the text) | rs-launcher, rs | `%LOCALAPPDATA%\rs-search\content.bin` |
| Registry entries that the full delete in search removed, to restore them | rs-launcher | `%LOCALAPPDATA%\rs-search\registry-backups\*.reg` |
| Visited folders, their view and sort order | rust-explorer | `%APPDATA%\rust-explorer\folders.txt` |
| Files opened from archives | rust-explorer | `%TEMP%\WinRust-zip` |
| Automatic copies of the desktop's icon layout, with the names of the icons | rust-explorer | `%LOCALAPPDATA%\WinRust\IconLayouts` (not the layouts you saved) |
| System load and the busiest program once a minute, for 7 days | rtaskmgr | `%APPDATA%\rtaskmgr\history.csv` |
| The last 1000 notifications of WinRust programs | wintools | `%LOCALAPPDATA%\WinRust\notifications.tsv` |
| Notepad's open tabs, with text that was never saved | wintools | `%LOCALAPPDATA%\WinRust\notepad-session` |
| Registry keys as they were before a delete in the registry editor | wintools | `%LOCALAPPDATA%\WinRust\regedit-backups` |
| What mods save (encrypted for mods that may read the clipboard or searches) and their logs. Removing a mod deletes both | rs-launcher | `%APPDATA%\WinRust\mods\data`, `%APPDATA%\WinRust\mods\logs` |
| Crash reports | all programs | `%LOCALAPPDATA%\WinRust\*-crash.log`, `%APPDATA%\rtaskmgr\crash.log` |
| Logs of the shell and of the bar's pinned programs | rs-shell, reshell, topbar | `%LOCALAPPDATA%\rs-shell\log.txt`, `%LOCALAPPDATA%\reshell\log.txt`, `%APPDATA%\topbar-taskband\pins.log` |
| What the last disk cleanup deleted | rs-du | `%LOCALAPPDATA%\rs-du\clean-log.txt`, `clean-log.1.txt` |

"Clear everything" leaves Notepad's tabs and the data of mods alone, because they may be the only copy: each has its own button, with a warning. Settings, pins, reminders and layouts you saved are not on this page.

The search service (`rs`) also keeps an index of the names of all files on your drives (names and folders, not contents) in the profile of the Windows system account (`%SystemRoot%\System32\config\systemprofile\AppData\Local\rs-search\index-*.bin`). It follows the disk, and only administrators can read it. Uninstalling search stops the service but leaves the last index there; an administrator can delete it.

## System changes and removal

What each component changes in Windows is listed in the [README](README.md#what-gets-installed). Components can be removed in the installer or with `WinRust.exe uninstall <name>`. The exception is **purge**, which removes bundled Windows apps and cannot be undone.
