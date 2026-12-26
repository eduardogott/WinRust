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
- [ ] Two groups in the installer: *Safe* (apps and reversible tuning) and *Advanced* (`topbar`, `rust-explorer`, `rust-search`, `purge`).
- [ ] Automatic fallback to the Windows program when a replacement crashes or does not start.
- [ ] One tested "restore everything" button that covers all components (`purge` cannot be undone).
- [ ] If other people are to use it: code signing, fewer antivirus false alarms, somewhere to ask for help.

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
