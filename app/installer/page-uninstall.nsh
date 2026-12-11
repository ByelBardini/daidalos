; Confirmação da desinstalação, com a caixa de apagar os dados. Ela nasce
; desmarcada, e é o único jeito de a seção "Uninstall" tocar os dados (uma
; desinstalação silenciosa não passa por aqui, então mantém tudo).

Var ddDeleteData

!macro DD_UNPAGE_CONFIRM
  !insertmacro DD_CHROME_FUNCTIONS "un."
  !define MUI_CUSTOMFUNCTION_UNGUIINIT un.DdGuiInit
  UninstPage custom un.DdPageConfirm un.DdPageConfirmLeave

  Function un.DdPageConfirm
    !insertmacro DD_PAGE_BEGIN "un."
    !insertmacro DD_PX $1 12
    !insertmacro DD_PX $2 24
    !insertmacro DD_LABEL $1 $2 "Desinstalar o Daidalos?" $ddFontBody ${DD_TEXT}
    !insertmacro DD_PX $1 40
    !insertmacro DD_PX $2 20
    !insertmacro DD_LABEL $1 $2 "Seus mapas, texturas e objetos continuam no computador." $ddFontSmall ${DD_MUTED}
    Call un.DdBottomRowsTop
    StrCpy $3 "Apagar também meus mapas, texturas e objetos"
    StrCpy $4 310
    Call un.DdCheckRow
    Call un.DdBottomButtonTop
    !insertmacro DD_BUTTON $1 "Desinstalar" un.DdConfirmClick
    StrCpy $3 "Cancelar"
    Call un.DdLinkRow
    ${NSD_OnClick} $0 un.DdCancelClick
    nsDialogs::Show
  FunctionEnd

  Function un.DdConfirmClick
    Pop $0
    SendMessage $HWNDPARENT ${DD_WM_NOTIFY_OUTER_NEXT} 1 0
  FunctionEnd

  Function un.DdCancelClick
    Pop $0
    Quit
  FunctionEnd

  Function un.DdPageConfirmLeave
    ${NSD_GetState} $ddCheckBox $ddDeleteData
  FunctionEnd
!macroend
