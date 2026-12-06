use std::collections::VecDeque;

use super::{CommandError, EditCommand};
use crate::document::MapDocument;

/// Quantos passos o editor guarda para desfazer (spec §5).
pub const HISTORY_LIMIT: usize = 200;

/// Desfazer e refazer: guarda o inverso de cada comando aplicado. Passou do
/// limite, o passo mais antigo é descartado.
///
/// # Examples
///
/// ```
/// use daidalos_core::commands::{EditCommand, History, HISTORY_LIMIT};
/// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
///
/// let mut map = MapDocument::new(DocumentName::new("Cripta")?);
/// let mut history = History::new(HISTORY_LIMIT);
/// history.execute(&mut map, EditCommand::SetLayerVisible { id: LayerId::FIRST, visible: false })?;
/// assert!(!map.layers()[0].visible());
/// assert!(history.undo(&mut map)?);
/// assert!(map.layers()[0].visible());
/// assert!(history.can_redo());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    limit: usize,
    undo_steps: VecDeque<EditCommand>,
    redo_steps: Vec<EditCommand>,
}

impl History {
    /// Histórico vazio que guarda até `limit` passos de desfazer.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::commands::History;
    ///
    /// let history = History::new(2);
    /// assert!(!history.can_undo() && !history.can_redo());
    /// ```
    #[must_use]
    pub const fn new(limit: usize) -> Self {
        Self {
            limit,
            undo_steps: VecDeque::new(),
            redo_steps: Vec::new(),
        }
    }

    /// Aplica o comando, guarda o inverso e limpa o refazer.
    ///
    /// # Errors
    ///
    /// O [`CommandError`] do comando; nesse caso nem o documento nem o
    /// histórico mudam.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::commands::{EditCommand, History};
    /// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
    ///
    /// let mut map = MapDocument::new(DocumentName::new("Cripta")?);
    /// let mut history = History::new(10);
    /// history.execute(&mut map, EditCommand::SetLayerLocked { id: LayerId::FIRST, locked: true })?;
    /// assert!(map.layers()[0].locked() && history.can_undo());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn execute(
        &mut self,
        document: &mut MapDocument,
        command: EditCommand,
    ) -> Result<(), CommandError> {
        let inverse = command.apply(document)?;
        self.push_undo(inverse);
        self.redo_steps.clear();
        Ok(())
    }

    /// Desfaz o último passo; `Ok(false)` quando não há passo.
    ///
    /// # Errors
    ///
    /// O [`CommandError`] do inverso (o documento mudou fora do histórico);
    /// nesse caso nem o documento nem o histórico mudam.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::commands::History;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let mut map = MapDocument::new(DocumentName::new("Cripta")?);
    /// assert!(!History::new(10).undo(&mut map)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn undo(&mut self, document: &mut MapDocument) -> Result<bool, CommandError> {
        let Some(inverse) = self.undo_steps.back() else {
            return Ok(false);
        };
        let redo_step = inverse.clone().apply(document)?;
        self.undo_steps.pop_back();
        self.redo_steps.push(redo_step);
        Ok(true)
    }

    /// Refaz o último passo desfeito; `Ok(false)` quando não há passo.
    ///
    /// # Errors
    ///
    /// O [`CommandError`] do comando refeito; nesse caso nem o documento nem
    /// o histórico mudam.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::commands::History;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let mut map = MapDocument::new(DocumentName::new("Cripta")?);
    /// assert!(!History::new(10).redo(&mut map)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn redo(&mut self, document: &mut MapDocument) -> Result<bool, CommandError> {
        let Some(command) = self.redo_steps.last() else {
            return Ok(false);
        };
        let undo_step = command.clone().apply(document)?;
        self.redo_steps.pop();
        self.push_undo(undo_step);
        Ok(true)
    }

    /// Se há passo para desfazer.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::commands::History;
    ///
    /// assert!(!History::new(10).can_undo());
    /// ```
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_steps.is_empty()
    }

    /// Se há passo para refazer.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::commands::History;
    ///
    /// assert!(!History::new(10).can_redo());
    /// ```
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        !self.redo_steps.is_empty()
    }

    fn push_undo(&mut self, step: EditCommand) {
        self.undo_steps.push_back(step);
        if self.undo_steps.len() > self.limit {
            self.undo_steps.pop_front();
        }
    }
}

