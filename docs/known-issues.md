# Known issues and workarounds

This page collects issues that have been reported against released builds, together with
workarounds that users can apply today. Each entry links the upstream issue for status.

## Microsoft Pinyin candidate window does not show on Windows 10 after replacing Explorer

Related issue: [#1120](https://github.com/HuhDept/WinRust/issues/1120) (open).

### Affected setup

- Windows 10 Pro 21H2, build 19044, x64
- WinRust v0.8.8 (latest GitHub Release)
- `rust-explorer` installed with **Replace Explorer** enabled, alongside `topbar`,
  `rust-search`, `rtaskmgr-win32`, `rust-settings`, `rust-shortcuts`, `photoview`

### Symptom

After `explorer.exe` is stopped and `rust-explorer` owns the desktop, the modern
TextInputHost-based Microsoft Pinyin candidate list does not appear anywhere in the
system (reproduced in Notepad and other apps): the preedit underline shows, but the
candidate popup never opens.

### Workaround 1 — switch Microsoft Pinyin back to the legacy engine

UI path: **Microsoft Pinyin → Settings → General → Compatibility → Use previous
version of Microsoft Pinyin**.

If the Settings page cannot open in the replaced session, the equivalent registry
policy can be written for the signed-in user, then `ChsIME` / `ctfmon` are restarted
(or sign out and back in):

```powershell
New-Item 'HKCU:\Software\Policies\Microsoft\InputMethod\Settings\CHS' -Force | Out-Null
New-ItemProperty 'HKCU:\Software\Policies\Microsoft\InputMethod\Settings\CHS' -Name ConfigureImeVersion -PropertyType DWord -Value 1 -Force
```

`ConfigureImeVersion = 1` (DWORD) restores the legacy Pinyin engine; with it, the
candidate window appears again (verified in Notepad: typing `nihao` lists
`1 你好 2 你号 …`).

Excluded direction: writing `EnableCompatibility` under
`HKCU:\Software\Microsoft\InputMethod\Settings\CHS` was checked and did not help;
the `ConfigureImeVersion` policy key above is the one that took effect.

### Workaround 2 — native desktop compatibility mode

Alternatively, enable the opt-in [native desktop mode](native-desktop.md): the
WinRust taskbar and tools stay running, while Explorer keeps the desktop icons and
menus. Note that this mode's own validation notes still flag the IME candidate
window as pending a clean sign-in regression test.

### Status

Since 0.9 the installer applies workaround 1 by itself: installing or updating `rust-explorer` on Windows 10 (19041 to
19045) sets `ConfigureImeVersion = 1` when the user has Microsoft Pinyin and nobody chose a version already. The old state
is written down first and comes back when `rust-explorer` is removed. Pinyin added later: update the component, or use the
commands above. This was built after the report above and has not been tried on a Windows 10 PC yet. The new engine's list
itself still does not open without Explorer.
