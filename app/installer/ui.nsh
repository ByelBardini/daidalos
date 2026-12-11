; A cara das janelas: cores do tema (docs/context/design-system/cores.md), a
; marca no topo e as peças que as páginas usam. Molde: o instalador do Lorkarium.

; Gerado por `cargo xtask installer-art`.
!define DD_ART "${__FILEDIR__}\art"

; SetCtlColors recebe 0xRRGGBB; as mensagens Win32 e o DWM, um COLORREF (0x00BBGGRR).
!define DD_BG 0x0C0E11
!define DD_BG_COLORREF 0x00110E0C
!define DD_CARD_COLORREF 0x001D1815
!define DD_TEXT 0xEAE5DA
!define DD_MUTED 0xA9A497
!define DD_GOLD 0xC5A46D
!define DD_GOLD_COLORREF 0x006DA4C5
!define DD_INK 0x101216

; Área cliente a 100% de escala; todo px abaixo é multiplicado por $ddScale.
!define DD_WINDOW_WIDTH 520
!define DD_WINDOW_HEIGHT 420
!define DD_HERO_TOP 24
!define DD_HERO_WIDTH 288
!define DD_HERO_HEIGHT 144
!define DD_BUTTON_WIDTH 220
!define DD_BUTTON_HEIGHT 42

!define DD_WM_NOTIFY_OUTER_NEXT 0x408
!define DD_PBM_SETBARCOLOR 0x409
!define DD_PBM_SETBKCOLOR 0x2001
!define DD_SWP_NOZORDER_NOACTIVATE 0x14
!define DD_SWP_FRAMECHANGED_NOZORDER_NOACTIVATE 0x34
!define DD_DWMWA_USE_IMMERSIVE_DARK_MODE 20
!define DD_DWMWA_CAPTION_COLOR 35

Var ddScale
Var ddArtScale
Var ddWidth
Var ddHeight
Var ddHeroBottom
Var ddHeroBitmap
Var ddFontTitle
Var ddFontBody
Var ddFontSmall
Var ddFontButton
Var ddPage
; A única caixa que uma página pode ter (DdCheckRow).
Var ddCheckBox

; OUT = VALUE px a 100%, na escala da janela.
!macro DD_PX OUT VALUE
  IntOp ${OUT} ${VALUE} * $ddScale
  IntOp ${OUT} ${OUT} / 100
!macroend

!macro DD_HIDE_ITEM PARENT ID
  GetDlgItem $0 ${PARENT} ${ID}
  ShowWindow $0 ${SW_HIDE}
!macroend

; Linha de texto centrada na página; deixa o rótulo em $0.
!macro DD_LABEL Y HEIGHT TEXT FONT COLOR
  ${NSD_CreateLabel} 0 ${Y} $ddWidth ${HEIGHT} "${TEXT}"
  Pop $0
  ${NSD_AddStyle} $0 ${SS_CENTER}
  SetCtlColors $0 ${COLOR} ${DD_BG}
  SendMessage $0 ${WM_SETFONT} ${FONT} 1
!macroend

; Botão chato de ouro: um STATIC clicável, porque o botão do Win32 não aceita
; cor sem owner-draw. O Enter segue valendo pelo Next escondido. Deixa em $0.
!macro DD_BUTTON Y TEXT CALLBACK
  !insertmacro DD_PX $8 ${DD_BUTTON_WIDTH}
  !insertmacro DD_PX $9 ${DD_BUTTON_HEIGHT}
  IntOp $7 $ddWidth - $8
  IntOp $7 $7 / 2
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_CENTER}|${SS_CENTERIMAGE}|${SS_NOTIFY} 0 $7 ${Y} $8 $9 "${TEXT}"
  Pop $0
  SetCtlColors $0 ${DD_INK} ${DD_GOLD}
  SendMessage $0 ${WM_SETFONT} $ddFontButton 1
  ${NSD_OnClick} $0 ${CALLBACK}
!macroend

; Abre uma página abaixo da marca, no resto da janela. Deixa-a em $ddPage.
!macro DD_PAGE_BEGIN UN
  Call ${UN}DdHideChrome
  nsDialogs::Create 1018
  Pop $ddPage
  ${IfThen} $ddPage == error ${|} Abort ${|}
  StrCpy $0 $ddPage
  Call ${UN}DdPlaceInner
