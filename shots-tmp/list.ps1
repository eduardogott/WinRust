Shot 'installer' $Exe '' 0 0 4
$tools = 'wintools', 'rtaskmgr-win32', 'photoview', 'wiztree', 'rust-settings', 'rust-shortcuts', 'rust-network', 'rust-apps', 'rust-startup', 'rust-color', 'rust-notes', 'rust-convert', 'rust-manual', 'rust-pdf', 'rust-explorer-app', 'rust-search'
& $Exe install @tools --yes 2>&1 | Out-Host
$wt = "$pf\wintools\wintools.exe"
Get-Process wintools -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
Copy-Item 'target\release\wintools.exe' $wt -Force
choco install ffmpeg -y --no-progress 2>&1 | Select-Object -Last 2
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + $env:Path
& ffmpeg -v error -y -loop 1 -t 24 -i "$trip\Photos\Evening at the lake.jpg" -f lavfi -t 24 -i sine=f=220 -vf 'scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080,fps=30' -c:v libx264 -crf 12 -pix_fmt yuv420p -c:a aac "$trip\Sunset.mp4"
& ffmpeg -v error -y -f lavfi -t 95 -i sine=f=330 "$trip\Birds.flac"
$fm = "$pf\winrust-files\rs-files.exe"
Shot 'manual' "$pf\rust-manual\rust-manual.exe" '' 1120 760
Shot 'manual-topic' "$pf\rust-manual\rust-manual.exe" 'search' 1120 760
Shot 'explorer' $fm "`"$trip\Photos`"" 1240 760 4 { [W]::Chord(0x11, 0x4D); Start-Sleep 3 }
Shot 'taskmgr-perf' "$pf\rtaskmgr\rtaskmgr-win32.exe" '' 1200 780 25 { param($w) Click $w 20 105; Start-Sleep 3 }
Shot 'paint' $wt "paint `"$trip\Photos\First morning.jpg`"" 0 0
Shot 'health' $wt 'health' 1000 700 4
Shot 'windows' $wt 'windows' 900 700 2
Start-Process notepad.exe; Start-Sleep 3
Shot 'windows-pin' $wt 'windows' 900 700 2 { [W]::Chord(0x5B, 0x11, 0x22); Start-Sleep 1 }
Get-Process wintools -ErrorAction SilentlyContinue | Stop-Process -Force
Shot 'convert' "$pf\rust-convert\rust-convert.exe" "`"$trip\Sunset.mp4`" `"$trip\Birds.flac`" `"$trip\Photos\Night hike.jpg`"" 1140 760 6 { param($w) Click $w 105 402 }
Shot 'notes' "$pf\rust-notes\rust-notes.exe" "" 1140 760 4 { param($w) Click $w 70 212; Start-Sleep 1 }
Shot 'speed' "$pf\rust-network\rust-network.exe" '' 1160 720 4 { [W]::Chord(0x11, 0x54); Start-Sleep 2; Keys '{ENTER}'; Start-Sleep 28 }
if (!(Get-Process rs-launcher -ErrorAction SilentlyContinue)) { Start-Process "$pf\rs-search\rs-launcher.exe" }
Start-Sleep 12; Tidy
[W]::Chord(0x12, 0x20); Start-Sleep 2; Keys 'lake house'; Start-Sleep 3; Screen 'search'; Keys '{ESC}'; Keys '{ESC}'; Start-Sleep 1
[W]::Chord(0x12, 0x20); Start-Sleep 2; Keys 'text:invoice'; Start-Sleep 10; Screen 'search-inside'; Keys '{ESC}'; Keys '{ESC}'
& $Exe install topbar --yes 2>&1 | Out-Host; Start-Sleep 8; Tidy
Put $fm "`"$trip\Photos`"" 70 60 1130 700; [W]::Chord(0x11, 0x4D); Start-Sleep 2
Put "$pf\rust-notes\rust-notes.exe" "`"$nb\Home\Lake house\Lake house, June.md`"" 1010 230 880 770; Start-Sleep 2
Screen 'bar'
[W]::Chord(0x5B); Start-Sleep 3; Keys 'win'; Start-Sleep 3; Screen 'bar-start'; Keys '{ESC}'; Keys '{ESC}'; Start-Sleep 1
[W]::Chord(0x5B, 0x41); Start-Sleep 2; Screen 'bar-quick'; Keys '{ESC}'; Start-Sleep 1
Get-Process rs-files, rust-notes -ErrorAction SilentlyContinue | Stop-Process -Force
& $Exe uninstall topbar 2>&1 | Out-Host; Start-Sleep 3
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Smooth" | Out-Null; [IO.File]::WriteAllText("$env:LOCALAPPDATA\Smooth\config.toml", "[general]`nwelcomed = true`n")
& $Exe install smooth --yes 2>&1 | Out-Host; Start-Sleep 9; Tidy
Set-Clipboard 'Roof, north side: 4,200'; Start-Sleep 1; Set-Clipboard 'https://github.com/eduardogott/WinRust'; Start-Sleep 1; Set-Clipboard 'Maria has the keys until Friday'; Start-Sleep 1
Put $fm "`"$trip\Photos`"" 70 60 1130 700; [W]::Chord(0x11, 0x4D); Start-Sleep 2
Put "$pf\rust-notes\rust-notes.exe" "`"$nb\Home\Lake house\Lake house, June.md`"" 1010 230 880 770; Start-Sleep 2
Screen 'smooth'
[W]::Chord(0x5B); Start-Sleep 3; Screen 'smooth-start0'; Keys 'lake'; Start-Sleep 3; Screen 'smooth-start'; Keys '{ESC}'; Keys '{ESC}'; Start-Sleep 1
[W]::Chord(0x5B, 0x41); Start-Sleep 3; Screen 'smooth-quick'; Keys '{ESC}'; Start-Sleep 1
[W]::Chord(0x5B, 0x56); Start-Sleep 3; Screen 'smooth-clip'; Keys '{ESC}'; Start-Sleep 1
[W]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [W]::Chord(0x09); Start-Sleep 2; Screen 'smooth-tab'; [W]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); Start-Sleep 1
Get-Process rs-files, rust-notes -ErrorAction SilentlyContinue | Stop-Process -Force
[W]::Chord(0x5B, 0x10, 0x53); Start-Sleep 3; Screen 'smooth-snip'; Keys '{ESC}'
