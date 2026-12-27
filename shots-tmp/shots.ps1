# Temporary: opens the built programs on the GitHub runner and takes pictures for the README.
param([string]$Exe)
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'only on the runner' }
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -ErrorAction Stop -ReferencedAssemblies System.Drawing @'
using System; using System.Text; using System.Drawing; using System.Drawing.Drawing2D; using System.Drawing.Imaging; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool SystemParametersInfo(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint m, uint k);
  [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h, int id);
  public static string Taken(uint m){ var s=""; for(uint k=0x30;k<=0x5A;k++){ if(k>0x39&&k<0x41) continue; if(RegisterHotKey(IntPtr.Zero,77,m,k)) UnregisterHotKey(IntPtr.Zero,77); else s+=(char)k; } return s; }
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int n);
  public static string List() { var s = new StringBuilder(); EnumWindows((h,l)=>{ if(IsWindowVisible(h)){ RECT r; GetWindowRect(h,out r); uint p; GetWindowThreadProcessId(h,out p); s.AppendLine(h+" pid "+p+" ["+Class(h)+"] "+Title(h)+" "+r.L+","+r.T+" "+(r.R-r.L)+"x"+(r.B-r.T)); } return true; }, IntPtr.Zero); return s.ToString(); }
  public static string Title(IntPtr h){ var b=new StringBuilder(300); GetWindowText(h,b,300); return b.ToString(); }
  public static string Class(IntPtr h){ var b=new StringBuilder(300); GetClassName(h,b,300); return b.ToString(); }
  public static IntPtr Of(HashSet<uint> pids) { IntPtr best=IntPtr.Zero; long most=20000; EnumWindows((h,l)=>{ uint p; GetWindowThreadProcessId(h,out p); if(pids.Contains(p) && IsWindowVisible(h)){ RECT r; GetWindowRect(h,out r); long a=(long)(r.R-r.L)*(r.B-r.T); if(a>most){most=a;best=h;} } return true; }, IntPtr.Zero); return best; }
  public static RECT Frame(IntPtr h){ RECT r; if(DwmGetWindowAttribute(h,9,out r,16)!=0) GetWindowRect(h,out r); return r; }
  public static void Grab(RECT r, string f){ using(var b=new Bitmap(r.R-r.L,r.B-r.T,PixelFormat.Format24bppRgb)) { using(var g=Graphics.FromImage(b)) g.CopyFromScreen(r.L,r.T,0,0,b.Size); b.Save(f,ImageFormat.Png);} }
  public static void Chord(params byte[] k){ foreach(var x in k){keybd_event(x,0,0,UIntPtr.Zero);System.Threading.Thread.Sleep(40);} for(int i=k.Length-1;i>=0;i--){keybd_event(k[i],0,2,UIntPtr.Zero);System.Threading.Thread.Sleep(40);} }
  // a landscape: hills in front of an evening or morning sky
  public static void Scene(string f,int w,int h,int seed,int[] sky,int[] land,bool sun){ var rnd=new Random(seed); using(var b=new Bitmap(w,h)) { using(var g=Graphics.FromImage(b)){ g.SmoothingMode=SmoothingMode.AntiAlias;
     using(var br=new LinearGradientBrush(new Rectangle(0,0,w,h),Color.Black,Color.Black,90f)){ var cb=new ColorBlend(sky.Length); for(int i=0;i<sky.Length;i++){cb.Colors[i]=Color.FromArgb(255,Color.FromArgb(sky[i]));cb.Positions[i]=(float)i/(sky.Length-1);} br.InterpolationColors=cb; g.FillRectangle(br,0,0,w,h);}
     if(sun){ float cx=w*0.68f,cy=h*0.44f; for(int i=26;i>0;i--){ float q=h*0.055f+i*h*0.011f; using(var s=new SolidBrush(Color.FromArgb(7,255,244,214))) g.FillEllipse(s,cx-q,cy-q,2*q,2*q);} using(var s=new SolidBrush(Color.FromArgb(255,255,246,224))) g.FillEllipse(s,cx-h*0.05f,cy-h*0.05f,h*0.1f,h*0.1f);} 
     int n=6; for(int i=0;i<n;i++){ float t=(float)i/(n-1); var a=Color.FromArgb(land[0]); var z=Color.FromArgb(land[1]); var c=Color.FromArgb(255,(int)(a.R+(z.R-a.R)*t),(int)(a.G+(z.G-a.G)*t),(int)(a.B+(z.B-a.B)*t));
       double p1=rnd.NextDouble()*6,p2=rnd.NextDouble()*6,p3=rnd.NextDouble()*6; var pts=new List<PointF>(); pts.Add(new PointF(0,h)); for(int x=0;x<=w;x+=4){ double u=(double)x/w; double y=h*(0.5+0.085*i)-h*(0.075*(1-t*0.5))*(Math.Sin(u*4+p1)+0.45*Math.Sin(u*9+p2)+0.18*Math.Sin(u*23+p3)); pts.Add(new PointF(x,(float)y)); } pts.Add(new PointF(w,h)); using(var s=new SolidBrush(c)) g.FillPolygon(s,pts.ToArray()); } }
     b.Save(f, f.EndsWith("png")?ImageFormat.Png:ImageFormat.Jpeg);} }
}
'@
[void][W]::SetProcessDPIAware()
$out = Join-Path $PWD 'shots'; New-Item -ItemType Directory -Force $out | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null } catch { "resolution: $_" }
Start-Sleep 2
"screen: $([Windows.Forms.Screen]::PrimaryScreen.Bounds)"
$pf = $env:ProgramFiles; $me = $env:USERPROFILE

