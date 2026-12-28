@echo off
rem Runs once, at the end of the installation of Windows in the virtual PC.
schtasks /create /f /tn AstralTest /sc onlogon /rl highest /it /ru "%USERNAME%" /tr "powershell -NoProfile -ExecutionPolicy Bypass -File C:\OEM\step.ps1"
reg add "HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments" /v astral-windows-tool.exe /d "--remote-debugging-port=9222 --remote-allow-origins=*" /f
powershell -NoProfile -ExecutionPolicy Bypass -File C:\OEM\step.ps1
