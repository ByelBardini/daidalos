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
    use super::*;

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
            EditorTool::Eraser,
            EditorTool::Rectangle,
        ] {
            assert_eq!(
                LayerKind::needed_by(tool),
                Some(LayerKind::Floor),
                "{tool:?}"
            );
        }
    }
}
