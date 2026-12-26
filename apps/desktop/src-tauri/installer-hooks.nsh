; Points out that Microsoft's Visual C++ runtime is missing. The installer never contains it: Microsoft's terms for it do
; not go together with the GPL. So the user gets it from Microsoft, and allsmith is installed either way.

; The newest toolset that a shipped program or library was linked with, 14.44. scripts/sidecars.mjs checks it.
!ifndef VC_RUNTIME_MINOR
  !define VC_RUNTIME_MINOR 44
!endif
!ifndef VC_RUNTIME_DOWNLOAD
  !define VC_RUNTIME_DOWNLOAD "https://aka.ms/vc14/vc_redist.x64.exe"
!endif

!macro NSIS_HOOK_POSTINSTALL
  ${IfNot} ${Silent}
  ${AndIf} $PassiveMode <> 1
    ; Windows shows a 32-bit program, which this installer is, the 32-bit libraries instead.
    ${DisableX64FSRedirection}
    GetDLLVersion "$SYSDIR\vcruntime140_1.dll" $0 $1
    ${EnableX64FSRedirection}
    ; The second part of the version. Without the library it is 0.
    IntOp $0 $0 & 0xFFFF
    ${If} $0 < ${VC_RUNTIME_MINOR}
    ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONEXCLAMATION "allsmith is installed, but this computer lacks the Microsoft Visual C++ runtime 14.${VC_RUNTIME_MINOR} or newer. Without it, allsmith cannot build parts, and AI agents cannot connect.$\r$\n$\r$\nDownload its installer from Microsoft now?" IDYES`
      ExecShell "open" "${VC_RUNTIME_DOWNLOAD}"
    ${EndIf}
  ${EndIf}
!macroend

; An older router or simulator can have files that the new one lacks. Without this they would stay beside it.
!macro NSIS_HOOK_PREINSTALL
  ${If} ${FileExists} "$INSTDIR\router\freerouting.jar"
  ${OrIf} ${FileExists} "$INSTDIR\simulator\bin\ngspice.exe"
    ; Tauri's script does this only later. Whoever cancels there still needs the old ones.
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  ${EndIf}
  ; Without these files the folders are not ours.
  ${If} ${FileExists} "$INSTDIR\router\freerouting.jar"
    RMDir /r "$INSTDIR\router"
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\simulator\bin\ngspice.exe"
    RMDir /r "$INSTDIR\simulator"
  ${EndIf}
!macroend