impl Default for History {
    fn default() -> Self {
        Self::new(HISTORY_LIMIT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::fixtures::{document_with_layers, layer, layer_id};
    use crate::document::{Layer, LayerId};

    fn hide(id: LayerId) -> EditCommand {
        EditCommand::SetLayerVisible { id, visible: false }
    }

    fn visibility(document: &MapDocument) -> Vec<bool> {
        document.layers().iter().map(Layer::visible).collect()
    }

    #[test]
    fn three_commands_two_undos_one_redo_leaves_the_right_document() {
        let mut document = document_with_layers(3);
        let mut history = History::default();
        for id in [LayerId::FIRST, layer_id(2), layer_id(3)] {
            history.execute(&mut document, hide(id)).unwrap();
        }
        assert!(history.undo(&mut document).unwrap());
        assert!(history.undo(&mut document).unwrap());
        assert_eq!(visibility(&document), [false, true, true]);
        assert!(history.redo(&mut document).unwrap());
        assert_eq!(visibility(&document), [false, false, true]);
        assert!(history.can_undo() && history.can_redo());
    }

    #[test]
    fn new_command_after_undo_clears_redo() {
        let mut document = document_with_layers(2);
        let mut history = History::default();
        history
            .execute(&mut document, hide(LayerId::FIRST))
            .unwrap();
        history.undo(&mut document).unwrap();
        history.execute(&mut document, hide(layer_id(2))).unwrap();
        assert!(!history.can_redo());
        assert!(!history.redo(&mut document).unwrap());
        assert_eq!(visibility(&document), [true, false]);
    }

    #[test]
    fn undo_and_redo_without_steps_return_false() {
        let mut document = document_with_layers(1);
        let mut history = History::default();
        assert!(!history.undo(&mut document).unwrap());
        assert!(!history.redo(&mut document).unwrap());
        assert_eq!(document, document_with_layers(1));
    }

    #[test]
    fn limit_2_keeps_only_the_last_two_undos() {
        let mut document = document_with_layers(3);
        let mut history = History::new(2);
        for id in [LayerId::FIRST, layer_id(2), layer_id(3)] {
            history.execute(&mut document, hide(id)).unwrap();
        }
        assert!(history.undo(&mut document).unwrap());
        assert!(history.undo(&mut document).unwrap());
        assert!(!history.undo(&mut document).unwrap());
        assert_eq!(visibility(&document), [false, true, true]);
    }

    #[test]
    fn refused_command_changes_neither_document_nor_history() {
        let mut document = document_with_layers(1);
        let mut history = History::default();
        history
            .execute(&mut document, hide(LayerId::FIRST))
            .unwrap();
        let (before, history_before) = (document.clone(), history.clone());
        let refused = history.execute(
            &mut document,
            EditCommand::AddLayer {
                layer: layer(2),
                index: 9,
            },
        );
        assert_eq!(
            refused,
            Err(CommandError::IndexOutOfRange { index: 9, len: 1 })
        );
        assert_eq!((document, history), (before, history_before));
    }

    #[test]
    fn undo_whose_inverse_no_longer_applies_keeps_the_step() {
        let mut document = document_with_layers(1);
        let mut history = History::default();
        let add = EditCommand::AddLayer {
            layer: layer(2),
            index: 1,
        };
        history.execute(&mut document, add).unwrap();
        let mut elsewhere = document_with_layers(1);
        let refused = history.undo(&mut elsewhere).unwrap_err();
        assert_eq!(refused, CommandError::LayerNotFound { id: layer_id(2) });
        assert!(history.can_undo());
        assert_eq!(elsewhere, document_with_layers(1));
    }
}
