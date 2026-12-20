//! As IAs que o diálogo "Conectar uma IA" oferece e o trecho que cada uma
//! recebe para abrir este executável com `--mcp` por stdio. O app só copia o
//! trecho: quem grava a configuração da IA é a pessoa.

use crate::i18n::Translator;

/// Uma IA instalada no computador que abre um servidor MCP local por stdio.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::library::connect_clients::AiClient;
///
/// let snippet = AiClient::ClaudeCode.snippet_for(r"C:\Daidalos\daidalos-app.exe");
/// assert_eq!(
///     snippet,
///     Some(r#"claude mcp add --scope user daidalos -- "C:\Daidalos\daidalos-app.exe" --mcp"#.to_owned()),
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AiClient {
    /// O Claude Code (CLI), que registra o servidor por comando.
    ClaudeCode,
    /// O Claude Desktop, pelo `claude_desktop_config.json`.
    ClaudeDesktop,
    /// O Codex e o `ChatGPT` para computador, pelo `config.toml` do Codex.
    ChatGptCodex,
    /// O Gemini CLI, pelo `settings.json`.
    GeminiCli,
    /// O Cursor, pelo `mcp.json`.
    Cursor,
    /// O VS Code, pelo `mcp.json` do usuário (chave `servers`).
    VsCode,
    /// Qualquer outra IA: o programa e o argumento soltos.
    Other,
}

impl AiClient {
    /// As sete, na ordem do seletor.
    pub const ALL: [Self; 7] = [
        Self::ClaudeCode,
        Self::ClaudeDesktop,
        Self::ChatGptCodex,
        Self::GeminiCli,
        Self::Cursor,
        Self::VsCode,
        Self::Other,
    ];

    /// O `value` estável da opção no `<select>`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::ClaudeDesktop => "claude-desktop",
            Self::ChatGptCodex => "chatgpt-codex",
            Self::GeminiCli => "gemini-cli",
            Self::Cursor => "cursor",
            Self::VsCode => "vs-code",
            Self::Other => "other",
        }
    }

    /// A IA de um `value` do `<select>`; `None` para um que não existe.
    #[must_use]
    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|client| client.value() == value)
    }

    /// A chave Fluent do nome da IA no seletor.
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::ClaudeCode => "connect-client-claude-code",
            Self::ClaudeDesktop => "connect-client-claude-desktop",
            Self::ChatGptCodex => "connect-client-chatgpt-codex",
            Self::GeminiCli => "connect-client-gemini-cli",
            Self::Cursor => "connect-client-cursor",
            Self::VsCode => "connect-client-vs-code",
            Self::Other => "connect-client-other",
        }
    }

    /// A chave Fluent do passo: onde colar o trecho.
    #[must_use]
    pub const fn step_key(self) -> &'static str {
        match self {
            Self::ClaudeCode => "connect-step-claude-code",
            Self::ClaudeDesktop => "connect-step-claude-desktop",
            Self::ChatGptCodex => "connect-step-chatgpt-codex",
            Self::GeminiCli => "connect-step-gemini-cli",
            Self::Cursor => "connect-step-cursor",
            Self::VsCode => "connect-step-vs-code",
            Self::Other => "connect-step-other",
        }
    }

    /// O texto a copiar; os rótulos de [`AiClient::Other`] vêm do `translator`.
    #[must_use]
    pub fn snippet(self, exe_path: &str, translator: &Translator) -> String {
        self.snippet_for(exe_path)
            .unwrap_or_else(|| other_snippet(exe_path, translator))
    }

    /// O texto a copiar das IAs com formato próprio; `None` para
    /// [`AiClient::Other`], cujo texto é traduzido.
    #[must_use]
    pub fn snippet_for(self, exe_path: &str) -> Option<String> {
        let snippet = match self {
            Self::ClaudeCode => claude_code_command(exe_path),
            Self::ClaudeDesktop | Self::GeminiCli | Self::Cursor => {
                json_config(exe_path, "mcpServers", "")
            }
            Self::VsCode => json_config(exe_path, "servers", "      \"type\": \"stdio\",\n"),
            Self::ChatGptCodex => codex_config(exe_path),
            Self::Other => return None,
        };
        Some(snippet)
    }
}

fn claude_code_command(exe_path: &str) -> String {
    format!("claude mcp add --scope user daidalos -- \"{exe_path}\" --mcp")
}

/// O bloco `<root>.daidalos`; o caminho sai como string JSON (barras e aspas
/// escapadas). `extra` entra antes do `command`, já indentado.
fn json_config(exe_path: &str, root: &str, extra: &str) -> String {
    let command = serde_json::Value::from(exe_path);
    format!(
        "{{\n  \"{root}\": {{\n    \"daidalos\": {{\n{extra}      \"command\": {command},\n      \
         \"args\": [\"--mcp\"]\n    }}\n  }}\n}}"
    )
}

