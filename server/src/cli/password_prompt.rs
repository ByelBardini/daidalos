//! Leitura da senha no terminal como porta: o `rpassword` só existe aqui.

use std::io;

/// Pergunta uma senha a quem está no terminal.
///
/// # Examples
///
/// ```
/// use daidalos_server::cli::PasswordPrompt;
///
/// struct Fixed;
/// impl PasswordPrompt for Fixed {
///     fn ask(&self, _label: &str) -> std::io::Result<String> {
///         Ok("labirinto".into())
///     }
/// }
///
/// assert_eq!(Fixed.ask("senha: ")?, "labirinto");
/// # Ok::<(), std::io::Error>(())
/// ```
pub trait PasswordPrompt {
    /// Mostra `label` e lê uma linha sem eco.
    ///
    /// # Errors
    ///
    /// O erro de E/S do terminal.
    fn ask(&self, label: &str) -> io::Result<String>;
}

/// [`PasswordPrompt`] no terminal de verdade, sem eco (`rpassword`).
///
/// # Examples
///
/// ```no_run
/// use daidalos_server::cli::{PasswordPrompt, TerminalPasswordPrompt};
///
/// let password = TerminalPasswordPrompt.ask("senha: ")?;
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct TerminalPasswordPrompt;

impl PasswordPrompt for TerminalPasswordPrompt {
    fn ask(&self, label: &str) -> io::Result<String> {
        rpassword::prompt_password(label)
    }
}