# ---- demo files ----
$dusk = 0x1b2a5c, 0x6a4c93, 0xe0719c, 0xffc48a, 0xffe3b0; $dawn = 0x2f80c9, 0x7fbde8, 0xd8ecf5, 0xfdf3dc; $night = 0x070b22, 0x101c46, 0x25407a, 0x5b7fb8; $green = 0x5aa9d6, 0xa9d8e8, 0xe9f6ee
[W]::Scene("$me\wall.png", 1920, 1080, 11, $night, @(0x2a4a86, 0x050a1c), $false)
$docs = "$me\Documents"; $trip = "$docs\Lake house"; New-Item -ItemType Directory -Force $trip, "$trip\Plans", "$trip\Photos", "$trip\Invoices", "$docs\Garden", "$docs\Recipes", "$docs\Taxes 2026" | Out-Null
$i = 0; foreach ($n in 'Evening at the lake', 'First morning', 'North shore', 'Night hike', 'Pine ridge', 'Valley view') {
    $sky, $land, $sun = switch ($i % 4) { 0 { $dusk, @(0x8a5a8c, 0x1a1330), $true } 1 { $dawn, @(0x9cc3d4, 0x1e3d4c), $true } 2 { $green, @(0x9cc8a8, 0x17381f), $false } 3 { $night, @(0x3b5a92, 0x070c1e), $false } }
    [W]::Scene("$trip\Photos\$n.jpg", 1600, 1067, 20 + 7 * $i, $sky, $land, $sun); $i++ }
