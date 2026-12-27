# Installs components, takes one away as an antivirus would, restores Windows and compares what is there with what was there before.
# It changes the system it runs on: only for a throw-away machine (the GitHub runner).
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This installs and removes WinRust. It runs on the GitHub runner only.' }
$exe = Join-Path $PSScriptRoot '..\target\release\plugin-launcher.exe'
$components = 'wintools', 'rtaskmgr-win32', 'photoview', 'wiztree', 'rust-settings', 'rust-shortcuts', 'rust-network', 'rust-apps', 'rust-startup',
    'rust-color', 'rust-notes', 'rust-convert', 'rust-manual', 'rust-pdf', 'rust-explorer-app', 'debloat'
$ifeo = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options'

function Run([string[]]$words) {
    & $exe @words 2>&1 | Out-Host
    if ($LASTEXITCODE) { throw "plugin-launcher $words ended with $LASTEXITCODE" }
}

function Values($key) {
    if (!(Test-Path $key)) { return }
    $k = Get-Item $key
    foreach ($n in $k.GetValueNames()) { "$key\$n = $($k.GetValue($n, '', 'DoNotExpandEnvironmentNames') -join '|')" }
}

# Everything WinRust writes to, as lines of text.
function State {
    foreach ($k in Get-ChildItem $ifeo) { Values $k.PSPath }
    foreach ($root in 'HKLM:\SOFTWARE', 'HKCU:\Software') {
        Values "$root\Microsoft\Windows\CurrentVersion\Run"
        Values "$root\Microsoft\Windows NT\CurrentVersion\Winlogon" | Where-Object { $_ -match '\\(Shell|AutoRestartShell) =' }
        Values "$root\RegisteredApplications"
    }
    foreach ($e in 'txt', 'md', 'pdf', 'png', 'jpg') { Values "HKLM:\SOFTWARE\Classes\.$e\OpenWithProgids" }
    foreach ($k in 'SOFTWARE\Policies\Microsoft\Windows\DataCollection', 'SYSTEM\CurrentControlSet\Control\FileSystem') { Values "HKLM:\$k" }
    foreach ($s in 'DiagTrack', 'dmwappushservice', 'SysMain', 'WSearch', 'MapsBroker', 'WerSvc') { "$s start = $((Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$s" -ErrorAction SilentlyContinue).Start)" }
    Get-ScheduledTask -TaskPath '\' | ForEach-Object { "task $($_.TaskName)" }
    Get-ChildItem $env:ProgramFiles -Directory | ForEach-Object { "folder $($_.Name)" }
    foreach ($d in [Environment]::GetFolderPath('CommonDesktopDirectory'), [Environment]::GetFolderPath('CommonPrograms')) { Get-ChildItem $d -Filter '*.lnk' | ForEach-Object { "link $($_.Name)" } }
    Get-Content "$env:SystemRoot\System32\drivers\etc\hosts" | ForEach-Object { "hosts $_" }
}

$before = @(State | Sort-Object -Unique)
Run (@('install') + $components + '--yes')
$with = @(State | Sort-Object -Unique)
$new = @(Compare-Object $before $with | Where-Object SideIndicator -eq '=>')
if ($new.Count -lt 20) { throw "the install changed only $($new.Count) things: this test looks at the wrong places" }
if (!(Get-ItemProperty "$ifeo\notepad.exe" -ErrorAction SilentlyContinue).Debugger) { throw 'Notepad was not replaced' }

# the program is gone: Notepad of Windows must open again without anybody's help
Get-Process wintools -ErrorAction SilentlyContinue | Stop-Process -Force
Remove-Item "$env:ProgramFiles\wintools\wintools.exe" -Force
Run 'mend'
if ((Get-ItemProperty "$ifeo\notepad.exe" -ErrorAction SilentlyContinue).Debugger) { throw 'mend left Notepad pointing at a program that is gone' }

Run 'restore', '--yes'
$after = @(State | Sort-Object -Unique)
$left = @(Compare-Object $before $after)
if ($left) {
    $left | ForEach-Object { "$($_.SideIndicator) $($_.InputObject)" } | Out-Host
    Get-Content "$env:ProgramData\plugin-launcher\install.log" -Tail 60 -ErrorAction SilentlyContinue | Out-Host
    throw "restoring left $($left.Count) differences (=> new, <= missing)"
}
"restored: $($new.Count) changes came and went"
