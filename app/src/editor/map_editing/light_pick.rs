//! As luzes e áreas selecionadas na camada ativa.

use daidalos_core::document::{Layer, LightArea, PointLight};

use super::MapEditing;
use crate::editor::light_selection::LightingPick;

impl LightingPick {
    /// Esquece o que não está em `layer`.
    pub(super) fn retain_in(&mut self, layer: &Layer) {
        let lights = layer.lights();
        self.lights
            .retain(|id| lights.iter().any(|light| light.id == *id));
        let areas = layer.areas();
        self.areas
            .retain(|id| areas.iter().any(|area| area.id == *id));
    }
}

impl MapEditing {
    /// As luzes e áreas selecionadas, todas da camada ativa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(editing.lighting_selection().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn lighting_selection(&self) -> &LightingPick {
        &self.lighting_selection
    }

    /// Troca a seleção de luzes e áreas pelo que existe na camada ativa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::light_selection::LightingPick;
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, LightId, MapDocument};
    /// use uuid::Uuid;
    ///
    /// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// let lights = vec![LightId::from_uuid(Uuid::nil())];
    /// editing.select_lighting(LightingPick { lights, areas: Vec::new() });
    /// assert!(editing.lighting_selection().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn select_lighting(&mut self, pick: LightingPick) {
        self.lighting_selection = pick;
        self.keep_selection_in_active_layer();
    }

    /// Os pontos de luz da camada ativa (vazio nas outras ou sem camada).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(editing.active_lights().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn active_lights(&self) -> &[PointLight] {
        self.active_layer_ref().map_or(&[], Layer::lights)
    }

    /// As áreas de luz da camada ativa (vazio nas outras ou sem camada).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::MapEditing;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
    /// assert!(editing.active_areas().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn active_areas(&self) -> &[LightArea] {
        self.active_layer_ref().map_or(&[], Layer::areas)
    }
}
