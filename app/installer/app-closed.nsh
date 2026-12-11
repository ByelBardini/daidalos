; Espera o .exe do app liberar antes de trocá-lo ou apagá-lo. O atualizador
; encerra o app logo depois de abrir este instalador, então a espera é curta; se
; o arquivo segue preso (app aberto, antivírus), pergunta em vez de ficar mudo.
; Abrir para escrita ("a" não apaga o conteúdo) falha enquanto o .exe roda.

; 25 × 200 ms.
!define DD_EXIT_WAIT_STEPS 25

; Macro, não função: vale no instalador e no desinstalador.
!macro DD_WAIT_APP_CLOSED
  StrCpy $R8 0
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\${MAIN_BINARY}"
      ${ExitDo}
    ${EndIf}
    ClearErrors
    FileOpen $R9 "$INSTDIR\${MAIN_BINARY}" a
    ${IfNot} ${Errors}
      FileClose $R9
      ${ExitDo}
    ${EndIf}
    ${If} $R8 >= ${DD_EXIT_WAIT_STEPS}
      ; Repetir pula o Abort.
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "O Daidalos ainda está aberto, ou outro programa está usando o arquivo dele.$\r$\n$\r$\nFeche o Daidalos e clique em Repetir." /SD IDCANCEL IDRETRY +2
      Abort "O Daidalos ainda está aberto."
      StrCpy $R8 0
    ${EndIf}
    Sleep 200
    IntOp $R8 $R8 + 1
  ${Loop}
!macroend
