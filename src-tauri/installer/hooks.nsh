; Setup ends every fluxdock.exe at once, including the helper that would bring
; the Windows taskbar back. So setup shows the taskbars itself.
; Showing a window changes the order in which windows are found, so all of them are
; found first.
!macro SHOW_TASKBARS
  Push $0
  Push $1
  FindWindow $0 "Shell_TrayWnd"
  Push $0
  StrCpy $0 0
  ${For} $1 1 15 ; One for each further display
    ${If} $1 = 1
    ${OrIf} $0 <> 0
      FindWindow $0 "Shell_SecondaryTrayWnd" "" 0 $0
    ${EndIf}
    Push $0
  ${Next}
  ${For} $1 1 16
    Pop $0
    ${If} $0 <> 0
      ShowWindow $0 8 ; Without activating it
    ${EndIf}
  ${Next}
  Pop $1
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro SHOW_TASKBARS
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro SHOW_TASKBARS
!macroend
