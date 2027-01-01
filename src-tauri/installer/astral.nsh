; How Astral's installer and uninstaller look: one dark window with Astral's picture to the left.
; All measures are for 100 % scaling. ${Px} turns them into real ones.

!define BG 0x0D0817
!define INK 0xF4EEFC
!define MUTE 0xB5AEC8
!define SOFT 0xDCCBFF
!define ART "${TAURIDIR}\installer\art"
!define /ifndef PBM_SETMARQUEE 0x40A
!define /ifndef PBM_SETBARCOLOR 0x409
!define /ifndef PBM_SETBKCOLOR 0x2001

Var Dpi
Var ArtScale
Var BigFont
Var TextFont
Var SmallFont
Var Page
Var Ctl
Var X
Var Y
Var W
Var H
Var Heading
Var Stage
Var Why
Var Bar
Var PathLabel
Var DesktopBox
Var WantDesktop
Var IsUpdate
Var Picture

!macro Px value out
  IntOp ${out} ${value} * $Dpi
  IntOp ${out} ${out} / 96
!macroend
!macro Box x y w h
  !insertmacro Px ${x} $X
  !insertmacro Px ${y} $Y
  !insertmacro Px ${w} $W
  !insertmacro Px ${h} $H
!macroend

; A line of text. The handle is in $Ctl.
!macro Text x y w h font color text
  !insertmacro Box ${x} ${y} ${w} ${h}
  ${NSD_CreateLabel} $X $Y $W $H "${text}"
  Pop $Ctl
  SendMessage $Ctl ${WM_SETFONT} ${font} 1
  SetCtlColors $Ctl ${color} ${BG}
!macroend

; The text of a button that is only a word
!macro Word x y w text click
  !insertmacro Box ${x} ${y} ${w} 22
  ${NSD_CreateLink} $X $Y $W $H "${text}"
  Pop $Ctl
  SendMessage $Ctl ${WM_SETFONT} $TextFont 1
  SetCtlColors $Ctl ${SOFT} ${BG}
  GetFunctionAddress $0 ${click}
  nsDialogs::OnClick $Ctl $0
!macroend

; The violet button. It is a real button with a picture, so the keyboard and screen readers work. Its frame is cut off.
!macro Main picture text click
  !insertmacro Box 224 328 160 52
  ${NSD_CreateButton} $X $Y $W $H "${text}"
  Pop $Ctl
  ${NSD_AddStyle} $Ctl 0x8080 ; BS_BITMAP | BS_FLAT
  System::Call 'uxtheme::SetWindowTheme(p $Ctl, w " ", w " ")'
  !insertmacro Px 148 $W
  !insertmacro Px 40 $H
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\${picture}-$ArtScale.bmp", i 0, i $W, i $H, i 0x10) p .s'
  Pop $Picture
  SendMessage $Ctl 0xF7 0 $Picture ; BM_SETIMAGE
  !insertmacro Box 6 6 154 46
  System::Call 'gdi32::CreateRectRgn(i $X, i $Y, i $W, i $H) p .r0'
  System::Call 'user32::SetWindowRgn(p $Ctl, p r0, i 1)'
  GetFunctionAddress $0 ${click}
  nsDialogs::OnClick $Ctl $0
  System::Call 'user32::SetFocus(p $Ctl)'
!macroend

!macro Art name
  File "/oname=$PLUGINSDIR\${name}-100.bmp" "${ART}\${name}-100.bmp"
  File "/oname=$PLUGINSDIR\${name}-125.bmp" "${ART}\${name}-125.bmp"
  File "/oname=$PLUGINSDIR\${name}-150.bmp" "${ART}\${name}-150.bmp"
  File "/oname=$PLUGINSDIR\${name}-200.bmp" "${ART}\${name}-200.bmp"
!macroend

!macro NewPage
  nsDialogs::Create 1018
  Pop $Page
  ${If} $Page == error
    Abort
  ${EndIf}
  SetCtlColors $Page ${INK} ${BG}
!macroend

; Windows greys out the X when files have been copied. On the last page it may close the window again.
!macro AllowClose
  GetDlgItem $0 $HWNDPARENT 2
  EnableWindow $0 1
  System::Call 'user32::GetSystemMenu(p $HWNDPARENT, i 0) p .r0'
  System::Call 'user32::EnableMenuItem(p r0, i 0xF060, i 0)'
!macroend

!macro Hide id
  GetDlgItem $0 $HWNDPARENT ${id}
  ShowWindow $0 ${SW_HIDE}
!macroend

