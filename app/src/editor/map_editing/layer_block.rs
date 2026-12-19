//! O tipo de cada camada e por que as ferramentas ficam desabilitadas nela.

use daidalos_core::document::{Layer, LayerContent, LayerName};

use crate::editor::tool::EditorTool;

/// O tipo de uma camada: o que ela guarda e quais ferramentas aceita.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::map_editing::LayerKind;
/// use daidalos_core::document::{Layer, LayerId, LayerName};
///
/// let walls = Layer::walls_layer(LayerId::SECOND, LayerName::new("Paredes")?);
/// assert_eq!(LayerKind::of(&walls), LayerKind::Walls);
/// # Ok::<(), daidalos_core::document::LayerNameError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    /// Chão: pincel, célula, borracha, retângulo, elipse e polígono.
    Floor,
    /// Paredes: parede, porta e janela.
    Walls,
    /// Objetos: o que se coloca e espalha sobre o mapa.
    Objects,
    /// Iluminação: pontos de luz e áreas claras ou escuras.
    Lighting,
    /// Notas: os lembretes do mestre, fora da imagem dos jogadores.
    Notes,
}

impl LayerKind {
    /// O tipo da camada.
    #[must_use]
    pub const fn of(layer: &Layer) -> Self {
        match layer.content() {
            LayerContent::Floor { .. } => Self::Floor,
            LayerContent::Walls { .. } => Self::Walls,
            LayerContent::Objects { .. } => Self::Objects,
            LayerContent::Lighting { .. } => Self::Lighting,
            LayerContent::Notes { .. } => Self::Notes,
        }
    }

    /// A chave Fluent do nome do tipo no painel Camadas.
    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::Floor => "editor-layers-kind-floor",
            Self::Walls => "editor-layers-kind-walls",
            Self::Objects => "editor-layers-kind-objects",
            Self::Lighting => "editor-layers-kind-lighting",
            Self::Notes => "editor-layers-kind-notes",
        }
    }

    /// O tipo de camada que a ferramenta pede; `None` para Selecionar e Mão.
    /// A Borracha responde Chão só para a barra de ferramentas a desabilitar em
    /// camada travada ou oculta: o `active_layer_block_for` não cobra o tipo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::map_editing::LayerKind;
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(LayerKind::needed_by(EditorTool::Wall), Some(LayerKind::Walls));
    /// assert_eq!(LayerKind::needed_by(EditorTool::Hand), None);
    /// ```
    #[must_use]
    pub const fn needed_by(tool: EditorTool) -> Option<Self> {
        if tool.is_shape() || tool.paint_tool().is_some() {
            Some(Self::Floor)
        } else if tool.is_wall_tool() {
            Some(Self::Walls)
        } else if matches!(tool, EditorTool::ObjectTool | EditorTool::Scatter) {
            Some(Self::Objects)
        } else if matches!(tool, EditorTool::Light | EditorTool::AreaLight) {
            Some(Self::Lighting)
        } else if matches!(tool, EditorTool::Note) {
            Some(Self::Notes)
        } else {
            None
        }
    }
}

/// Por que as ferramentas estão desabilitadas na camada ativa.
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
    /// A camada ativa é de outro tipo que o da ferramenta.
    WrongKind {
        /// O nome da camada.
        name: LayerName,
        /// O tipo de camada que a ferramenta pede.
        needs: LayerKind,
    },
}

#[cfg(test)]
mod tests {
    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{DocumentName, LayerId, MapDocument};
    use uuid::Uuid;

    use super::*;
    use crate::editor::map_editing::MapEditing;

    #[test]
    fn the_note_tool_asks_for_a_notes_layer() {
        assert_eq!(
            LayerKind::needed_by(EditorTool::Note),
            Some(LayerKind::Notes)
        );
    }

    #[test]
    fn painting_and_shapes_ask_for_a_floor_layer() {
        for tool in [
            EditorTool::Brush,
            EditorTool::PaintCell,
            EditorTool::Rectangle,
        ] {
            assert_eq!(
                LayerKind::needed_by(tool),
                Some(LayerKind::Floor),
                "{tool:?}"
            );
        }
    }

    fn one_of_each_kind() -> Vec<Layer> {
        let name = LayerName::new("Camada").unwrap();
        let id = LayerId::from_uuid(Uuid::from_u128(99));
        vec![
            Layer::floor(id, name.clone()),
            Layer::walls_layer(id, name.clone()),
            Layer::objects_layer(id, name.clone()),
            Layer::lighting_layer(id, name.clone()),
            Layer::notes_layer(id, name),
        ]
    }

    fn editing_on(layer: Layer) -> MapEditing {
        let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta").unwrap()));
        let id = layer.id();
        editing
            .execute(EditCommand::AddLayer { layer, index: 1 })
            .unwrap();
        editing.set_active_layer(id);
        editing
    }

    #[test]
    fn the_eraser_passes_on_every_kind_of_layer() {
        for layer in one_of_each_kind() {
            let kind = LayerKind::of(&layer);
            let editing = editing_on(layer);
            assert_eq!(
                editing.active_layer_block_for(EditorTool::Eraser),
                None,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn the_eraser_stays_blocked_on_a_hidden_or_locked_layer() {
        let id = LayerId::from_uuid(Uuid::from_u128(99));
        let name = LayerName::new("Camada").unwrap();
        let hide = EditCommand::SetLayerVisible { id, visible: false };
        let lock = EditCommand::SetLayerLocked { id, locked: true };
        let cases = [
            (hide, LayerBlock::Hidden { name: name.clone() }),
            (lock, LayerBlock::Locked { name }),
        ];
        for (command, expected) in cases {
            for layer in one_of_each_kind() {
                let mut editing = editing_on(layer);
                editing.execute(command.clone()).unwrap();
                assert_eq!(
                    editing.active_layer_block_for(EditorTool::Eraser),
                    Some(expected.clone())
                );
            }
        }
    }

    #[test]
    fn the_eraser_is_still_a_layer_tool_for_the_toolbar_to_disable() {
        assert!(LayerKind::needed_by(EditorTool::Eraser).is_some());
    }
}
