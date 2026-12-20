; Espera o .exe do app liberar antes de trocá-lo ou apagá-lo. O atualizador
; encerra o app logo depois de abrir este instalador, então a espera é curta; se
; o arquivo segue preso (app aberto, antivírus), pergunta em vez de ficar mudo.
; Abrir para escrita ("a" não apaga o conteúdo) falha enquanto o .exe roda.
; O servidor MCP (`--mcp`) é o mesmo .exe, sem janela e aberto pelo Claude: ele
; sai quando vê o mcp.stop (app/src/mcp/lifetime.rs).

; 25 × 200 ms.
!define DD_EXIT_WAIT_STEPS 25
!define DD_MCP_STOP_FILE "$PROFILE\.daidalos\mcp.stop"
; Onde os MCPs até a 0.1 esperam o pedido.
!define DD_MCP_OLD_STOP_FILE "$APPDATA\daidalos\mcp.stop"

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
    ; Regravado a cada volta: o MCP trata um pedido de 2 minutos como sobra.
    CreateDirectory "$PROFILE\.daidalos"
    ClearErrors
    FileOpen $R9 "${DD_MCP_STOP_FILE}" w
    ${IfNot} ${Errors}
      FileWrite $R9 "stop"
      FileClose $R9
    ${EndIf}
    CreateDirectory "$APPDATA\daidalos"
    ClearErrors
    FileOpen $R9 "${DD_MCP_OLD_STOP_FILE}" w
    ${IfNot} ${Errors}
      FileWrite $R9 "stop"
      FileClose $R9
    ${EndIf}
    ${If} $R8 >= ${DD_EXIT_WAIT_STEPS}
      ; Repetir pula o Abort.
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "O Daidalos ainda está aberto, ou outro programa está usando o arquivo dele.$\r$\n$\r$\nFeche o Daidalos e clique em Repetir." /SD IDCANCEL IDRETRY +3
      Delete "${DD_MCP_STOP_FILE}"
      Delete "${DD_MCP_OLD_STOP_FILE}"
      Abort "O Daidalos ainda está aberto."
      StrCpy $R8 0
    ${EndIf}
    Sleep 200
    IntOp $R8 $R8 + 1
  ${Loop}
  Delete "${DD_MCP_STOP_FILE}"
  Delete "${DD_MCP_OLD_STOP_FILE}"
!macroend
