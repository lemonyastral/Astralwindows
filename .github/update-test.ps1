# Installs the freshly built Astral, then updates it with the same code the app uses.
# Round 1: Astral is open while it is updated. Round 2: its file is broken, so only a real installation can repair it.
$ErrorActionPreference = "Stop"
$root = Join-Path $env:GITHUB_WORKSPACE "src-tauri"
$setup = (Get-ChildItem "$root\target\release\bundle\nsis\*.exe" | Select-Object -First 1).FullName
$sum = (Get-FileHash $setup).Hash.ToLower()
$app = "$env:ProgramFiles\Astral Windows Tool\astral-windows-tool.exe"

Push-Location $root
cargo build -p astral-core --example apply_update
if ($LASTEXITCODE) { throw "The test helper did not build" }
Pop-Location
Start-Process $setup -ArgumentList "/S" -Wait
if (-not (Test-Path $app)) { throw "Astral was not installed at $app" }
$built = (Get-FileHash $app).Hash # the installer marks its copy a little, so compare with an installed one

function Running { Get-Process astral-windows-tool -ErrorAction SilentlyContinue | Where-Object Path -eq $app }
foreach ($round in 1, 2) {
  $old = 0
  if ($round -eq 1) { $old = (Start-Process $app -PassThru).Id; Start-Sleep 5 }
  else { Running | Stop-Process -Force; 
    # Windows, or its antivirus, can hold the file for a moment after the program has closed.
    for ($i = 1; ; $i++) { Start-Sleep 1; try { Set-Content $app "broken"; break } catch {
        $still = Get-Process astral-windows-tool -ErrorAction SilentlyContinue
        if ($still) { Write-Host "Still running after ${i} s: $($still.Id -join ', ')"; $still | Stop-Process -Force -ErrorAction SilentlyContinue }
        if ($i -ge 120) { throw }
      } }
    Write-Host "The file was free after ${i} s"
  }
  & "$root\target\debug\examples\apply_update.exe" $setup $sum $app
  if ($LASTEXITCODE) { throw "Round ${round}: the update did not start" }
  $new = $null
  for ($i = 0; $i -lt 90 -and -not $new; $i++) { Start-Sleep 1; $new = Running | Where-Object Id -ne $old }
  if (-not $new) { throw "Round ${round}: Astral did not start again" }
  if ((Get-FileHash $app).Hash -ne $built) { throw "Round ${round}: the installed file is not the new one" }
  Write-Host "Round ${round}: updated and running again as process $($new.Id)"
}
Running | Stop-Process -Force
# A file that is not the promised one must be refused.
$fake = Join-Path $env:RUNNER_TEMP "fake.exe"; Copy-Item $setup $fake; Add-Content $fake "x"
$PSNativeCommandUseErrorActionPreference = $false
& "$root\target\debug\examples\apply_update.exe" $fake $sum $app 2>$null
if ($LASTEXITCODE -eq 0 -or (Test-Path $fake)) { throw "A changed installer was accepted" }
Write-Host "A changed installer is refused and deleted"
exit 0
