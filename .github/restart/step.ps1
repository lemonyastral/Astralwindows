# One step for each start of the virtual PC: turn everything on, restart, look, undo, restart, and the same from Safe Mode.
# Each step reports to the computer outside. Only for a machine that is thrown away.
$ErrorActionPreference = 'Continue'
$dir = 'C:\OEM'; $log = "$dir\log.txt"; $outside = 'http://172.17.0.1:8099'
$step = if (Test-Path "$dir\step.txt") { [int](Get-Content "$dir\step.txt") } else { 0 }
function Tell($text) {
  $line = "[step $step] $text"
  Add-Content $log $line
  try { Invoke-RestMethod "$outside/log" -Method Post -Body ([Text.Encoding]::UTF8.GetBytes($line)) -TimeoutSec 20 | Out-Null } catch { Add-Content $log "  (could not report: $($_.Exception.Message))" }
}
function Restart-To($next) { Set-Content "$dir\step.txt" $next; Tell "restarting to step $next"; Start-Sleep 3; shutdown /r /f /t 0; Start-Sleep 120; exit }
function Shot($name) {
  try {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object Drawing.Bitmap $b.Width, $b.Height
    [Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$dir\shot.png")
    Invoke-RestMethod "$outside/file/$step-$name.png" -Method Post -InFile "$dir\shot.png" -TimeoutSec 30 | Out-Null
  } catch { Tell "no picture: $($_.Exception.Message)" }
}
$script:ws = $null
function Ask($code) {
  $script:id++
  $m = @{ id = $script:id; method = 'Runtime.evaluate'; params = @{ expression = $code; awaitPromise = $true; returnByValue = $true } } | ConvertTo-Json -Depth 5 -Compress
  $b = [Text.Encoding]::UTF8.GetBytes($m)
  $none = [Threading.CancellationToken]::None
  $script:ws.SendAsync([ArraySegment[byte]]::new($b), 'Text', $true, $none).Wait()
  $buf = [byte[]]::new(65536)
  while ($true) {
    $ms = [IO.MemoryStream]::new()
    do { $r = $script:ws.ReceiveAsync([ArraySegment[byte]]::new($buf), $none).Result; $ms.Write($buf, 0, $r.Count) } until ($r.EndOfMessage)
    $a = [Text.Encoding]::UTF8.GetString($ms.ToArray()) | ConvertFrom-Json
    if ($a.id -eq $script:id) { if ($a.result.exceptionDetails) { Tell "ERROR in the page: $($a.result.exceptionDetails | ConvertTo-Json -Depth 4 -Compress)" }; return $a.result.result.value }
  }
}
function T($what) { Ask "window.__t.$what.then(JSON.stringify)" }
# One at a time, named first, so the report shows which one it was if Windows freezes.
function All-On($only) {
  $ids = @(T "todo($only)" | ConvertFrom-Json | ForEach-Object { $_ })
  if (-not $ids) { Tell 'ERROR no tweaks to turn on' }
  for ($i = 0; $i -lt $ids.Count; $i++) {
    $some = @($ids[$i])
    Tell "turning on $($some -join ', ')"
    Tell "on: $(T "allOn($only, '$($some -join ',')'.split(','))")"
  }
}
function Start-Astral {
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222 --remote-allow-origins=*'
  if (-not (Test-Path "$dir\app.txt")) {
    # The same file as people download. It also fetches WebView2 when Windows lacks it.
    $s = Start-Process "$dir\setup.exe" '/S' -PassThru -Wait
    $exe = Get-ChildItem $env:LOCALAPPDATA, $env:ProgramFiles, "$env:LOCALAPPDATA\Programs" -Recurse -Depth 2 -Filter 'astral-windows-tool.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
    Tell "installed, code $($s.ExitCode): $($exe.FullName)"
    Set-Content "$dir\app.txt" $exe.FullName
    Get-Process astral-windows-tool -ErrorAction SilentlyContinue | Stop-Process -Force
  }
  $p = Start-Process (Get-Content "$dir\app.txt") -PassThru
  $url = $null
  for ($i = 0; $i -lt 60 -and -not $url; $i++) {
    Start-Sleep 2
    if ($p.HasExited) { Tell "ERROR Astral closed by itself, code $($p.ExitCode)"; return $false }
    try { $url = @((Invoke-WebRequest http://127.0.0.1:9222/json -UseBasicParsing -TimeoutSec 5).Content | ConvertFrom-Json | ForEach-Object { $_ } | Where-Object { $_.type -eq 'page' })[0].webSocketDebuggerUrl } catch { $why = $_.Exception.Message }
  }
  Shot 'start'
  if (-not $url) {
    Tell "ERROR no window from Astral: $why"
    Tell "programs: $((Get-CimInstance Win32_Process | Where-Object Name -match 'astral|webview2|smartscreen|consent' | ForEach-Object { "$($_.Name) $($_.CommandLine)" }) -join ' || ')"
    Tell "windows: $((Get-Process | Where-Object MainWindowTitle | ForEach-Object { "$($_.Name): $($_.MainWindowTitle)" }) -join ' | ')"
    Tell "errors: $((Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Level = 2; StartTime = (Get-Date).AddMinutes(-10) } -ErrorAction SilentlyContinue | Select-Object -First 5 | ForEach-Object { $_.Message -replace '\s+', ' ' }) -join ' | ')"
    return $false
  }
  $script:ws = [Net.WebSockets.ClientWebSocket]::new()
  $script:ws.Options.KeepAliveInterval = [TimeSpan]::FromSeconds(20)
  $script:ws.ConnectAsync($url, [Threading.CancellationToken]::None).Wait()
  for ($i = 0; $i -lt 60; $i++) { if ((Ask "!!(window.__TAURI_INTERNALS__ && document.querySelector('nav'))") -eq $true) { break }; Start-Sleep 2 }
  Ask "localStorage.setItem('astral.settings', JSON.stringify({ reduceMotion: true })); location.reload(); 1" | Out-Null
  Start-Sleep 12
  # Get-Content hangs file details on the text, and ConvertTo-Json would send those too.
  if ((Ask ([IO.File]::ReadAllText("$dir\run.js"))) -ne 'ready') { Tell 'ERROR the test code did not reach the page' }
  Tell "Astral is open: $(Ask "document.querySelector('h1')?.textContent")"
  return $true
}
function Compare-Before($when) {
  $was = Get-Content "$dir\before.json" -Raw | ConvertFrom-Json; $is = T 'state()' | ConvertFrom-Json
  if (@($was.PSObject.Properties).Count -lt 100 -or @($is.PSObject.Properties).Count -lt 100) { Tell "ERROR no list to compare $when"; return }
  $diff = foreach ($n in $was.PSObject.Properties.Name) { if ($was.$n -ne $is.$n) { "$n was '$($was.$n)' is '$($is.$n)'" } }
  if ($diff) { Tell "ERROR not as before $when : $($diff -join '; ')" } else { Tell "OK every tweak is as before $when" }
}
function Look {
  $os = Get-CimInstance Win32_OperatingSystem
  Tell "$($os.Caption) $($os.BuildNumber), safe mode: $((Get-CimInstance Win32_ComputerSystem).BootupState)"
  $bad = Get-WinEvent -FilterHashtable @{ LogName = 'System'; Id = 41, 1001, 6008, 7000, 7001, 7023, 7024, 7026, 7031, 7034; StartTime = $os.LastBootUpTime } -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Id) $(($_.Message -split "`n")[0])" } | Select-Object -Unique -First 25
  Tell "log since start: $(if ($bad) { $bad -join ' | ' } else { 'nothing' })"
  $names = 'explorer', 'StartMenuExperienceHost', 'dwm', 'audiodg'
  Tell "running: $(($names | Where-Object { Get-Process $_ -ErrorAction SilentlyContinue }) -join ', ')"
  try { Tell "internet: $((Invoke-WebRequest https://www.microsoft.com -UseBasicParsing -TimeoutSec 30).StatusCode)" } catch { Tell "ERROR internet: $($_.Exception.Message)" }
}
try {
  Start-Sleep 25
  Tell 'started'
  Look
  if (-not (Start-Astral)) { bcdedit /deletevalue '{current}' safeboot | Out-Null; Tell 'DONE'; exit }
  switch ($step) {
    0 {
      # Windows finishes its own first sign-in with the next start. What it changes then is not Astral's doing.
      if (-not (Test-Path "$dir\second.txt")) {
        Set-Content "$dir\second.txt" 1
        # This virtual Windows comes with UAC off. Nearly every real PC has it on, and then a normal window is not an administrator.
        $uac = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'
        Tell "UAC was $((Get-ItemProperty $uac).EnableLUA)"
        Set-ItemProperty $uac EnableLUA 1 -Type DWord
        Restart-To 0
      }
      Tell "pages: $(T 'pages()')"
      # As late as possible: Windows turns the advertising ID off by itself some minutes after the first sign-in.
      T 'state()' | Set-Content "$dir\before.json"
      All-On 'false'
      Shot 'all-on'
      Restart-To 1
    }
    1 {
      Tell "after a restart with everything on: $(T 'changedBack()')"
      Tell "pages: $(T 'pages()')"
      Tell "undo all: $(T 'undo()')"
      Compare-Before 'after undo'
      Tell "game mode: $(T 'gameOn()')"
      Restart-To 2
    }
    2 {
      # Restarted in the middle of Game Mode, as after a crash.
      Tell "game mode after a restart: $(T 'gameOff()')"
      Compare-Before 'after undo and a restart'
      Tell "pages: $(T 'pages()')"
      All-On 'true'
      bcdedit /set '{current}' safeboot network | Out-Null
      # Scheduled tasks rest in Safe Mode. A RunOnce with a star does not.
      reg add 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce' /v '*AstralTest' /d 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\OEM\step.ps1' /f | Out-Null
      Restart-To 3
    }
    3 {
      Shot 'safe-mode'
      bcdedit /deletevalue '{current}' safeboot | Out-Null
      Tell "in safe mode: $(T 'changedBack()')"
      Tell "undo all in safe mode: $(T 'undo()')"
      Compare-Before 'after undo in safe mode'
      Restart-To 4
    }
    4 {
      Tell "undo the jobs: $(T 'undo()')"
      Compare-Before 'after safe mode and a restart'
      Tell "Spotify: $(T "install('Spotify.Spotify')")"
      Tell "Opera GX: $(T "install('Opera.OperaGX')")"
      Tell 'DONE'
    }
  }
} catch { Tell "ERROR the test itself: $_ $($_.ScriptStackTrace)"; bcdedit /deletevalue '{current}' safeboot | Out-Null; Tell 'DONE' }