!macro Functions un
Function ${un}AstralWindow
  InitPluginsDir
  !insertmacro Art side
  !insertmacro Art close
  !if "${un}" == ""
    !insertmacro Art install
    !insertmacro Art update
    !insertmacro Art open-astral
  !else
    !insertmacro Art uninstall
  !endif

  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .s'
  Pop $Dpi
  ${If} $Dpi < 96
    StrCpy $Dpi 96
  ${EndIf}
  StrCpy $ArtScale 200
  ${If} $Dpi <= 96
    StrCpy $ArtScale 100
  ${ElseIf} $Dpi <= 120
    StrCpy $ArtScale 125
  ${ElseIf} $Dpi <= 144
    StrCpy $ArtScale 150
  ${EndIf}
  !insertmacro Px -24 $0
  System::Call 'gdi32::CreateFontW(i $0, i 0, i 0, i 0, i 600, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "Segoe UI") p .s'
  Pop $BigFont
  !insertmacro Px -14 $0
  System::Call 'gdi32::CreateFontW(i $0, i 0, i 0, i 0, i 400, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "Segoe UI") p .s'
  Pop $TextFont
  !insertmacro Px -12 $0
  System::Call 'gdi32::CreateFontW(i $0, i 0, i 0, i 0, i 400, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "Segoe UI") p .s'
  Pop $SmallFont

  ; The standard parts are not shown. Next (1) and Cancel (2) still answer to Enter and Esc.
  !insertmacro Hide 1
  !insertmacro Hide 2
  !insertmacro Hide 3
  !insertmacro Hide 1028
  !insertmacro Hide 1034
  !insertmacro Hide 1035
  !insertmacro Hide 1036
  !insertmacro Hide 1037
  !insertmacro Hide 1038
  !insertmacro Hide 1039
  !insertmacro Hide 1045
  !insertmacro Hide 1046
  !insertmacro Hide 1256
  SetCtlColors $HWNDPARENT ${INK} ${BG}

  ; A dark title bar in Astral's colour. Older Windows ignores this.
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0x17080D, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 36, *i 0xC8AEB5, i 4)'

  ; 640 x 400 inside the frame, in the middle of the screen
  !insertmacro Box 0 0 640 400
  System::Call 'user32::GetWindowRect(p $HWNDPARENT, @ r5)'
  System::Call '*$5(i .r1, i .r2, i .r3, i .r4)'
  IntOp $1 $3 - $1
  IntOp $2 $4 - $2
  System::Call 'user32::GetClientRect(p $HWNDPARENT, @ r5)'
  System::Call '*$5(i, i, i .r3, i .r4)'
  IntOp $W $W + $1
  IntOp $W $W - $3
  IntOp $H $H + $2
  IntOp $H $H - $4
  System::Call 'user32::GetSystemMetrics(i 0) i .r1'
  System::Call 'user32::GetSystemMetrics(i 1) i .r2'
  IntOp $1 $1 - $W
  IntOp $1 $1 / 2
  IntOp $2 $2 - $H
  IntOp $2 $2 / 2
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i $1, i $2, i $W, i $H, i 0x14)'

  !insertmacro Box 232 0 408 400
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::MoveWindow(p $0, i $X, i $Y, i $W, i $H, i 1)'

  !insertmacro Box 0 0 232 400
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i 0x5000000E, i 0, i 0, i $W, i $H, p $HWNDPARENT, p 0, p 0, p 0) p .s'
  Pop $Ctl
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\side-$ArtScale.bmp", i 0, i $W, i $H, i 0x10) p .s'
  Pop $Picture
  SendMessage $Ctl 0x172 0 $Picture ; STM_SETIMAGE
FunctionEnd

Function ${un}Forward
  Pop $0
  SendMessage $HWNDPARENT 0x408 1 0
FunctionEnd

Function ${un}Leave
  Pop $0
  SendMessage $HWNDPARENT ${WM_CLOSE} 0 0
FunctionEnd

; Work in progress: one line that says what happens, and a moving bar
Function ${un}ShowProgress
  !insertmacro Hide 1
  !insertmacro Hide 2
  !insertmacro Hide 3
  FindWindow $Page "#32770" "" $HWNDPARENT
  !insertmacro Box 232 0 408 400
  System::Call 'user32::MoveWindow(p $Page, i $X, i $Y, i $W, i $H, i 1)'
  SetCtlColors $Page ${INK} ${BG}
  GetDlgItem $0 $Page 1004 ; the standard bar
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $Page 1006 ; the standard line, with file names
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $Page 1016 ; the log
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $Page 1027 ; "Show details"
  ShowWindow $0 ${SW_HIDE}

  !if "${un}" == ""
    !insertmacro Child "STATIC" 0 32 120 344 36 $BigFont ${INK} "Installing Astral"
    StrCpy $Heading $Ctl
    !insertmacro Child "STATIC" 0 32 164 344 22 $TextFont ${MUTE} "Getting ready"
  !else
    !insertmacro Child "STATIC" 0 32 120 344 36 $BigFont ${INK} "Removing Astral"
    StrCpy $Heading $Ctl
    !insertmacro Child "STATIC" 0 32 164 344 22 $TextFont ${MUTE} "This takes a moment"
  !endif
  StrCpy $Stage $Ctl
  !insertmacro Child "msctls_progress32" 9 32 206 344 6 0 ${INK} ""
  StrCpy $Bar $Ctl
  System::Call 'uxtheme::SetWindowTheme(p $Bar, w " ", w " ")'
  ${NSD_RemoveExStyle} $Bar 0x20200
  SendMessage $Bar ${PBM_SETBARCOLOR} 0 0xF89CB9
  SendMessage $Bar ${PBM_SETBKCOLOR} 0 0x3A1F2A
  SendMessage $Bar ${PBM_SETMARQUEE} 1 25
  SetAutoClose true
