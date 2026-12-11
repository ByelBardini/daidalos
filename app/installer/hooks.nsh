; Entrada das telas do instalador (`installer_hooks` no app/Dioxus.toml): o
; template o inclui por caminho absoluto, e daqui os outros arquivos saem por
; ${__FILEDIR__}. Sem plugin de skin: só nsDialogs e System::Call, então a
; janela mantém a moldura do Windows.

!include "LogicLib.nsh"
!include "nsDialogs.nsh"
!include "WinMessages.nsh"

!include "${__FILEDIR__}\ui.nsh"
!include "${__FILEDIR__}\page-home.nsh"
!include "${__FILEDIR__}\page-done.nsh"
!include "${__FILEDIR__}\page-uninstall.nsh"
!include "${__FILEDIR__}\app-closed.nsh"