"Lake house`r`n==========`r`n`r`n- keys are with Maria until Friday`r`n- the invoice for the roof is in Invoices`r`n" | Set-Content "$trip\Read me.txt"
"item,amount`r`nroof,4200`r`npaint,310`r`nwindows,2650" | Set-Content "$trip\Plans\Budget.csv"
"Invoice 2026-114`r`nRoof repair at the lake house`r`nTotal: 4,200.00" | Set-Content "$trip\Invoices\Roof.txt"
"Invoice 2026-131`r`nTwo coats of paint, lake house`r`nTotal: 310.00" | Set-Content "$trip\Invoices\Paint.txt"
"# Tomato soup`r`n`r`nRoast the tomatoes first." | Set-Content "$docs\Recipes\Tomato soup.md"
foreach ($n in 'Kitchen.txt', 'Garage.txt') { 'plan' | Set-Content "$trip\Plans\$n" }
Compress-Archive "$trip\Plans\*" "$trip\Plans.zip"
@'
<html><head><title>The lake house</title><style>body{font:15px Georgia;margin:54px 60px;color:#222}h1{font-size:36px;color:#1c4a63;margin:0 0 4px}h2{color:#1c4a63;margin-top:26px}img{width:100%;border-radius:6px;margin:14px 0}table{border-collapse:collapse;width:100%}td,th{border-bottom:1px solid #ccc;padding:7px;text-align:left}p{line-height:1.55}</style></head><body>
<h1>The lake house</h1><i>What we want to do this summer</i><img src="Photos/Evening at the lake.jpg"><p>The house needs a new roof on the north side before the autumn rain. Everything else can wait, but painting is easier while the scaffolding is up, so both are planned for the same two weeks in June.</p>
<h2>Costs</h2><table><tr><th>Work</th><th>When</th><th>Amount</th></tr><tr><td>Roof, north side</td><td>June</td><td>4,200</td></tr><tr><td>Paint, two coats</td><td>June</td><td>310</td></tr><tr><td>Four windows</td><td>July</td><td>2,650</td></tr><tr><td>Garden fence</td><td>August</td><td>480</td></tr></table>
<h2>Who helps</h2><p>Maria has the keys until Friday. Jonas brings the ladder and the big saw. We meet on Saturday at nine and stop when the light is gone.</p>
<div style="page-break-before:always"></div><h1>Paint</h1><img src="Photos/First morning.jpg"><p>Grey blue for the walls, white for the frames. One litre covers about eight square metres, and there are roughly ninety to cover, twice.</p>
<div style="page-break-before:always"></div><h1>Windows</h1><img src="Photos/Pine ridge.jpg"><p>Two for the kitchen and two for the room towards the lake.</p></body></html>
'@ | Set-Content "$trip\plan.html"
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
Start-Process $edge -Wait -ArgumentList '--headless', '--disable-gpu', '--no-pdf-header-footer', "--print-to-pdf=`"$trip\Lake house plan.pdf`"", "`"file:///$($trip.Replace('\','/').Replace(' ','%20'))/plan.html`"" ; Remove-Item "$trip\plan.html"
$nb = "$docs\WinRust Notes"; New-Item -ItemType Directory -Force "$nb\Home\Lake house", "$nb\Home\Garden", "$nb\Work\Meetings", "$nb\Work\Ideas" | Out-Null
$page = @'
# Lake house, June

Two weeks, **one roof** and a lot of paint. Maria has the keys until *Friday*.

## To do

- [x] Ask three roofers
- [x] Order the paint
- [ ] Borrow the ladder from Jonas
- [ ] Clear the shed

## Costs

| Work | When | Amount |
| --- | --- | ---: |
| Roof, north side | June | 4,200 |
| Paint, two coats | June | 310 |
| Four windows | July | 2,650 |

> Rain on the 14th: do the inside first.

See the [plan](https://example.com) or run `measure walls`.
'@
$page | Set-Content "$nb\Home\Lake house\Lake house, June.md"; "# Windows`r`n`r`nFour, white." | Set-Content "$nb\Home\Lake house\Windows.md"; "# What to plant`r`n" | Set-Content "$nb\Home\Garden\What to plant.md"; "# Monday`r`n" | Set-Content "$nb\Work\Meetings\Monday.md"; "# Names`r`n" | Set-Content "$nb\Work\Ideas\Names.md"
$code = "$docs\Garden\watering.py"
@'
"""Waters the garden when it is dry enough."""
import json
from datetime import datetime, timedelta

LIMIT = 32          # percent of moisture
PAUSE = timedelta(hours=8)


class Bed:
    def __init__(self, name: str, moisture: float, last: datetime):
        self.name = name
        self.moisture = moisture
        self.last = last

    def thirsty(self, now: datetime) -> bool:
        """Dry, and not watered a moment ago."""
        return self.moisture < LIMIT and now - self.last > PAUSE


def read(path: str) -> list[Bed]:
    with open(path, encoding="utf-8") as f:
        return [Bed(b["name"], b["moisture"], datetime.fromisoformat(b["last"])) for b in json.load(f)]


def main() -> None:
    now = datetime.now()
    for bed in read("beds.json"):
        if bed.thirsty(now):
            print(f"{bed.name}: watering, {bed.moisture:.0f} % is too dry")
        else:
            print(f"{bed.name}: fine")


if __name__ == "__main__":
    main()
'@ | Set-Content $code
[void][W]::SystemParametersInfo(20, 0, "$me\wall.png", 3)
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' AppsUseLightTheme 0 -Force; Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' SystemUsesLightTheme 0 -Force
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2

foreach ($m in 8, 9, 10, 11, 12, 13, 14) { "HOTKEYS taken with mods $m (1 alt, 2 ctrl, 4 shift, 8 win): $([W]::Taken($m))" }
# a tidy desktop: no icons of the runner's programs, no console, no message about the paging file
Get-ChildItem "$env:PUBLIC\Desktop", "$me\Desktop" -ErrorAction SilentlyContinue | Remove-Item -Force -Recurse -ErrorAction SilentlyContinue
function Tidy { [W]::List() -split "`n" | ForEach-Object { if ($_ -match '^(\d+) pid \d+ \[(CASCADIA_HOSTING_WINDOW_CLASS|ConsoleWindowClass)\]') { [void][W]::ShowWindow([IntPtr][long]$Matches[1], 0) } elseif ($_ -match '^(\d+) pid \d+ \[#32770\] System Properties') { [void][W]::PostMessage([IntPtr][long]$Matches[1], 0x10, [IntPtr]::Zero, [IntPtr]::Zero) } } }
Tidy

# ---- helpers ----
function Say($n) { $f = "$out\$n.png"; if (Test-Path $f) { "$n saved $((Get-Item $f).Length)" } }
function Screen($n) { $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $r = New-Object W+RECT; $r.R = $b.Width; $r.B = $b.Height; [W]::Grab($r, "$out\$n.png"); Say $n }
function Put($exe, $arguments, $x, $y, $w, $h) {
    if ($arguments) { Start-Process $exe -ArgumentList $arguments } else { Start-Process $exe }
    $name = [IO.Path]::GetFileNameWithoutExtension($exe); Start-Sleep 3; $win = Win $name
    [void][W]::SetWindowPos($win, [IntPtr]::Zero, $x, $y, $w, $h, 0x40); [void][W]::SetForegroundWindow($win); Start-Sleep 1
}
function Win($name) { $s = [Collections.Generic.HashSet[uint32]]::new(); Get-Process $name -ErrorAction SilentlyContinue | ForEach-Object { [void]$s.Add([uint32]$_.Id) }; [W]::Of($s) }
function Shot($n, $exe, $arguments, $w, $h, $wait = 3, [scriptblock]$do, [switch]$keep) {
    if (!(Test-Path $exe)) { "$n : no $exe"; return }
    if ($arguments) { Start-Process $exe -ArgumentList $arguments } else { Start-Process $exe }
    $name = [IO.Path]::GetFileNameWithoutExtension($exe); $win = [IntPtr]::Zero
    for ($t = 0; $t -lt 60 -and $win -eq [IntPtr]::Zero; $t++) { Start-Sleep -Milliseconds 200; $win = Win $name }
    if ($win -eq [IntPtr]::Zero) { "$n : no window"; Screen "fail-$n"; return }
    if ($w) { [void][W]::SetWindowPos($win, [IntPtr]::Zero, 200, 60, $w, $h, 0x40) }
    [void][W]::SetForegroundWindow($win); Start-Sleep $wait
    if ($do) { & $do $win; Start-Sleep 1 }
    [void][W]::SetCursorPos(1900, 700); Start-Sleep -Milliseconds 400
    $w2 = Win $name; if ($w2 -ne [IntPtr]::Zero) { $win = $w2 }
    [W]::Grab([W]::Frame($win), "$out\$n.png"); Say $n
    if (!$keep) { Get-Process $name -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500 }
}
function Keys($k) { [Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds 300 }
function Click($win, $x, $y) { $f = [W]::Frame($win); [void][W]::SetCursorPos($f.L + $x, $f.T + $y); Start-Sleep -Milliseconds 150; [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500 }

. "$PSScriptRoot\list.ps1"

[W]::List()
foreach ($f in Get-ChildItem $out -Filter *.png) { $t = [Convert]::ToBase64String([IO.File]::ReadAllBytes($f.FullName)); for ($i = 0; $i -lt $t.Length; $i += 4000) { "SHOT $($f.BaseName) " + $t.Substring($i, [Math]::Min(4000, $t.Length - $i)) } }
