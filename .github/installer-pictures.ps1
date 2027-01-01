# Clicks through the real installer and uninstaller the way people do, and takes a picture of every page.
param($setup, $out)
$ErrorActionPreference = 'Stop'
New-Item $out -ItemType Directory -Force | Out-Null; $out = (Resolve-Path $out).Path
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type 'using System; using System.Text; using System.Runtime.InteropServices; public static class W {
  public delegate bool E(IntPtr h, IntPtr l); public struct R { public int L, T, Rr, B; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h, E e, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, int m, IntPtr w, IntPtr l);
}'
$title = 'Astral Windows Tool'
function Child($text) {
  $script:hit = [IntPtr]::Zero; $top = [W]::FindWindow('#32770', $title)
  if ($top -ne [IntPtr]::Zero) { [W]::EnumChildWindows($top, { param($h, $l) $s = New-Object Text.StringBuilder 300; [W]::GetWindowText($h, $s, 300) | Out-Null; if ([W]::IsWindowVisible($h) -and $s.ToString() -eq $text) { $script:hit = $h }; $true }, [IntPtr]::Zero) | Out-Null }
  $script:hit
}
function Texts {
  $script:all = @(); $top = [W]::FindWindow('#32770', $title)
  if ($top -ne [IntPtr]::Zero) { [W]::EnumChildWindows($top, { param($h, $l) if ([W]::IsWindowVisible($h)) { $s = New-Object Text.StringBuilder 300; [W]::GetWindowText($h, $s, 300) | Out-Null; $script:all += $s.ToString() }; $true }, [IntPtr]::Zero) | Out-Null }
  $script:all
}
function Await($text, $seconds = 60) { for ($i = 0; $i -lt $seconds * 5; $i++) { if ((Child $text) -ne [IntPtr]::Zero) { Start-Sleep -Milliseconds 700; return }; Start-Sleep -Milliseconds 200 }; Picture 'installer-stuck'; $top = [W]::FindWindow('#32770', $title); [W]::EnumChildWindows($top, { param($h, $l) $s = New-Object Text.StringBuilder 300; [W]::GetWindowText($h, $s, 300) | Out-Null; Write-Host "  $([W]::IsWindowVisible($h)) $s"; $true }, [IntPtr]::Zero) | Out-Null; throw "'$text' never came" }
function Press($text) { [W]::PostMessage((Child $text), 0xF5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
function Picture($name) {
  $r = New-Object W+R; $top = [W]::FindWindow('#32770', $title); [W]::SetForegroundWindow($top) | Out-Null; Start-Sleep -Milliseconds 300; [W]::GetWindowRect($top, [ref]$r) | Out-Null
  if ($r.Rr -le $r.L) { $r.L = 0; $r.T = 0; $r.Rr = 1024; $r.B = 768 }
  $b = New-Object Drawing.Bitmap ($r.Rr - $r.L), ($r.B - $r.T); [Drawing.Graphics]::FromImage($b).CopyFromScreen($r.L, $r.T, 0, 0, $b.Size); $b.Save("$out\$name.png")
}
$app = "$env:ProgramFiles\Astral Windows Tool"
# As on a PC without WebView2, so that the installer also fetches it for real
$keys = 'HKLM:\SOFTWARE\WOW6432Node', 'HKCU:\SOFTWARE' | ForEach-Object { "$_\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" }
$was = @{}
foreach ($k in $keys) { $v = (Get-ItemProperty $k -ErrorAction SilentlyContinue).pv; Write-Host "WebView2 in ${k}: $v"; if ($v) { $was[$k] = $v; Remove-ItemProperty $k pv } }
$p = Start-Process $setup -PassThru
Await 'Install'; Picture 'installer-1-start'
foreach ($k in $keys) { Write-Host "Just before: '$((Get-ItemProperty $k -ErrorAction SilentlyContinue).pv)'" }
Press 'Install'
# It goes by fast when WebView2 is there, so look often and keep every line it shows.
$seen = [Collections.Generic.List[string]]::new(); $clock = [Diagnostics.Stopwatch]::StartNew(); $taken = $false; $last = ''; $shot = @()
while ($clock.Elapsed.TotalSeconds -lt 600) {
  $now = @(Texts)
  $line = "$($now -join ' | ') (window $([W]::FindWindow('#32770', $title)), answers: $(-not [W]::IsHungAppWindow([W]::FindWindow('#32770', $title))))"
  if ($line -ne $last) { Write-Host ("{0,6:n1} s  {1}" -f $clock.Elapsed.TotalSeconds, $line); $last = $line }
  foreach ($sec in 3, 10, 25) { if ($clock.Elapsed.TotalSeconds -gt $sec -and $sec -notin $shot) { $shot += @($sec); Write-Host "picture at $sec s"; Picture "installer-2-after-$sec-s" } }
  foreach ($t in $now) { if ($t -and -not $seen.Contains($t)) { $seen.Add($t); } }
  if (-not $taken -and $now -contains 'Installing Astral') { Picture 'installer-2-progress'; $taken = $true }
  if ($now -contains 'Open Astral' -or $now -contains 'That did not work') { break }
}
Await 'Open Astral' 600; Picture 'installer-3-done'
Write-Host "WebView2 after: $((Get-ItemProperty $keys[0] -ErrorAction SilentlyContinue).pv)"
foreach ($k in $was.Keys) { if (-not (Get-ItemProperty $k -ErrorAction SilentlyContinue).pv) { Set-ItemProperty $k pv $was[$k] } }
if (-not (Test-Path "$app\astral-windows-tool.exe")) { throw 'Astral was not installed' }
if (-not (Test-Path "$env:PUBLIC\Desktop\$title.lnk")) { throw 'No desktop shortcut' }
if (-not (Test-Path "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\$title.lnk")) { throw 'No Start menu shortcut' }
Press 'Open Astral'
for ($i = 0; $i -lt 60 -and -not (Get-Process astral-windows-tool -ErrorAction SilentlyContinue); $i++) { Start-Sleep 1 }
if (-not (Get-Process astral-windows-tool -ErrorAction SilentlyContinue)) { throw 'Open Astral did not open it' }
Get-Process astral-windows-tool | Stop-Process -Force; $p.WaitForExit(20000) | Out-Null

$p = Start-Process $setup -PassThru
Await 'Update'; Picture 'installer-4-update'; Press 'Cancel'
if (-not $p.WaitForExit(20000)) { throw 'Cancel did not close it' }

Start-Process "$app\uninstall.exe"
Await 'Uninstall'; Picture 'installer-5-uninstall'
Press 'Uninstall'; Await 'Astral is removed'; Picture 'installer-6-removed'; Press 'Close'
Start-Sleep 3
if (Test-Path "$app\astral-windows-tool.exe") { throw 'Astral was not removed' }
if (Test-Path "$env:PUBLIC\Desktop\$title.lnk") { throw 'The shortcut is left' }
Write-Host 'Install, open, update page, cancel and uninstall work'
