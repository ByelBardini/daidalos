; Página inicial de um clique: a marca (janela de fora), a frase, a versão, a
; caixa do atalho e o botão. Com /P ela não aparece.

Var ddShortcutState

!macro DD_PAGE_HOME
  !insertmacro DD_CHROME_FUNCTIONS ""
  !define MUI_CUSTOMFUNCTION_GUIINIT DdGuiInit
  Page custom DdPageHome DdPageHomeLeave

  Function DdPageHome
    ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
    !insertmacro DD_PAGE_BEGIN ""
    !insertmacro DD_PX $1 12
    !insertmacro DD_PX $2 24
    !insertmacro DD_LABEL $1 $2 "Mapas de batalha para a sua mesa" $ddFontBody ${DD_TEXT}
    !insertmacro DD_PX $1 40
    !insertmacro DD_PX $2 20
    !insertmacro DD_LABEL $1 $2 "Versão ${VERSION} para Windows" $ddFontSmall ${DD_MUTED}
    Call DdHomeShortcutRow
    Call DdBottomButtonTop
    !insertmacro DD_BUTTON $1 "Instalar" DdHomeInstallClick
    nsDialogs::Show
  FunctionEnd

  ; Instalação nova: marcada. Reinstalação: como a pessoa deixou o atalho.
  Function DdHomeShortcutRow
    Call DdBottomRowsTop
    StrCpy $3 "Criar atalho na área de trabalho"
    StrCpy $4 220
    Call DdCheckRow
    ReadRegStr $0 HKCU "${UNINSTKEY}" "DisplayVersion"
    ${If} $0 == ""
    ${OrIf} ${FileExists} "$DESKTOP\${APP_NAME}.lnk"
      ${NSD_Check} $ddCheckBox
    ${EndIf}
  FunctionEnd

  Function DdHomeInstallClick
    Pop $0
    SendMessage $HWNDPARENT ${DD_WM_NOTIFY_OUTER_NEXT} 1 0
  FunctionEnd

  Function DdPageHomeLeave
    ${NSD_GetState} $ddCheckBox $ddShortcutState
  FunctionEnd
!macroend
