use super::{Layer, LayerContent, LayerId, LayerName};
use crate::document::Note;

/// O nome da camada de Notas do mapa novo.
const NOTES_LAYER_NAME: &str = "Notas";

impl Layer {
    /// Camada de Notas vazia: visível, destravada, opacidade 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// let notes = Layer::notes_layer(LayerId::FIFTH, LayerName::new("Notas")?);
    /// assert!(notes.notes().is_empty() && notes.shapes().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn notes_layer(id: LayerId, name: LayerName) -> Self {
        Self {
            content: LayerContent::Notes { notes: Vec::new() },
            ..Self::floor(id, name)
        }
    }

    /// A camada "Notas" do mapa novo, id [`LayerId::FIFTH`].
    pub(crate) fn first_notes() -> Self {
        Self::notes_layer(LayerId::FIFTH, LayerName(NOTES_LAYER_NAME.to_owned()))
    }

    /// As notas da camada, na ordem dos números; vazio numa camada que não é de Notas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert!(Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).notes().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn notes(&self) -> &[Note] {
        match &self.content {
            LayerContent::Notes { notes } => notes,
            LayerContent::Floor { .. }
            | LayerContent::Walls { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Lighting { .. } => &[],
        }
    }

    pub(crate) fn notes_mut(&mut self) -> Option<&mut Vec<Note>> {
        match &mut self.content {
            LayerContent::Notes { notes } => Some(notes),
            LayerContent::Floor { .. }
            | LayerContent::Walls { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Lighting { .. } => None,
        }
    }
}
