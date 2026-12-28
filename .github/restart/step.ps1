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
function Start-Astral {
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222 --remote-allow-origins=*'
  $p = Start-Process "$dir\astral-windows-tool.exe" -PassThru
  $url = $null
  for ($i = 0; $i -lt 120 -and -not $url; $i++) {
    Start-Sleep 2
    if ($p.HasExited) { Tell "ERROR Astral closed by itself, code $($p.ExitCode)"; return $false }
    try { $url = (Invoke-RestMethod http://127.0.0.1:9222/json -TimeoutSec 5 | Where-Object type -eq 'page')[0].webSocketDebuggerUrl } catch {}
  }
  if (-not $url) { Tell 'ERROR no window from Astral'; return $false }
  $script:ws = [Net.WebSockets.ClientWebSocket]::new()
  $script:ws.Options.KeepAliveInterval = [TimeSpan]::FromSeconds(20)
  $script:ws.ConnectAsync($url, [Threading.CancellationToken]::None).Wait()
  for ($i = 0; $i -lt 60; $i++) { if ((Ask "!!(window.__TAURI_INTERNALS__ && document.querySelector('nav'))") -eq $true) { break }; Start-Sleep 2 }
  Ask "localStorage.setItem('astral.settings', JSON.stringify({ reduceMotion: true })); location.reload(); 1" | Out-Null
  Start-Sleep 12
  Ask (Get-Content "$dir\run.js" -Raw) | Out-Null
  Tell "Astral is open: $(Ask "document.querySelector('h1')?.textContent")"
  return $true
}
function Compare-Before($when) {
  $was = Get-Content "$dir\before.json" -Raw | ConvertFrom-Json; $is = T 'state()' | ConvertFrom-Json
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
  if (-not (Start-Astral)) { if ($step -lt 6) { Restart-To ($step + 1) } else { Tell 'DONE'; exit } }
  switch ($step) {
    0 {
      T 'state()' | Set-Content "$dir\before.json"
      Tell "pages: $(T 'pages()')"
      Tell "all on: $(T 'allOn(false)')"
      Restart-To 1
    }
    1 {
      Tell "after a restart with everything on: $(T 'changedBack()')"
      Tell "pages: $(T 'pages()')"
      Tell "undo all: $(T 'undo()')"
      Compare-Before 'after undo'
      Restart-To 2
    }
    2 {
      Compare-Before 'after undo and a restart'
      Tell "pages: $(T 'pages()')"
      Tell "experimental on: $(T 'allOn(true)')"
      bcdedit /set '{current}' safeboot network | Out-Null
      # Scheduled tasks rest in Safe Mode. A RunOnce with a star does not.
      reg add 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce' /v '*AstralTest' /d 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\OEM\step.ps1' /f | Out-Null
      Restart-To 3
    }
    3 {
      bcdedit /deletevalue '{current}' safeboot | Out-Null
      Tell "in safe mode: $(T 'changedBack()')"
      Tell "undo all in safe mode: $(T 'undo()')"
      Compare-Before 'after undo in safe mode'
      Restart-To 4
    }
    4 {
      Compare-Before 'after safe mode and a restart'
      Tell 'DONE'
    }
  }
} catch { Tell "ERROR the test itself: $_ $($_.ScriptStackTrace)"; bcdedit /deletevalue '{current}' safeboot | Out-Null; Tell 'DONE' }