/// A tabela `[mcp_servers.daidalos]` do `config.toml` do Codex.
fn codex_config(exe_path: &str) -> String {
    let command = toml_string(exe_path);
    format!("[mcp_servers.daidalos]\ncommand = {command}\nargs = [\"--mcp\"]")
}

/// String literal (aspas simples) para o caminho do Windows não dobrar as
/// barras; com apóstrofo, que a literal não aceita, string básica escapada.
fn toml_string(text: &str) -> String {
    if !text.contains('\'') {
        return format!("'{text}'");
    }
    let escaped = text.replace('\\', r"\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn other_snippet(exe_path: &str, translator: &Translator) -> String {
    let program = translator.tr("connect-other-program");
    let argument = translator.tr("connect-other-argument");
    format!("{program} {exe_path}\n{argument} --mcp")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\Mestre Ávila\Programas\Daidalos\daidalos-app.exe";

    fn snippet(client: AiClient) -> String {
        client
            .snippet_for(EXE)
            .expect("only Other has no fixed snippet")
    }

    fn parsed(client: AiClient) -> serde_json::Value {
        serde_json::from_str(&snippet(client)).expect("the snippet is valid JSON")
    }

    #[test]
    fn claude_code_gets_the_add_command_with_the_quoted_path() {
        let expected = format!("claude mcp add --scope user daidalos -- \"{EXE}\" --mcp");
        assert_eq!(snippet(AiClient::ClaudeCode), expected);
    }

    #[test]
    fn mcp_servers_clients_get_json_with_command_and_args() {
        for client in [
            AiClient::ClaudeDesktop,
            AiClient::GeminiCli,
            AiClient::Cursor,
        ] {
            let server = &parsed(client)["mcpServers"]["daidalos"];
            assert_eq!(server["command"], EXE, "{client:?}");
            assert_eq!(server["args"], serde_json::json!(["--mcp"]), "{client:?}");
        }
    }

    #[test]
    fn vs_code_gets_servers_with_the_stdio_type() {
        let config = parsed(AiClient::VsCode);
        let server = &config["servers"]["daidalos"];
        assert_eq!(server["type"], "stdio");
        assert_eq!(server["command"], EXE);
        assert_eq!(server["args"], serde_json::json!(["--mcp"]));
        assert!(config.get("mcpServers").is_none());
    }

    #[test]
    fn codex_gets_a_toml_table_with_the_path_as_literal_string() {
        let expected = format!("[mcp_servers.daidalos]\ncommand = '{EXE}'\nargs = [\"--mcp\"]");
        assert_eq!(snippet(AiClient::ChatGptCodex), expected);
    }

    #[test]
    fn codex_escapes_a_path_with_an_apostrophe_as_basic_string() {
        let config = AiClient::ChatGptCodex
            .snippet_for(r#"C:\Users\D'Ávila "M"\daidalos-app.exe"#)
            .expect("Codex has a fixed snippet");
        assert!(
            config.contains(r#"command = "C:\\Users\\D'Ávila \"M\"\\daidalos-app.exe""#),
            "{config}"
        );
    }

    #[test]
    fn other_gets_program_and_argument_lines() {
        let translator = Translator::pt_br().expect("the pt-BR bundle loads");
        let program = translator.tr("connect-other-program");
        let argument = translator.tr("connect-other-argument");
        let text = AiClient::Other.snippet(EXE, &translator);
        assert_eq!(text, format!("{program} {EXE}\n{argument} --mcp"));
        assert_eq!(AiClient::Other.snippet_for(EXE), None);
    }

    #[test]
    fn every_client_keeps_the_path_with_space_and_accent_whole() {
        let translator = Translator::pt_br().expect("the pt-BR bundle loads");
        for client in AiClient::ALL {
            let text = client.snippet(EXE, &translator);
            let json_escaped = EXE.replace('\\', r"\\");
            assert!(
                text.contains(EXE) || text.contains(&json_escaped),
                "{client:?}: {text}"
            );
        }
    }

    #[test]
    fn every_value_round_trips_and_keys_are_unique() {
        let mut keys = std::collections::HashSet::new();
        for client in AiClient::ALL {
            assert_eq!(AiClient::from_value(client.value()), Some(client));
            assert!(keys.insert(client.label_key()));
            assert!(keys.insert(client.step_key()));
        }
        assert_eq!(AiClient::from_value("chatgpt"), None);
    }
}
