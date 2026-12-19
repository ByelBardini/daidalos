//! As ações sobre os objetos selecionados: espelhar, duplicar e apagar.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, ObjectId, PlacedObject};
use dioxus::prelude::{Key, Modifiers};

use super::{ObjectLayerSelection, shifted};
use crate::editor::clipboard::regrouped;
use crate::editor::object_placing::Mirror;
use crate::services::IdSource;

/// O deslocamento das cópias do Ctrl+D, em células, nos dois eixos.
const COPY_OFFSET: f32 = 0.5;

/// Uma ação sobre os selecionados (barra e teclado).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::ObjectAction;
/// use dioxus::prelude::{Key, Modifiers};
///
/// let ctrl_d = Key::Character("d".to_owned());
/// let action = ObjectAction::from_key(&ctrl_d, Modifiers::CONTROL);
/// assert_eq!(action, Some(ObjectAction::Duplicate));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectAction {
    /// Vira cada um no lugar.
    Mirror(Mirror),
    /// Copia deslocado de meia célula e seleciona as cópias.
    Duplicate,
    /// Apaga.
    Delete,
    /// Passa a ser desenhado por cima dos outros da camada.
    BringToFront,
    /// Passa a ser desenhado por baixo dos outros da camada.
    SendToBack,
}

/// O comando de uma ação e a seleção que fica depois dele (`None`: a mesma).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::object_selection::ObjectEdit;
/// use daidalos_core::commands::EditCommand;
/// use daidalos_core::document::LayerId;
///
/// let command = EditCommand::RemoveObjects { layer: LayerId::FIRST, ids: Vec::new() };
/// assert!(ObjectEdit { command, select: None }.select.is_none());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectEdit {
    /// Um passo de undo.
    pub command: EditCommand,
    /// A seleção nova.
    pub select: Option<Vec<ObjectId>>,
}

impl ObjectAction {
    /// `X` e `Y` espelham; `]` e `[` mudam a ordem; Ctrl+D duplica. Del segue o caminho da seleção.
    #[must_use]
    pub fn from_key(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let Key::Character(text) = key else {
            return None;
        };
        let command = modifiers.intersects(Modifiers::CONTROL | Modifiers::META);
        if modifiers.contains(Modifiers::ALT) {
            return None;
        }
        match text.to_ascii_lowercase().as_str() {
            "d" if command => Some(Self::Duplicate),
            "x" if !command => Some(Self::Mirror(Mirror::Horizontal)),
            "y" if !command => Some(Self::Mirror(Mirror::Vertical)),
            "]" if !command => Some(Self::BringToFront),
            "[" if !command => Some(Self::SendToBack),
            _ => None,
        }
    }

    /// O comando sobre os selecionados de `layer`; sem seleção (ou duplicar
    /// sem `ids`), `None`.
    #[must_use]
    pub fn edit(
        self,
        layer_id: LayerId,
        layer: ObjectLayerSelection<'_>,
        ids: Option<&dyn IdSource>,
    ) -> Option<ObjectEdit> {
        layer.chosen().next()?;
        match self {
            Self::Mirror(axis) => Some(mirrored(layer_id, layer, axis)),
            Self::Duplicate => Some(duplicated(layer_id, layer, ids?)),
            Self::BringToFront => arranged(layer_id, layer, true),
            Self::SendToBack => arranged(layer_id, layer, false),
            Self::Delete => Some(ObjectEdit {
                command: EditCommand::RemoveObjects {
                    layer: layer_id,
                    ids: layer.chosen().map(|object| object.id).collect(),
                },
                select: Some(Vec::new()),
            }),
        }
    }
}

/// Os escolhidos vão para o topo (ou o fundo) sem trocar de ordem entre si;
/// quem já está lá não gera passo de undo.
fn arranged(layer_id: LayerId, layer: ObjectLayerSelection<'_>, front: bool) -> Option<ObjectEdit> {
    let chosen: Vec<ObjectId> = layer.chosen().map(|object| object.id).collect();
    let first = if front {
        layer.objects.len().saturating_sub(chosen.len())
    } else {
        0
    };
    let there = layer.objects.iter().skip(first).take(chosen.len());
    if there.map(|object| object.id).eq(chosen.iter().copied()) {
        return None;
    }
    let order = (first..).zip(chosen).collect();
    Some(ObjectEdit {
        command: EditCommand::ArrangeObjects {
            layer: layer_id,
            order,
        },
        select: None,
    })
}

fn mirrored(layer_id: LayerId, layer: ObjectLayerSelection<'_>, axis: Mirror) -> ObjectEdit {
    let objects = layer
        .chosen()
        .map(|object| {
            let mut next = object.clone();
            match axis {
                Mirror::Horizontal => next.flip_x = !next.flip_x,
                Mirror::Vertical => next.flip_y = !next.flip_y,
            }
            next
        })
        .collect();
    ObjectEdit {
        command: EditCommand::ReplaceObjects {
            layer: layer_id,
            objects,
        },
        select: None,
    }
}

fn duplicated(
    layer_id: LayerId,
    layer: ObjectLayerSelection<'_>,
    ids: &dyn IdSource,
) -> ObjectEdit {
    let old: Vec<_> = layer.chosen().map(|object| object.group).collect();
    let objects: Vec<PlacedObject> = layer
        .chosen()
        .zip(regrouped(&old, ids))
        .map(|(object, group)| PlacedObject {
            id: ids.object_id(),
            group,
            ..shifted(object, (COPY_OFFSET, COPY_OFFSET))
        })
        .collect();
    ObjectEdit {
        select: Some(objects.iter().map(|object| object.id).collect()),
        command: EditCommand::AddObjects {
            layer: layer_id,
            objects,
        },
    }
}
