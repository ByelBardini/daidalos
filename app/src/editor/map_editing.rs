//! O mapa em edição: documento, histórico, camada ativa e seleção. Toda
//! mudança do documento passa pelo `History` do core (undo/redo) e sobe a
//! revisão que o autosave vigia; as telas só chamam.

use daidalos_core::commands::{CommandError, EditCommand, History};
use daidalos_core::document::{AreaFill, Layer, LayerId, LayerName, MapDocument, ShapeId};

/// Por que as formas estão desabilitadas na camada ativa.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::map_editing::LayerBlock;
///
/// assert_ne!(Some(LayerBlock::NoLayer), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayerBlock {
    /// O mapa não tem camada.
    NoLayer,
    /// A camada ativa está travada.
    Locked {
        /// O nome da camada.
        name: LayerName,
    },
    /// A camada ativa está oculta.
    Hidden {
        /// O nome da camada.
        name: LayerName,
    },
}

/// O documento aberto no editor com o histórico, a camada ativa, a seleção
/// (só formas da camada ativa) e a revisão (sobe a cada mudança do documento).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::map_editing::MapEditing;
/// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
///
/// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
/// assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
/// assert_eq!(editing.revision(), 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct MapEditing {
    document: MapDocument,
    history: History,
    active_layer: Option<LayerId>,
    selection: Vec<ShapeId>,
    revision: u64,
}

impl MapEditing {
    /// Abre o documento com a camada de cima ativa (sem camada, nenhuma),
    /// seleção vazia, revisão 0 e histórico de [`daidalos_core::commands::HISTORY_LIMIT`] passos.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(editing.selection().is_empty() && !editing.can_undo());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn new(document: MapDocument) -> Self {
        let active_layer = fallback_layer(&document, None);
        Self {
            document,
            history: History::default(),
            active_layer,
            selection: Vec::new(),
            revision: 0,
        }
    }

    /// O documento como está agora.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert_eq!(editing.document().name().as_str(), "Cripta");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn document(&self) -> &MapDocument {
        &self.document
    }

    /// A camada onde se desenha e seleciona; `None` sem camada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn active_layer(&self) -> Option<LayerId> {
        self.active_layer
    }

    /// As formas selecionadas, todas da camada ativa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(editing.selection().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn selection(&self) -> &[ShapeId] {
        &self.selection
    }

    /// Quantas vezes o documento mudou desde que abriu (o autosave vigia).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert_eq!(editing.revision(), 0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Se há passo para desfazer.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// assert!(!MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?)).can_undo());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Se há passo para refazer.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// assert!(!MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?)).can_redo());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Aplica o comando como um passo do histórico e ajusta camada ativa e
    /// seleção.
    ///
    /// # Errors
    ///
    /// O [`CommandError`] do comando; nada muda (nem a revisão).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::commands::EditCommand;
    /// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
    ///
    /// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// editing.execute(EditCommand::SetLayerLocked { id: LayerId::FIRST, locked: true })?;
    /// assert_eq!((editing.revision(), editing.can_undo()), (1, true));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn execute(&mut self, command: EditCommand) -> Result<(), CommandError> {
        let active_index = self.active_index();
        self.history.execute(&mut self.document, command)?;
        self.after_change(active_index);
        Ok(())
    }

    /// Desfaz o último passo; `Ok(false)` sem passo (nada muda).
    ///
    /// # Errors
    ///
    /// O [`CommandError`] do inverso; nada muda.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(!editing.undo()?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn undo(&mut self) -> Result<bool, CommandError> {
        self.step(History::undo)
    }

    /// Refaz o último passo desfeito; `Ok(false)` sem passo (nada muda).
    ///
    /// # Errors
    ///
    /// O [`CommandError`] do comando refeito; nada muda.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(!editing.redo()?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn redo(&mut self) -> Result<bool, CommandError> {
        self.step(History::redo)
    }

    /// Torna a camada ativa e limpa a seleção; id que não existe é ignorado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
    /// use uuid::Uuid;
    ///
    /// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// editing.set_active_layer(LayerId::from_uuid(Uuid::from_u128(99)));
    /// assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn set_active_layer(&mut self, id: LayerId) {
        if self.document.layer(id).is_none() {
            return;
        }
        self.active_layer = Some(id);
        self.selection.clear();
    }

    /// Troca a seleção pelos ids que são formas da camada ativa (os outros
    /// são ignorados, os repetidos contam uma vez).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument, ShapeId};
    /// use uuid::Uuid;
    ///
    /// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// editing.select(vec![ShapeId::from_uuid(Uuid::from_u128(5))]);
    /// assert!(editing.selection().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn select(&mut self, ids: Vec<ShapeId>) {
        self.selection.clear();
        for id in ids {
            if !self.selection.contains(&id) {
                self.selection.push(id);
            }
        }
        self.keep_selection_in_active_layer();
    }

    /// Esvazia a seleção.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// editing.clear_selection();
    /// assert!(editing.selection().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Por que não dá para desenhar nem selecionar na camada ativa; `None`
    /// quando dá. Travada vence oculta.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert_eq!(editing.active_layer_block(), None);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn active_layer_block(&self) -> Option<LayerBlock> {
        let Some(layer) = self.active_layer_ref() else {
            return Some(LayerBlock::NoLayer);
        };
        let name = layer.name().clone();
        if layer.locked() {
            return Some(LayerBlock::Locked { name });
        }
        (!layer.visible()).then_some(LayerBlock::Hidden { name })
    }

    fn step(
        &mut self,
        move_in_history: fn(&mut History, &mut MapDocument) -> Result<bool, CommandError>,
    ) -> Result<bool, CommandError> {
        let active_index = self.active_index();
        let moved = move_in_history(&mut self.history, &mut self.document)?;
        if moved {
            self.after_change(active_index);
        }
        Ok(moved)
    }

    fn after_change(&mut self, active_index: Option<usize>) {
        self.revision += 1;
        if self.active_layer_ref().is_none() {
            self.active_layer = fallback_layer(&self.document, active_index);
        }
        self.keep_selection_in_active_layer();
    }

    fn keep_selection_in_active_layer(&mut self) {
        let Some(layer) = self.active_layer_ref() else {
            self.selection.clear();
            return;
        };
        let present: Vec<ShapeId> = layer.shapes().iter().map(AreaFill::id).collect();
        self.selection.retain(|id| present.contains(id));
    }

    fn active_layer_ref(&self) -> Option<&Layer> {
        self.active_layer.and_then(|id| self.document.layer(id))
    }

    fn active_index(&self) -> Option<usize> {
        let id = self.active_layer?;
        self.document
            .layers()
            .iter()
            .position(|layer| layer.id() == id)
    }
}

/// A camada que assume quando a ativa some: a de baixo da posição que ela
/// tinha (a de cima, se era a primeira); sem posição, a de cima de todas.
fn fallback_layer(document: &MapDocument, vanished_index: Option<usize>) -> Option<LayerId> {
    let layers = document.layers();
    let top = layers.len().checked_sub(1)?;
    let index = vanished_index.map_or(top, |index| index.saturating_sub(1).min(top));
    layers.get(index).map(Layer::id)
}

#[cfg(test)]
mod tests;
