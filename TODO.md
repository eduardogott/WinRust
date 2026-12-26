# TODO: ideas for later

Suggestions, not promises: nothing here is started. What is done stands in [ROADMAP.md](ROADMAP.md).

## Direction: an optimization suite, not only a shell

Replace the wasteful parts of Windows one tool at a time. The rule for every one of them:

- System files are never modified, and everything can be undone.
- The Windows original is one click away, and opens by itself if ours fails.
- Each replacement has a checklist of what the original does. It is not on by default before it passes.
- It ships only when it is measurably lighter or faster, or clearly does something better. The gain comes from dropping heavy
  interface frameworks and background work, not from the language.
- Not touched, ever: kernel, drivers, security, sign-in, Windows Update, `svchost`.

## First: try what is there

- [ ] Use every tool by hand on a real Windows PC. So far only automatic tests have run there.
- [ ] Riskiest first: firewall block and unblock, a real update and then "Go back", folder sync, removing leftovers.
- [ ] A virtual machine test: install, use, uninstall, and compare Windows with how it was before.

## Foundations

- [ ] `scripts/bench.ps1`: memory, start time and idle CPU of each tool next to the Windows one.
- [ ] Two groups in the installer: *Safe* (apps and reversible tuning) and *Advanced* (the bar, `rust-explorer`, `rust-search`, `purge`).
- [ ] Automatic fallback to the Windows program when a replacement crashes or does not start.
- [ ] One tested "restore everything" button that covers all components (`purge` cannot be undone).
- [ ] If other people are to use it: code signing, fewer antivirus false alarms, somewhere to ask for help.

## Smooth for the bar, WinRust for the rest

Decided: everything [Smooth](https://github.com/fursonek/smooth) has is Smooth's: the islands, the pill, Start, the panels, their look
and their motion. WinRust comes in only where Smooth does not cover it. Written after reading Smooth 0.6 (`f8599a8`); it changes
quickly, so check again before starting.

| Smooth | WinRust | Decide by trying |
|---|---|---|
| bar and islands, the pill and home panel | file manager, Task Manager, Settings, Notepad and the other `wintools` | search: Smooth's window, with WinRust's file index behind it? |
| Start, Alt+Tab | disk tools, photo viewer, network, uninstaller, startup, colour picker | clipboard history: Smooth's is plain files, the WinRust mod encrypts |
| quick settings, volume per program, notifications | screen recording, OCR and GIF, snapping and tiling, now part of `topbar` | screenshots: Smooth's flight into the pill, WinRust's tools |
| weather, media, timers, calendar, stash, AI limits | mods | reminders and calendar data: one place, not two |

**How the two are joined**

- Smooth stays a program of its own (`smooth.exe`), next to WinRust's. Its program is GPL-3, WinRust is MIT or Apache-2.0: they may be
  installed together and talk to each other, but no GPL code goes into WinRust's programs. Whoever ships `smooth.exe` also offers its
  source and licence. Only `motion`, `shapes` and `compose` are MIT or Apache-2.0 and may be used inside WinRust.
- Prefer sending changes to Smooth over keeping a fork: a fork has to follow every release, and loses Smooth's own updates.
- `topbar` and Smooth never run together: both stand in for the taskbar and take the same keys.
- Smooth needs Explorer running behind it. So `rust-explorer` is used as the file manager only (`rust-explorer-app`), not as the shell.
- Smooth is for Windows 11 on x64. On Windows 10 and ARM64 `topbar` stays the bar.

**Steps**

- [ ] 0. Try both by hand: `smooth.exe --try`, and WinRust's 15 minute trial. Then Smooth with WinRust's tools for a week. Note what is missing.
- [ ] 1. Ask the author of Smooth about the idea, and which changes they would take.
- [ ] 2. Component "Smooth" in the installer: fetch the release, check its hash, install, remove; `topbar` and it exclude each other.
- [ ] 3. Make them fit: Smooth opens WinRust's Settings, Task Manager and file manager; keys are shared out without a clash.
- [ ] 4. What only `topbar` has and is missed goes into programs of its own that work next to Smooth: recording, OCR, snapping.
- [ ] 5. File search: WinRust's index answers in Smooth's search.
- [ ] 6. The same look in WinRust's own windows: glass, springs and wallpaper colours, with `motion`, `shapes` and `compose`.
- [ ] 7. Learn from it: names and values for screen readers, and nothing running when nothing happens.

Look at memory, idle CPU and "does the taskbar come back after `taskkill /F`" after every step.

## Notepad (a better Notepad, not a Notepad++)

- [ ] Word wrap switch (now it always wraps).
- [ ] Line numbers.
- [ ] Syntax highlighting for common formats: JSON, XML, INI, Markdown, scripts, a few languages. Off by itself for very large files.
- [ ] Go to line, if it is missing.
- [ ] Better handling of very large files.
- Left out on purpose: plugins, projects, autocomplete.

## Calculator

Standard, scientific, programmer, converter and history are there already.

- [ ] Compare it with the Windows one: graphing, date calculation, currency.

## Gaps in what exists

- [ ] Photo viewer: warn before saving drops the video of a "motion photo"; remove the location from HEIC and GIF.
- [ ] Uninstaller and startup manager: Japanese, Simplified Chinese, Turkish and Korean texts.
- [ ] Explorer: column headers and sorting in the folder comparison; tags in the thumbnail views.
- [ ] Explorer replacement: Microsoft Pinyin's suggestions do not show on Windows 10 ([known issues](docs/known-issues.md)).
- [ ] `rust-search`: work next to Windows Search instead of switching it off, since other programs use it.

## New tools

- [ ] A light Paint, with code from the photo viewer and the screenshot tool.
