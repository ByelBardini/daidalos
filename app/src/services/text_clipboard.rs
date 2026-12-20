//! A porta que põe texto na área de transferência do sistema, o adaptador
//! nativo (`arboard`, só aqui), o fake e o caminho do programa em execução
//! (o texto que o diálogo "Conectar uma IA" manda copiar leva esse caminho).

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;

/// A cópia em andamento. Sem `Send`: quem espera é a thread da tela.
pub type ClipboardFuture = Pin<Box<dyn Future<Output = Result<(), ClipboardError>>>>;

/// A cópia que não aconteceu.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ClipboardError;
///
/// let error = ClipboardError {
///     length: 12,
///     reason: "NotAllowedError".to_owned(),
/// };
/// assert!(error.to_string().contains("NotAllowedError"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("could not copy {length} characters: expected the clipboard to accept them, got {reason}")]
pub struct ClipboardError {
    /// Quantos caracteres iam ser copiados.
    pub length: usize,
    /// O que a área de transferência respondeu.
    pub reason: String,
}

/// Escreve texto na área de transferência do sistema.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{RecordingClipboard, TextClipboard};
///
/// let clipboard = RecordingClipboard::default();
/// drop(clipboard.write("Daidalos".to_owned()));
/// assert_eq!(clipboard.written(), ["Daidalos"]);
/// ```
pub trait TextClipboard {
    /// Troca o conteúdo da área de transferência por `text`.
    fn write(&self, text: String) -> ClipboardFuture;
}

/// O adaptador do app: a área de transferência do sistema, pelo `arboard`. O
/// `navigator.clipboard` não serve: no Windows o webview carrega a tela de
/// `http://dioxus.index.html`, que não é um contexto seguro, e ele não existe.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{SystemClipboard, TextClipboard};
///
/// let clipboard: &dyn TextClipboard = &SystemClipboard;
/// # let _ = clipboard;
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClipboard;

impl TextClipboard for SystemClipboard {
    fn write(&self, text: String) -> ClipboardFuture {
        let length = text.chars().count();
        let written = arboard::Clipboard::new()
            .and_then(|mut system| system.set_text(text))
            .map_err(|error| ClipboardError {
                length,
                reason: error.to_string(),
            });
        Box::pin(std::future::ready(written))
    }
}

/// O fake: anota cada texto pedido; [`RecordingClipboard::refusing`] falha.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::RecordingClipboard;
///
/// assert!(RecordingClipboard::refusing().written().is_empty());
/// ```
#[derive(Debug, Default)]
pub struct RecordingClipboard {
    written: RefCell<Vec<String>>,
    refuses: bool,
}

impl RecordingClipboard {
    /// A área de transferência que recusa toda cópia.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{RecordingClipboard, TextClipboard};
    ///
    /// let clipboard = RecordingClipboard::refusing();
    /// drop(clipboard.write("Daidalos".to_owned()));
    /// assert_eq!(clipboard.written(), ["Daidalos"]);
    /// ```
    #[must_use]
    pub fn refusing() -> Self {
        Self {
            written: RefCell::default(),
            refuses: true,
        }
    }

    /// Os textos pedidos, na ordem.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::RecordingClipboard;
    ///
    /// assert!(RecordingClipboard::default().written().is_empty());
    /// ```
    #[must_use]
    pub fn written(&self) -> Vec<String> {
        self.written.borrow().clone()
    }
}

impl TextClipboard for RecordingClipboard {
    fn write(&self, text: String) -> ClipboardFuture {
        let length = text.chars().count();
        self.written.borrow_mut().push(text);
        let answer = if self.refuses {
            Err(ClipboardError {
                length,
                reason: "refused by the fake".to_owned(),
            })
        } else {
            Ok(())
        };
        Box::pin(std::future::ready(answer))
    }
}

/// O caminho do executável em execução; `None` quando o sistema não diz ou o
/// caminho não é texto.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::running_program_path;
///
/// assert!(running_program_path().is_some_and(|path| !path.is_empty()));
/// ```
#[must_use]
pub fn running_program_path() -> Option<String> {
    let path = std::env::current_exe().ok()?;
    path.to_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_fake_records_the_text_and_accepts_it() {
        let clipboard = RecordingClipboard::default();
        assert_eq!(clipboard.write("um".to_owned()).await, Ok(()));
        assert_eq!(clipboard.written(), ["um"]);
    }

    #[tokio::test]
    async fn the_refusing_fake_says_how_much_it_refused() {
        let error = RecordingClipboard::refusing()
            .write("três".to_owned())
            .await
            .expect_err("it refuses");
        assert_eq!(error.length, 4);
    }

    // Mexe na área de transferência de quem roda: fora da suíte, à mão.
    #[tokio::test]
    #[ignore = "writes to the real system clipboard"]
    async fn the_system_clipboard_keeps_the_text() {
        let mut system = arboard::Clipboard::new().expect("a desktop session");
        let before = system.get_text().ok();
        let text = "daidalos \"C:\\Program Files\\á\"\n--mcp".to_owned();
        assert_eq!(SystemClipboard.write(text.clone()).await, Ok(()));
        let after = system.get_text();
        if let Some(before) = before {
            system.set_text(before).expect("restored");
        }
        assert_eq!(after.expect("text on the clipboard"), text);
    }

    #[test]
    fn the_running_program_is_the_test_binary() {
        let path = running_program_path().expect("the test binary has a path");
        assert!(path.contains("daidalos"), "{path}");
    }
}
