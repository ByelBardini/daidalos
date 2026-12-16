//! Diálogo de pasta para importar um kit. Mora aqui porque é onde o `rfd` é permitido.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

/// Porta do diálogo "Importar kit…".
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{KitFolderPicker, ScriptedFolderPicker};
///
/// let picker: Box<dyn KitFolderPicker> = Box::new(ScriptedFolderPicker::new(vec![]));
/// assert_eq!(picker.pick(), None);
/// ```
pub trait KitFolderPicker {
    /// Abre o diálogo de pasta; `None` quando o usuário fecha sem escolher.
    fn pick(&self) -> Option<PathBuf>;
}

/// Diálogo nativo do sistema.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::{KitFolderPicker, NativeFolderPicker};
///
/// let chosen = NativeFolderPicker.pick();
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeFolderPicker;

impl KitFolderPicker for NativeFolderPicker {
    fn pick(&self) -> Option<PathBuf> {
        rfd::FileDialog::new().pick_folder()
    }
}

/// Fake de teste: devolve as respostas na ordem e `None` quando acabam.
///
/// # Examples
///
/// ```
/// use std::path::PathBuf;
///
/// use daidalos_app::services::{KitFolderPicker, ScriptedFolderPicker};
///
/// let picker = ScriptedFolderPicker::new(vec![Some(PathBuf::from("Gelo"))]);
/// assert_eq!(picker.pick(), Some(PathBuf::from("Gelo")));
/// ```
#[derive(Debug, Default)]
pub struct ScriptedFolderPicker {
    answers: Mutex<Vec<Option<PathBuf>>>,
}

impl ScriptedFolderPicker {
    /// Monta o fake com as respostas, da primeira para a última; `None` é o
    /// usuário fechando o diálogo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{KitFolderPicker, ScriptedFolderPicker};
    ///
    /// assert_eq!(ScriptedFolderPicker::new(vec![None]).pick(), None);
    /// ```
    #[must_use]
    pub fn new(mut answers: Vec<Option<PathBuf>>) -> Self {
        answers.reverse();
        Self {
            answers: Mutex::new(answers),
        }
    }
}

impl KitFolderPicker for ScriptedFolderPicker {
    fn pick(&self) -> Option<PathBuf> {
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.pop().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripted_picker_returns_answers_in_order() {
        let (first, second) = (PathBuf::from("Gelo"), PathBuf::from("Fogo"));
        let picker =
            ScriptedFolderPicker::new(vec![Some(first.clone()), None, Some(second.clone())]);
        assert_eq!(picker.pick(), Some(first));
        assert_eq!(picker.pick(), None);
        assert_eq!(picker.pick(), Some(second));
    }

    #[test]
    fn scripted_picker_cancels_when_answers_run_out() {
        assert_eq!(ScriptedFolderPicker::new(vec![]).pick(), None);
    }
}
