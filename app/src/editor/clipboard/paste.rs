use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Layer, LayerId, Opening, OpeningKind, OpeningWidth};
use daidalos_core::geometry::WorldPoint;

use super::{Clipboard, Paste, PasteRefusal, PasteSelection, Placement};
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::editor::opening_placing::{PlaceRefusal, place_width};
use crate::editor::wall_selection::WallSelection;
use crate::services::IdSource;

mod items;
mod offset;

/// O comando que põe o copiado na camada que serve, com ids e grupos novos.
///
/// # Errors
///
/// [`PasteRefusal`]; nada é colado.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::clipboard::{Clipboard, PasteRefusal, Placement, paste};
/// use daidalos_app::editor::map_editing::MapEditing;
/// use daidalos_app::services::UuidV7IdSource;
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
/// let pasted = paste(&Clipboard::Empty, &editing, Placement::Offset(0.5, 0.5), &UuidV7IdSource);
/// assert_eq!(pasted, Err(PasteRefusal::Nothing));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn paste(
    clipboard: &Clipboard,
    editing: &MapEditing,
    placement: Placement,
    ids: &dyn IdSource,
) -> Result<Paste, PasteRefusal> {
    let kind = kind_of(clipboard).ok_or(PasteRefusal::Nothing)?;
    let layer = target(editing, kind).ok_or(PasteRefusal::NoLayer(kind))?;
    if let &Clipboard::Opening {
        kind,
        width,
        sprite,
        open,
        flip_x,
        flip_y,
    } = clipboard
    {
        let dress = move |plain| Opening {
            sprite,
            open,
            flip_x,
            flip_y,
            ..plain
        };
        return opening(layer, ((kind, width), dress), placement, ids);
    }
    let delta = offset::delta(clipboard, placement)?;
    let (command, select) = items::added(clipboard, layer.id(), delta, ids)?;
    Ok(Paste {
        layer: layer.id(),
        command,
        select,
    })
}

/// O tipo de camada que o conteúdo pede; `None` vazio.
const fn kind_of(clipboard: &Clipboard) -> Option<LayerKind> {
    match clipboard {
        Clipboard::Empty => None,
        Clipboard::Shapes(_) => Some(LayerKind::Floor),
        Clipboard::Walls(_) | Clipboard::Opening { .. } => Some(LayerKind::Walls),
        Clipboard::Objects(_) => Some(LayerKind::Objects),
        Clipboard::Lighting { .. } => Some(LayerKind::Lighting),
        Clipboard::Note(_) => Some(LayerKind::Notes),
    }
}

/// A ativa, se serve; senão a mais alta que sirva.
fn target(editing: &MapEditing, kind: LayerKind) -> Option<&Layer> {
    let usable =
        |layer: &&Layer| LayerKind::of(layer) == kind && layer.visible() && !layer.locked();
    let active = editing
        .active_layer()
        .and_then(|id: LayerId| editing.document().layer(id));
    active
        .filter(usable)
        .or_else(|| editing.document().layers().iter().rev().find(usable))
}

/// A porta ou janela na parede sob o ponto; deslocada não há ponto.
fn opening(
    layer: &Layer,
    ((kind, width), dress): ((OpeningKind, OpeningWidth), impl Fn(Opening) -> Opening),
    placement: Placement,
    ids: &dyn IdSource,
) -> Result<Paste, PasteRefusal> {
    let Placement::Centered { at, snap } = placement else {
        return Err(PasteRefusal::NoWall);
    };
    let placed = place(layer, at, width, snap)?;
    let id = ids.opening_id();
    let wall = layer.walls().iter().find(|wall| wall.id() == placed.wall);
    let wall = wall.ok_or(PasteRefusal::NoWall)?;
    let wall = wall
        .with_opening_added(dress(placed.span.into_opening(id, kind)))
        .map_err(|_| PasteRefusal::NoRoom)?;
    Ok(Paste {
        layer: layer.id(),
        command: EditCommand::ReplaceWalls {
            layer: layer.id(),
            walls: vec![wall],
        },
        select: PasteSelection::Walls(WallSelection {
            walls: Vec::new(),
            openings: vec![id],
        }),
    })
}

fn place(
    layer: &Layer,
    at: WorldPoint,
    width: OpeningWidth,
    snap: bool,
) -> Result<crate::editor::opening_placing::OpeningPlacement, PasteRefusal> {
    place_width(layer.walls(), at, width, snap).map_err(|refusal| match refusal {
        PlaceRefusal::NoWall => PasteRefusal::NoWall,
        PlaceRefusal::NoRoom => PasteRefusal::NoRoom,
    })
}