FunctionEnd

; Something went wrong: say why, and let people close the window.
Function ${un}ShowWhy
  ${If} ${Silent}
    Return
  ${EndIf}
  ShowWindow $Bar ${SW_HIDE}
  SendMessage $Heading ${WM_SETTEXT} 0 "STR:That did not work"
  !insertmacro Px 344 $W
  !insertmacro Px 150 $H
  System::Call 'user32::SetWindowPos(p $Stage, p 0, i 0, i 0, i $W, i $H, i 6)'
  SetCtlColors $Stage ${INK} ${BG}
  SendMessage $Stage ${WM_SETTEXT} 0 "STR:$Why"
  !insertmacro Box 500 348 112 30
  GetDlgItem $0 $HWNDPARENT 2
  System::Call 'user32::SetWindowPos(p $0, p 0, i $X, i $Y, i $W, i $H, i 0x40)'
  EnableWindow $0 1
  SetCtlColors $0 ${INK} ${BG}
FunctionEnd
!macroend

; A control in the progress page, which is not made by nsDialogs
!macro Child class style x y w h font color text
  !insertmacro Box ${x} ${y} ${w} ${h}
  System::Call 'user32::CreateWindowExW(i 0, w "${class}", w "${text}", i 0x50000000|${style}, i $X, i $Y, i $W, i $H, p $Page, p 0, p 0, p 0) p .s'
  Pop $Ctl
  ${If} ${font} <> 0
    SendMessage $Ctl ${WM_SETFONT} ${font} 1
    SetCtlColors $Ctl ${color} ${BG}
  ${EndIf}
!macroend

; What the installer is doing now, for the window and for the log
!macro Say text
  DetailPrint "${text}"
  ${IfNot} ${Silent}
    SendMessage $Stage ${WM_SETTEXT} 0 "STR:${text}"
  ${EndIf}
!macroend

; Stops, and shows why
!macro Failed why
  StrCpy $Why "${why}"
  DetailPrint "$Why"
  !ifdef __UNINSTALL__
    Call un.ShowWhy
  !else
    Call ShowWhy
  !endif
  Abort
!macroend

!insertmacro Functions ""
!insertmacro Functions "un."

; ---- Installer pages ----

Function StartPage
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro NewPage
  StrCpy $IsUpdate 0
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    StrCpy $IsUpdate 1
  ${EndIf}
  ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"

  ${If} $IsUpdate = 1
    !insertmacro Text 32 44 344 36 $BigFont ${INK} "Update Astral"
    ${If} $ExistingVersion == "${VERSION}"
      !insertmacro Text 32 88 344 44 $TextFont ${MUTE} "You already have ${VERSION}. This installs it again. Your settings and tweaks stay as they are."
    ${Else}
      !insertmacro Text 32 88 344 44 $TextFont ${MUTE} "From $ExistingVersion to ${VERSION}. Your settings and tweaks stay as they are."
    ${EndIf}
  ${Else}
    !insertmacro Text 32 44 344 36 $BigFont ${INK} "Install Astral"
    !insertmacro Text 32 88 344 44 $TextFont ${MUTE} "Free tuning for Windows 11. Nothing changes until you choose it, and you can undo every tweak."
  ${EndIf}

  !insertmacro Text 32 160 344 18 $SmallFont ${MUTE} "Installs in"
  !insertmacro Text 32 180 260 22 $TextFont ${INK} "$INSTDIR"
  StrCpy $PathLabel $Ctl
  ${NSD_AddStyle} $PathLabel 0x8080 ; SS_PATHELLIPSIS | SS_NOPREFIX
  !insertmacro Word 316 180 60 "Change" PickFolder

  !insertmacro Box 32 228 16 20
  ${NSD_CreateCheckbox} $X $Y $W $H "$(createDesktop)"
  Pop $DesktopBox
  SetCtlColors $DesktopBox ${INK} ${BG}
  ${If} $WantDesktop == ""
  ${AndIf} $IsUpdate = 1
  ${AndIfNot} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
    StrCpy $WantDesktop 0
  ${EndIf}
  ${If} $WantDesktop != 0
    ${NSD_Check} $DesktopBox
  ${EndIf}
  !insertmacro Text 58 228 300 22 $TextFont ${INK} "$(createDesktop)"
  ${NSD_OnClick} $Ctl ToggleDesktop

  !insertmacro Text 32 346 90 18 $SmallFont ${MUTE} "Version ${VERSION}"
  !insertmacro Word 158 344 52 "Cancel" Leave
  ${If} $IsUpdate = 1
    !insertmacro Main "update" "Update" Forward
  ${Else}
    !insertmacro Main "install" "Install" Forward
  ${EndIf}
  !insertmacro Hide 1
  !insertmacro Hide 2
  !insertmacro Hide 3
  nsDialogs::Show
