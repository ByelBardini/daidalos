//! A área de transferência do editor, sem UI: copiar e recortar a seleção,
//! colar no ponto ou deslocado, na camada que serve. Vive na memória do app;
//! quem guarda e quem chama é a tela.

use daidalos_core::commands::{CommandError, EditCommand};
use daidalos_core::document::{
    AreaFill, LayerId, LightArea, Note, NoteId, ObjectId, OpeningKind, OpeningSprite, OpeningWidth,
    PlacedObject, PointLight, ShapeId, Wall,
};
use daidalos_core::geometry::WorldPoint;
use thiserror::Error;

use crate::editor::light_selection::LightingPick;
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::editor::wall_selection::WallSelection;

mod copy;
mod paste;
mod regroup;
#[cfg(test)]
mod tests;

pub use copy::{copy, cut};
pub use paste::paste;
pub(crate) use regroup::regrouped;

/// O que foi copiado, na ordem de desenho.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::Clipboard;
///
/// assert_eq!(Clipboard::default(), Clipboard::Empty);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Clipboard {
    /// Nada copiado ainda.
    #[default]
    Empty,
    /// Objetos.
    Objects(Vec<PlacedObject>),
    /// Formas do Chão.
    Shapes(Vec<AreaFill>),
    /// Paredes, com as próprias aberturas.
    Walls(Vec<Wall>),
    /// Uma porta ou janela sozinha.
    Opening {
        /// Porta ou janela.
        kind: OpeningKind,
        /// A largura do vão.
        width: OpeningWidth,
        /// O desenho.
        sprite: OpeningSprite,
        /// Porta aberta.
        open: bool,
        /// Espelho ao longo da parede.
        flip_x: bool,
        /// Espelho através da parede.
        flip_y: bool,
    },
    /// Luzes e áreas.
    Lighting {
        /// Os pontos de luz.
        lights: Vec<PointLight>,
        /// As áreas.
        areas: Vec<LightArea>,
    },
    /// Uma nota do mestre.
    Note(Note),
}

/// Por que a seleção não foi copiada.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::CopyRefusal;
///
/// let refusal = CopyRefusal::ManyOpenings { count: 2 };
/// assert!(refusal.to_string().contains("got 2"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CopyRefusal {
    /// Várias aberturas sem parede selecionada.
    #[error("only one door or window can be copied without its wall, got {count}")]
    ManyOpenings {
        /// Quantas estão selecionadas.
        count: usize,
    },
}

/// Onde o conteúdo colado entra.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::Placement;
///
/// assert_ne!(Placement::Offset(0.5, 0.5), Placement::Offset(0.0, 0.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// O centro da caixa do conjunto vai a `at`; com `snap`, o deslocamento é
    /// arredondado a meia célula.
    Centered {
        /// O ponto do cursor (ou o centro da vista).
        at: WorldPoint,
        /// O snap do rodapé.
        snap: bool,
    },
    /// Deslocado do original, em células (o Ctrl+D).
    Offset(f32, f32),
}

/// Por que nada foi colado.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::PasteRefusal;
/// use daidalos_app::editor::map_editing::LayerKind;
///
/// let refusal = PasteRefusal::NoLayer(LayerKind::Walls);
/// assert!(refusal.to_string().contains("Walls"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PasteRefusal {
    /// A área de transferência está vazia.
    #[error("clipboard is empty, expected copied content")]
    Nothing,
    /// Nenhuma camada do tipo está visível e destravada.
    #[error("no visible and unlocked layer of kind {0:?}")]
    NoLayer(LayerKind),
    /// Porta ou janela sem parede sob o ponto.
    #[error("no wall under the point for the door or window")]
    NoWall,
    /// A porta ou janela não cabe no trecho.
    #[error("the door or window does not fit on that wall segment")]
    NoRoom,
    /// Algum item ficaria fora do mundo.
    #[error("pasted content would lie outside the world, expected finite coordinates")]
    OutOfWorld,
}

/// Os colados, para ficarem selecionados.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::PasteSelection;
///
/// let none = PasteSelection::Objects(Vec::new());
/// assert_ne!(none, PasteSelection::Shapes(Vec::new()));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum PasteSelection {
    /// Formas.
    Shapes(Vec<ShapeId>),
    /// Paredes ou uma abertura.
    Walls(WallSelection),
    /// Objetos.
    Objects(Vec<ObjectId>),
    /// Luzes e áreas.
    Lighting(LightingPick),
    /// Uma nota.
    Note(NoteId),
}

/// A colagem pronta: a camada de destino, um passo de undo e a seleção nova.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::{Paste, PasteSelection};
/// use daidalos_app::editor::map_editing::MapEditing;
/// use daidalos_core::commands::EditCommand;
/// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
///
/// let mut editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
/// let paste = Paste {
///     layer: LayerId::FIRST,
///     command: EditCommand::Batch(Vec::new()),
///     select: PasteSelection::Shapes(Vec::new()),
/// };
/// paste.apply(&mut editing)?;
/// assert_eq!(editing.active_layer(), Some(LayerId::FIRST));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Paste {
    /// A camada de destino.
    pub layer: LayerId,
    /// Um passo de undo.
    pub command: EditCommand,
    /// Os colados.
    pub select: PasteSelection,
}

impl Paste {
    /// Torna a camada de destino ativa, aplica o comando e seleciona os
    /// colados.
    ///
    /// # Errors
    ///
    /// O [`CommandError`] do comando; o documento não muda.
    pub fn apply(self, editing: &mut MapEditing) -> Result<(), CommandError> {
        editing.set_active_layer(self.layer);
        editing.execute(self.command)?;
        match self.select {
            PasteSelection::Shapes(ids) => editing.select(ids),
            PasteSelection::Walls(walls) => editing.select_walls(walls),
            PasteSelection::Objects(ids) => editing.select_objects(ids),
            PasteSelection::Lighting(pick) => editing.select_lighting(pick),
            PasteSelection::Note(id) => editing.select_note(id),
        }
        Ok(())
    }
}
