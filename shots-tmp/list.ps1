Shot 'installer' $Exe '' 0 0 4
$tools = 'wintools', 'rtaskmgr-win32', 'photoview', 'wiztree', 'rust-settings', 'rust-shortcuts', 'rust-network', 'rust-apps', 'rust-startup', 'rust-color', 'rust-notes', 'rust-convert', 'rust-manual', 'rust-pdf', 'rust-explorer-app', 'rust-search'
& $Exe install @tools --yes 2>&1 | Out-Host
choco install ffmpeg -y --no-progress 2>&1 | Select-Object -Last 2
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + $env:Path
& ffmpeg -v error -y -loop 1 -t 24 -i "$trip\Photos\Evening at the lake.jpg" -f lavfi -t 24 -i sine=f=220 -vf 'scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080,fps=30' -c:v libx264 -crf 12 -pix_fmt yuv420p -c:a aac "$trip\Sunset.mp4"
& ffmpeg -v error -y -f lavfi -t 95 -i sine=f=330 "$trip\Birds.flac"
Get-ChildItem $pf -Directory | Select-Object -Expand Name | Out-String
$wt = "$pf\wintools\wintools.exe"
Shot 'manual' "$pf\rust-manual\rust-manual.exe" '' 1120 760
Shot 'explorer' "$pf\winrust-files\rs-files.exe" "`"$trip\Photos`"" 1240 760 4
Shot 'explorer-split' "$pf\winrust-files\rs-files.exe" "`"$trip`"" 1240 760 4 { [W]::Chord(0x11, 0x10, 0x44) }
Shot 'taskmgr' "$pf\rtaskmgr\rtaskmgr-win32.exe" '' 1200 780 12
Shot 'settings' "$pf\rust-settings\rust-settings.exe" '' 1160 780 4
Shot 'stored' "$pf\rust-settings\rust-settings.exe" 'stored' 1160 780 4
Shot 'notepad' $wt "notepad `"$code`"" 1100 760
Shot 'calc' $wt 'calc' 1000 720 2 { [W]::Chord(0x11, 0x35); Start-Sleep 1; Keys 'sin{(}x{)}*x/3' ; Keys '{ENTER}' }
Shot 'paint' $wt "paint `"$trip\Photos\First morning.jpg`"" 1200 800
Shot 'health' $wt 'health' 1000 700 4
Shot 'windows' $wt 'windows' 900 640
Shot 'env' $wt 'env' 1000 700
Shot 'awake' $wt 'awake' 0 0
Shot 'player' $wt "player `"$trip\Sunset.mp4`"" 1100 720 4
Shot 'photo' "$pf\photoview\photoview.exe" "`"$trip\Photos\Evening at the lake.jpg`"" 1200 800 3 { Keys 'i' }
Shot 'convert' "$pf\rust-convert\rust-convert.exe" "`"$trip\Sunset.mp4`" `"$trip\Birds.flac`" `"$trip\Photos\Night hike.jpg`"" 1140 760 6 { param($w) [W]::Chord(0x11, 0x09) }
Shot 'pdf' "$pf\rust-pdf\rust-pdf.exe" "`"$trip\Lake house plan.pdf`"" 1200 860 4
Shot 'notes' "$pf\rust-notes\rust-notes.exe" '' 1140 760 4
Shot 'markdown' "$pf\rust-notes\rust-notes.exe" "`"$nb\Home\Lake house\Lake house, June.md`"" 1000 760 4
Start-Job { 1..40 | ForEach-Object { Invoke-WebRequest https://github.com -UseBasicParsing | Out-Null; Start-Sleep -Milliseconds 300 } } | Out-Null
Shot 'network' "$pf\rust-network\rust-network.exe" '' 1160 720 12
Shot 'speed' "$pf\rust-network\rust-network.exe" '' 1160 720 4 { [W]::Chord(0x11, 0x54); Start-Sleep 2 }
Shot 'apps' "$pf\rust-apps\rust-apps.exe" '' 1160 720 5
Shot 'startup' "$pf\rust-startup\rust-startup.exe" '' 1100 680 4
Shot 'color' "$pf\rust-color\rust-color.exe" '' 0 0 3
Shot 'disk' "$pf\winrust-disk\wiztree.exe" '' 1240 780 25
Shot 'shortcuts' "$pf\rust-shortcuts\rust-shortcuts.exe" '' 1100 760 3
# search
Get-ChildItem "$pf\rs-search" | Select-Object -Expand Name | Out-String
if (!(Get-Process rs-launcher -ErrorAction SilentlyContinue)) { Start-Process "$pf\rs-search\rs-launcher.exe" }
Start-Sleep 15
[W]::Chord(0x12, 0x20); Start-Sleep 2; Keys 'lake'; Start-Sleep 3; Screen 'search'
Keys '^a'; Keys 'text:invoice'; Start-Sleep 6; Screen 'search-inside'; Keys '{ESC}'; Keys '{ESC}'
# the bar
& $Exe install topbar --yes 2>&1 | Out-Host; Start-Sleep 8; Screen 'bar'
Get-Process topbar, reshell -ErrorAction SilentlyContinue | Out-String
[W]::Chord(0x5B); Start-Sleep 3; Screen 'bar-start'; Keys '{ESC}'; Start-Sleep 1
[W]::Chord(0x5B, 0x41); Start-Sleep 2; Screen 'bar-quick'; Keys '{ESC}'; Start-Sleep 1
Start-Process "$pf\winrust-files\rs-files.exe" "`"$trip\Photos`""; Start-Sleep 3
[W]::Chord(0x5B, 0x10, 0x53); Start-Sleep 2; Screen 'bar-snip'; Keys '{ESC}'; Keys '{ESC}'
& $Exe uninstall topbar 2>&1 | Out-Host; Start-Sleep 3
Get-Process rs-files -ErrorAction SilentlyContinue | Stop-Process -Force
& $Exe install smooth --yes 2>&1 | Out-Host; Start-Sleep 10; Screen 'smooth'
Get-Process smooth -ErrorAction SilentlyContinue | Out-String
[W]::Chord(0x5B); Start-Sleep 3; Screen 'smooth-start'; Keys '{ESC}'; Start-Sleep 1
[W]::Chord(0x5B, 0x41); Start-Sleep 3; Screen 'smooth-quick'; Keys '{ESC}'