FunctionEnd

Function StartPageLeave
  ${NSD_GetState} $DesktopBox $WantDesktop
FunctionEnd

Function ToggleDesktop
  Pop $0
  SendMessage $DesktopBox ${BM_CLICK} 0 0
FunctionEnd

Function PickFolder
  Pop $0
  nsDialogs::SelectFolderDialog "Where should Astral be installed?" "$INSTDIR"
  Pop $0
  ${If} $0 == error
    Return
  ${EndIf}
  ; Always a folder of its own, so that the files never end up loose among others
  ${GetFileName} $0 $1
  ${If} $1 != "${PRODUCTNAME}"
    StrCpy $1 $0 1 -1
    ${If} $1 == "\"
      StrCpy $0 $0 -1
    ${EndIf}
    StrCpy $0 "$0\${PRODUCTNAME}"
  ${EndIf}
  StrCpy $INSTDIR $0
  ${NSD_SetText} $PathLabel $INSTDIR
FunctionEnd

Function DonePage
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro NewPage
  !insertmacro Text 32 120 344 36 $BigFont ${INK} "Astral is ready"
  !insertmacro Text 32 164 344 44 $TextFont ${MUTE} "You find it in the Start menu. Pick your tweaks when you like. Each one tells you what it does."
  !insertmacro Word 158 344 52 "Close" Forward
  !insertmacro Main "open-astral" "Open Astral" OpenAstral
  !insertmacro Hide 1
  !insertmacro Hide 2
  !insertmacro Hide 3
  !insertmacro AllowClose
  nsDialogs::Show
FunctionEnd

Function OpenAstral
  Pop $0
  nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
  SendMessage $HWNDPARENT 0x408 1 0
FunctionEnd

; ---- Uninstaller pages ----

Function un.AskPage
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro NewPage
  !insertmacro Text 32 44 344 36 $BigFont ${INK} "Remove Astral?"
  !insertmacro Text 32 88 344 66 $TextFont ${MUTE} "Tweaks you have turned on stay on. If you want Windows the way it was, open Astral and choose Undo all changes first."
  !insertmacro Box 32 180 16 20
  ${NSD_CreateCheckbox} $X $Y $W $H "$(deleteAppData)"
  Pop $DeleteAppDataCheckbox
  SetCtlColors $DeleteAppDataCheckbox ${INK} ${BG}
  ${If} $DeleteAppDataCheckboxState = 1
    ${NSD_Check} $DeleteAppDataCheckbox
  ${EndIf}
  !insertmacro Text 58 180 300 22 $TextFont ${INK} "$(deleteAppData)"
  ${NSD_OnClick} $Ctl un.ToggleData
  !insertmacro Word 158 344 52 "Cancel" un.Leave
  !insertmacro Main "uninstall" "Uninstall" un.Forward
  !insertmacro Hide 1
  !insertmacro Hide 2
  !insertmacro Hide 3
  nsDialogs::Show
FunctionEnd

Function un.ToggleData
  Pop $0
  SendMessage $DeleteAppDataCheckbox ${BM_CLICK} 0 0
FunctionEnd

Function un.AskLeave
  ${NSD_GetState} $DeleteAppDataCheckbox $DeleteAppDataCheckboxState
FunctionEnd

Function un.DonePage
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  !insertmacro NewPage
  !insertmacro Text 32 120 344 36 $BigFont ${INK} "Astral is removed"
  !insertmacro Text 32 164 344 44 $TextFont ${MUTE} "Thanks for trying it."
  !insertmacro Main "close" "Close" un.Forward
  !insertmacro Hide 1
  !insertmacro Hide 2
  !insertmacro Hide 3
  !insertmacro AllowClose
  nsDialogs::Show
FunctionEnd
