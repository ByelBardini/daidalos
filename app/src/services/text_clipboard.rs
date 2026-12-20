//! A porta que põe texto na área de transferência do sistema, o adaptador pelo
//! `navigator.clipboard` do webview, o fake e o caminho do programa em execução
//! (o texto que o diálogo "Conectar ao Claude" manda copiar leva esse caminho).

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;

use dioxus::prelude::*;

/// A cópia em andamento. Sem `Send`: o `document::eval` mora na thread da tela.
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

/// O adaptador do app: `navigator.clipboard.writeText` no webview.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{TextClipboard, WebviewClipboard};
///
/// let clipboard: &dyn TextClipboard = &WebviewClipboard;
/// # let _ = clipboard;
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct WebviewClipboard;

const WRITE_TEXT_JS: &str = "const text = await dioxus.recv(); \
    try { await navigator.clipboard.writeText(text); return true; } \
    catch (error) { return String(error); }";

impl TextClipboard for WebviewClipboard {
    fn write(&self, text: String) -> ClipboardFuture {
        Box::pin(async move {
            let length = text.chars().count();
            let failed = |reason: String| ClipboardError { length, reason };
            let eval = document::eval(WRITE_TEXT_JS);
            eval.send(text).map_err(|error| failed(error.to_string()))?;
            let answer = eval.await.map_err(|error| failed(error.to_string()))?;
            match answer.as_bool() {
                Some(true) => Ok(()),
                _ => Err(failed(answer.to_string())),
            }
        })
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

    #[test]
    fn the_running_program_is_the_test_binary() {
        let path = running_program_path().expect("the test binary has a path");
        assert!(path.contains("daidalos"), "{path}");
    }
}
