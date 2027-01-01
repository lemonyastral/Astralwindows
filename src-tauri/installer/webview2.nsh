; WebView2 draws Astral's window. Windows 11 has it. When it is missing it comes from Microsoft.
; Like Tauri's webview2.nsh, but it says what happens in plain words and downloads without a window of its own.
!define WEBVIEW2APPGUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
Var Webview2Version
Var Webview2DownloadResult
Var Webview2InstallExitCode

Section WebView2
  StrCpy $Webview2DownloadResult ""
  StrCpy $Webview2InstallExitCode ""
  ReadRegStr $Webview2Version HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${If} $Webview2Version == ""
    ReadRegStr $Webview2Version HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${EndIf}
  ${If} $Webview2Version == ""
  ${AndIf} $UpdateMode <> 1
    !insertmacro Say "Downloading WebView2 from Microsoft"
    Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
    NSISdl::download_quiet "https://go.microsoft.com/fwlink/p/?LinkId=2124703" "$TEMP\MicrosoftEdgeWebview2Setup.exe"
    Pop $Webview2DownloadResult
    ${If} $Webview2DownloadResult != "success"
      DetailPrint "$(webview2DownloadError)"
      !insertmacro Failed "WebView2, the part of Windows that draws Astral's window, could not be downloaded from Microsoft ($Webview2DownloadResult). Check your internet and run the installer again."
    ${EndIf}
    !insertmacro Say "Installing WebView2. This can take a few minutes"
    ExecWait "$TEMP\MicrosoftEdgeWebview2Setup.exe ${WEBVIEW2INSTALLERARGS} /install" $Webview2InstallExitCode
    ${If} $Webview2InstallExitCode <> 0
      DetailPrint "$(webview2InstallError)"
      !insertmacro Failed "Microsoft's installer for WebView2, the part of Windows that draws Astral's window, stopped with code $Webview2InstallExitCode. Restart the PC and run the installer again."
    ${EndIf}
  ${EndIf}
SectionEnd
