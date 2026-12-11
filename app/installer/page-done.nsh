; Última página: "Abrir o Daidalos" abre o app; "Fechar" só encerra. Com /P ela
; não aparece (quem reabre o app é o /R).

!macro DD_PAGE_DONE
  Page custom DdPageDone

  Function DdPageDone
    ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
    !insertmacro DD_PAGE_BEGIN ""
    !insertmacro DD_PX $1 4
    !insertmacro DD_PX $2 34
    !insertmacro DD_LABEL $1 $2 "Tudo pronto." $ddFontTitle ${DD_TEXT}
    !insertmacro DD_PX $1 44
    !insertmacro DD_PX $2 22
    !insertmacro DD_LABEL $1 $2 "O labirinto é seu: desenhe o primeiro mapa." $ddFontSmall ${DD_MUTED}
    Call DdBottomButtonTop
    !insertmacro DD_BUTTON $1 "Abrir o Daidalos" DdDoneOpenClick
    StrCpy $3 "Fechar"
    Call DdLinkRow
    ${NSD_OnClick} $0 DdDoneCloseClick
    nsDialogs::Show
  FunctionEnd

  Function DdDoneOpenClick
    Pop $0
    Call RunMainBinary
    SendMessage $HWNDPARENT ${DD_WM_NOTIFY_OUTER_NEXT} 1 0
  FunctionEnd

  Function DdDoneCloseClick
    Pop $0
    SendMessage $HWNDPARENT ${DD_WM_NOTIFY_OUTER_NEXT} 1 0
  FunctionEnd
!macroend
