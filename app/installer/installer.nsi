; Instalador do Daidalos: por usuário, sem admin, sem escolher pasta.
; Template Handlebars do `dx bundle` ([bundle.windows.nsis] no app/Dioxus.toml);
; o dx o renderiza dentro de target/, por isso o resto vem do arquivo de hooks.
; Contrato com o atualizador (cargo-packager-updater 0.2.3): `setup.exe /P /R`,
; disparado logo antes de o app encerrar. /P = só o progresso, /R = reabrir o app,
; /S = silencioso. Instalar e atualizar nunca tocam os dados do usuário.

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma

!include "LogicLib.nsh"
!include "FileFunc.nsh"

!define APP_NAME "Daidalos"
!define VERSION "{{version}}"
!define PUBLISHER "{{publisher}}"
!define MAIN_BINARY "{{main_binary_name}}"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\{{bundle_id}}"
!define WEBVIEW_CLIENT "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Name "${APP_NAME}"
Caption "${APP_NAME}"
UninstallCaption "${APP_NAME}"
OutFile "{{output_path}}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
RequestExecutionLevel user

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "${PUBLISHER}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Instalador do ${APP_NAME}"

Var PassiveMode
Var RelaunchApp

!include "MUI2.nsh"
{{#if installer_icon}}
!define MUI_ICON "{{installer_icon}}"
!define MUI_UNICON "{{installer_icon}}"
{{/if}}
{{#if installer_hooks}}
!include "{{installer_hooks}}"
{{/if}}

!insertmacro DD_PAGE_HOME
!insertmacro DD_STYLE_INSTFILES
!insertmacro MUI_PAGE_INSTFILES
!insertmacro DD_PAGE_DONE

!insertmacro DD_UNPAGE_CONFIRM
!insertmacro DD_STYLE_UNINSTFILES
!insertmacro MUI_UNPAGE_INSTFILES

{{#each additional_languages}}
!insertmacro MUI_LANGUAGE "{{this}}"
{{/each}}

Function .onInit
  SetShellVarContext current
  StrCpy $PassiveMode 0
  StrCpy $RelaunchApp 0
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/P" $1
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/R" $1
  ${IfNot} ${Errors}
    StrCpy $RelaunchApp 1
  ${EndIf}
FunctionEnd

Function un.onInit
  SetShellVarContext current
FunctionEnd

; Com tela, quem abre o app é o botão da última página.
Function .onInstSuccess
  ${If} $RelaunchApp = 1
    ${If} $PassiveMode = 1
    ${OrIf} ${Silent}
      Call RunMainBinary
    ${EndIf}
  ${EndIf}
FunctionEnd

Function RunMainBinary
  SetOutPath "$INSTDIR"
  Exec '"$INSTDIR\${MAIN_BINARY}"'
FunctionEnd

Section "Install"
  ${If} $PassiveMode = 1
    SetAutoClose true
  ${EndIf}
  !insertmacro DD_WAIT_APP_CLOSED

  SetOutPath "$INSTDIR"
  File "{{main_binary_path}}"

  ; Os assets têm hash no nome: sem apagar, os da versão anterior se acumulam.
  RMDir /r "$INSTDIR\assets"
  {{#each staged_files}}
  SetOutPath "$INSTDIR{{#if this.target_dir}}\{{this.target_dir}}{{/if}}"
  File "{{this.source}}"
  {{/each}}
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  {{#if install_webview}}
  Call HasWebView2
  ${If} $0 == ""
{{webview_install_code}}
    Call HasWebView2
    ${If} $0 == ""
      MessageBox MB_OK|MB_ICONEXCLAMATION "Não deu para instalar o Microsoft Edge WebView2, de que o Daidalos precisa para abrir. Confira sua internet e rode o instalador de novo." /SD IDOK
    ${EndIf}
  ${EndIf}
  ; O diretório de trabalho dos atalhos é o último SetOutPath.
  SetOutPath "$INSTDIR"
  {{/if}}

  CreateShortcut "$SMPROGRAMS\${APP_NAME}.lnk" "$INSTDIR\${MAIN_BINARY}"
  ; Atualização (/P ou /S) não mexe no atalho que a pessoa já escolheu.
  ${If} $PassiveMode <> 1
  ${AndIfNot} ${Silent}
  ${AndIf} $ddShortcutState = ${BST_CHECKED}
    CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${MAIN_BINARY}"
  ${EndIf}

  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${MAIN_BINARY}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$0"
SectionEnd

; Out: $0 = a versão do WebView2 instalado, vazio se não há.
Function HasWebView2
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WEBVIEW_CLIENT}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKLM "SOFTWARE\${WEBVIEW_CLIENT}" "pv"
  ${EndIf}
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\${WEBVIEW_CLIENT}" "pv"
  ${EndIf}
  ${If} $0 == "0.0.0.0"
    StrCpy $0 ""
  ${EndIf}
FunctionEnd

; Apaga só o que o instalador pôs na pasta (e o cache do WebView2 ao lado do
; .exe): um uninstall.exe copiado para outro lugar não leva a pasta junto.
Section "Uninstall"
  SetAutoClose true
  !insertmacro DD_WAIT_APP_CLOSED

  Delete "$INSTDIR\${MAIN_BINARY}"
  RMDir /r "$INSTDIR\assets"
  RMDir /r "$INSTDIR\${MAIN_BINARY}.WebView2"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${APP_NAME}.lnk"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  DeleteRegKey HKCU "${UNINSTKEY}"

  ; Mapas, texturas e objetos: só com a caixa marcada na tela de desinstalar.
  ${If} $ddDeleteData = ${BST_CHECKED}
    RMDir /r "$PROFILE\.daidalos"
    ; A reserva que a cópia para a pasta nova deixou.
    RMDir /r "$APPDATA\daidalos"
  ${EndIf}
SectionEnd
