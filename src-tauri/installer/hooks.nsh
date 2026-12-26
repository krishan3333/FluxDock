; Setup's own check gives up when a program cannot be closed by request. FluxDock's
; helpers end by themselves once the dock does, and Windows reports that as a
; failure. So FluxDock is closed here first, whatever the answer, and the check then
; finds nothing. If something did stay open, the check still says so.
!macro CLOSE_FLUXDOCK
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  !insertmacro RestartManager_StartSession $4
  ${If} $4 != ""
    !insertmacro RestartManager_RegisterFile $4 "$INSTDIR\${MAINBINARYNAME}.exe"
    System::Call 'RSTRTMGR::RmGetList(p $4, *i .r1, *i .r2, p 0, *i .r3) i .r0'
    IntOp $3 $3 & ${RmRebootReasonPermissionDenied}
    ${If} $0 = 234 ; ERROR_MORE_DATA: it is running
    ${AndIf} $3 = 0
      ${If} $PassiveMode <> 1
      ${AndIf} ${Cmd} `MessageBox MB_OKCANCEL "FluxDock is running and will be closed. The Windows taskbar comes back." /SD IDOK IDCANCEL`
        !insertmacro RestartManager_EndSession $4
        Abort
      ${EndIf}
      System::Call 'RSTRTMGR::RmShutdown(p $4, i ${RmForceShutdown}, p 0) i .r0'
      Sleep 1000
    ${EndIf}
    !insertmacro RestartManager_EndSession $4
  ${EndIf}
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
!macroend

; The helper that would bring the Windows taskbar back may be ended together with
; the dock. So setup shows the taskbars itself.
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

!macro NSIS_HOOK_PREINSTALL
  !insertmacro CLOSE_FLUXDOCK
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CLOSE_FLUXDOCK
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro SHOW_TASKBARS
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro SHOW_TASKBARS
!macroend
