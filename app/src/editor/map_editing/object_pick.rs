//! Os objetos selecionados e o que mantém a seleção dentro da camada ativa.

use daidalos_core::document::{AreaFill, Layer, ObjectId, PlacedObject, ShapeId};

use super::MapEditing;

impl MapEditing {
    /// Os objetos selecionados, todos da camada ativa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(editing.object_selection().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn object_selection(&self) -> &[ObjectId] {
        &self.object_selection
    }

    /// Troca a seleção de objetos pelo que existe na camada ativa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument, ObjectId};
    /// use uuid::Uuid;
    ///
    /// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// editing.select_objects(vec![ObjectId::from_uuid(Uuid::nil())]);
    /// assert!(editing.object_selection().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn select_objects(&mut self, ids: Vec<ObjectId>) {
        self.object_selection = ids;
        self.keep_selection_in_active_layer();
    }

    /// Os objetos da camada ativa (vazio nas outras ou sem camada).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(editing.active_objects().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn active_objects(&self) -> &[PlacedObject] {
        self.active_layer_ref().map_or(&[], Layer::objects)
    }

    pub(super) fn keep_selection_in_active_layer(&mut self) {
        let Some(layer) = self.active_layer.and_then(|id| self.document.layer(id)) else {
            self.clear_selection();
            return;
        };
        let forms = layer.shapes().iter();
        let forms = forms.filter(|item| item.geometry().shape().is_some());
        let shapes: Vec<ShapeId> = forms.map(AreaFill::id).collect();
        self.selection.retain(|id| shapes.contains(id));
        self.wall_selection.retain_in(layer.walls());
        let objects = layer.objects();
        self.object_selection
            .retain(|id| objects.iter().any(|object| object.id == *id));
        self.lighting_selection.retain_in(layer);
        let notes = layer.notes().to_vec();
        self.keep_note_in(&notes);
    }
}