!macroend

; UN é "" no instalador e "un." no desinstalador: o NSIS exige o prefixo em toda
; função que o desinstalador chama, então as funções entram uma vez de cada lado.
!macro DD_CHROME_FUNCTIONS UN
  Function ${UN}DdGuiInit
    Call ${UN}DdReadScale
    Call ${UN}DdResizeWindow
    Call ${UN}DdHideChrome
    Call ${UN}DdCreateFonts
    SetCtlColors $HWNDPARENT ${DD_TEXT} ${DD_BG}
    System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i ${DD_DWMWA_USE_IMMERSIVE_DARK_MODE}, *i 1, i 4)'
    System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i ${DD_DWMWA_CAPTION_COLOR}, *i ${DD_BG_COLORREF}, i 4)'
    Call ${UN}DdShowHero
  FunctionEnd

  ; GetDpiForWindow pede o Windows 10 1607; antes disso, 100%.
  Function ${UN}DdReadScale
    System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .r0'
    IntOp $0 $0 + 0
    ${IfThen} $0 <= 0 ${|} StrCpy $0 96 ${|}
    IntOp $ddScale $0 * 100
    IntOp $ddScale $ddScale / 96
    StrCpy $ddArtScale 100
    ${IfThen} $ddScale >= 125 ${|} StrCpy $ddArtScale 125 ${|}
    ${IfThen} $ddScale >= 150 ${|} StrCpy $ddArtScale 150 ${|}
    ${IfThen} $ddScale >= 200 ${|} StrCpy $ddArtScale 200 ${|}
  FunctionEnd

  ; Cresce a área cliente até DD_WINDOW_* em torno do mesmo centro; a moldura é o
  ; que o Windows desenha (retângulo da janela menos o da área cliente).
  Function ${UN}DdResizeWindow
    System::Call '*(i, i, i, i) p .r1'
    System::Call 'user32::GetWindowRect(p $HWNDPARENT, p r1)'
    System::Call '*$1(i .r2, i .r3, i .r4, i .r5)'
    System::Call 'user32::GetClientRect(p $HWNDPARENT, p r1)'
    System::Call '*$1(i, i, i .r6, i .r7)'
    System::Free $1
    !insertmacro DD_PX $ddWidth ${DD_WINDOW_WIDTH}
    !insertmacro DD_PX $ddHeight ${DD_WINDOW_HEIGHT}
    IntOp $8 $4 - $2
    IntOp $8 $8 - $6
    IntOp $8 $8 + $ddWidth
    IntOp $9 $5 - $3
    IntOp $9 $9 - $7
    IntOp $9 $9 + $ddHeight
    Call ${UN}DdMoveWindowCentered
  FunctionEnd

  ; In: $2,$3 canto antigo de cima, $4,$5 o de baixo, $8,$9 tamanho novo.
  Function ${UN}DdMoveWindowCentered
    IntOp $0 $4 - $2
    IntOp $0 $0 - $8
    IntOp $0 $0 / 2
    IntOp $0 $0 + $2
    IntOp $1 $5 - $3
    IntOp $1 $1 - $9
    IntOp $1 $1 / 2
    IntOp $1 $1 + $3
    System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r0, i r1, i r8, i r9, i ${DD_SWP_NOZORDER_NOACTIVATE})'
  FunctionEnd

  ; O NSIS reexibe botões e textos a cada página.
  Function ${UN}DdHideChrome
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 2
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 3
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1028
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1256
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1034
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1035
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1036
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1037
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1038
    !insertmacro DD_HIDE_ITEM $HWNDPARENT 1039
  FunctionEnd

  ; Segoe UI vem em todo Windows; a fonte da marca só existe dentro do bitmap.
  Function ${UN}DdCreateFonts
    CreateFont $ddFontTitle "Segoe UI" 16 600
    CreateFont $ddFontBody "Segoe UI" 11 400
    CreateFont $ddFontSmall "Segoe UI" 9 400
    CreateFont $ddFontButton "Segoe UI" 11 600
  FunctionEnd

  ; A marca é filha da janela de fora: fica parada enquanto as páginas mudam.
  Function ${UN}DdShowHero
    Call ${UN}DdExtractHero
    System::Call 'user32::LoadImage(p 0, t "$PLUGINSDIR\hero.bmp", i ${IMAGE_BITMAP}, i 0, i 0, i ${LR_LOADFROMFILE}) p .r0'
    StrCpy $ddHeroBitmap $0
    IntOp $8 ${DD_HERO_WIDTH} * $ddArtScale
    IntOp $8 $8 / 100
    IntOp $9 ${DD_HERO_HEIGHT} * $ddArtScale
    IntOp $9 $9 / 100
    IntOp $6 $ddWidth - $8
    IntOp $6 $6 / 2
    !insertmacro DD_PX $7 ${DD_HERO_TOP}
    IntOp $ddHeroBottom $7 + $9
    System::Call 'user32::CreateWindowEx(i 0, w "STATIC", w "", i ${WS_CHILD}|${WS_VISIBLE}|${SS_BITMAP}, i r6, i r7, i r8, i r9, p $HWNDPARENT, p 0, p 0, p 0) p .r1'
    SendMessage $1 ${STM_SETIMAGE} ${IMAGE_BITMAP} $ddHeroBitmap
  FunctionEnd

  ; Um bitmap por escala de tela, para a marca nunca ser esticada.
  Function ${UN}DdExtractHero
    InitPluginsDir
    ${Select} $ddArtScale
      ${Case} 125
        File "/oname=$PLUGINSDIR\hero.bmp" "${DD_ART}\hero-125.bmp"
      ${Case} 150
        File "/oname=$PLUGINSDIR\hero.bmp" "${DD_ART}\hero-150.bmp"
      ${Case} 200
        File "/oname=$PLUGINSDIR\hero.bmp" "${DD_ART}\hero-200.bmp"
      ${CaseElse}
        File "/oname=$PLUGINSDIR\hero.bmp" "${DD_ART}\hero-100.bmp"
    ${EndSelect}
  FunctionEnd

  ; In: $0 = o diálogo da página. Põe-no abaixo da marca, no resto da janela.
  Function ${UN}DdPlaceInner
    IntOp $1 $ddHeight - $ddHeroBottom
    System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i $ddHeroBottom, i $ddWidth, i r1, i ${DD_SWP_NOZORDER_NOACTIVATE})'
    SetCtlColors $0 ${DD_TEXT} ${DD_BG}
  FunctionEnd

  ; In: $1 = topo, $3 = texto, $4 = largura da linha a 100%. Out: $ddCheckBox.
  ; Caixa sem texto mais um rótulo nosso: o texto de uma caixa com tema ignora
  ; SetCtlColors e ficaria preto no fundo escuro.
  Function ${UN}DdCheckRow
    !insertmacro DD_PX $4 $4
    IntOp $7 $ddWidth - $4
    IntOp $7 $7 / 2
    !insertmacro DD_PX $5 18
    ${NSD_CreateCheckbox} $7 $1 $5 $5 ""
    Pop $ddCheckBox
    SetCtlColors $ddCheckBox "" ${DD_BG}
    !insertmacro DD_PX $6 26
    IntOp $7 $7 + $6
    IntOp $4 $4 - $6
    ${NSD_CreateLabel} $7 $1 $4 $5 "$3"
    Pop $0
    SetCtlColors $0 ${DD_TEXT} ${DD_BG}
    SendMessage $0 ${WM_SETFONT} $ddFontSmall 1
    ${NSD_OnClick} $0 ${UN}DdToggleCheckBox
  FunctionEnd

  Function ${UN}DdToggleCheckBox
    Pop $0
    ${NSD_GetState} $ddCheckBox $1
    ${If} $1 = ${BST_CHECKED}
      SendMessage $ddCheckBox ${BM_SETCHECK} ${BST_UNCHECKED} 0
    ${Else}
      SendMessage $ddCheckBox ${BM_SETCHECK} ${BST_CHECKED} 0
    ${EndIf}
  FunctionEnd

  ; Out: $1 = topo do botão principal, 40 px acima do pé da janela.
  Function ${UN}DdBottomButtonTop
    IntOp $1 $ddHeight - $ddHeroBottom
    !insertmacro DD_PX $2 82
    IntOp $1 $1 - $2
  FunctionEnd

  ; Out: $1 = topo da linha acima do botão principal.
  Function ${UN}DdBottomRowsTop
    Call ${UN}DdBottomButtonTop
    !insertmacro DD_PX $2 38
    IntOp $1 $1 - $2
  FunctionEnd

  ; O link discreto abaixo do botão ("Fechar", "Cancelar"). In: $3 = texto; deixa em $0.
  Function ${UN}DdLinkRow
    Call ${UN}DdBottomButtonTop
    !insertmacro DD_PX $2 50
    IntOp $1 $1 + $2
    !insertmacro DD_PX $2 20
    !insertmacro DD_LABEL $1 $2 $3 $ddFontSmall ${DD_MUTED}
  FunctionEnd

  ; A página de progresso, abaixo da marca, só com a barra e a nossa linha de
  ; texto. In: $3 = texto.
  Function ${UN}DdStyleInstFiles
    Call ${UN}DdHideChrome
    FindWindow $0 "#32770" "" $HWNDPARENT
    Call ${UN}DdPlaceInner
    StrCpy $5 $0
    !insertmacro DD_HIDE_ITEM $5 1016
    !insertmacro DD_HIDE_ITEM $5 1027
    !insertmacro DD_HIDE_ITEM $5 1006
    ; O texto antes da barra: ela reaproveita o $3.
    Call ${UN}DdStatusLine
    Call ${UN}DdStyleProgressBar
  FunctionEnd

  ; In: $5 = a página, $3 = o texto. A linha do NSIS (1006) ignora SetCtlColors e
  ; mostra passos crus, então uma linha fixa a substitui.
  Function ${UN}DdStatusLine
    !insertmacro DD_PX $2 78
    !insertmacro DD_PX $6 22
    System::Call 'user32::CreateWindowEx(i 0, w "STATIC", w "$3", i ${WS_CHILD}|${WS_VISIBLE}|${SS_CENTER}, i 0, i r2, i $ddWidth, i r6, p r5, p 0, p 0, p 0) p .r1'
    SetCtlColors $1 ${DD_MUTED} ${DD_BG}
    SendMessage $1 ${WM_SETFONT} $ddFontSmall 1
  FunctionEnd

  ; In: $5 = a página. Sem o tema, a barra aceita as cores (com tema, fica verde),
  ; mas a clássica traz uma borda 3D branca, tirada aqui.
  Function ${UN}DdStyleProgressBar
    GetDlgItem $1 $5 1004
    System::Call 'uxtheme::SetWindowTheme(p r1, w "", w "")'
    ${NSD_RemoveStyle} $1 ${WS_BORDER}
    ${NSD_RemoveExStyle} $1 ${WS_EX_STATICEDGE}|${WS_EX_CLIENTEDGE}
    SendMessage $1 ${DD_PBM_SETBARCOLOR} 0 ${DD_GOLD_COLORREF}
    SendMessage $1 ${DD_PBM_SETBKCOLOR} 0 ${DD_CARD_COLORREF}
    !insertmacro DD_PX $2 40
    !insertmacro DD_PX $3 56
    !insertmacro DD_PX $6 6
    IntOp $4 $ddWidth - $2
    IntOp $4 $4 - $2
    System::Call 'user32::SetWindowPos(p r1, p 0, i r2, i r3, i r4, i r6, i ${DD_SWP_FRAMECHANGED_NOZORDER_NOACTIVATE})'
  FunctionEnd
!macroend

!macro DD_STYLE_INSTFILES
  ; A página de progresso sai sozinha para a de "Tudo pronto".
  AutoCloseWindow true
  InstProgressFlags smooth
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW DdInstFilesShow

  Function DdInstFilesShow
    StrCpy $3 "Instalando o Daidalos…"
    Call DdStyleInstFiles
  FunctionEnd
!macroend

!macro DD_STYLE_UNINSTFILES
  InstProgressFlags smooth
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW un.DdInstFilesShow

  Function un.DdInstFilesShow
    StrCpy $3 "Desinstalando o Daidalos…"
    Call un.DdStyleInstFiles
  FunctionEnd
!macroend
