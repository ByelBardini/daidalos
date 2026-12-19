//! As operações de parede. Cada uma devolve o seu inverso e confere tudo
//! (camada, tipo, trava, ids, posições) antes de mexer: recusada, o documento
//! fica como estava.

use std::collections::HashSet;

use uuid::Uuid;

use super::layer_commands::existing_layer_mut;
use super::shape_commands::arrange::arrange;
use super::{CommandError, EditCommand};
use crate::document::{Layer, LayerContent, LayerId, MapDocument, Wall, WallId};

pub(super) fn add_wall(
    document: &mut MapDocument,
    layer: LayerId,
    wall: Wall,
) -> Result<EditCommand, CommandError> {
    check_editable(document, layer)?;
    check_new_walls(document, &[], &[&wall])?;
    let id = wall.id();
    editable_walls_mut(document, layer)?.push(wall);
    Ok(EditCommand::RemoveWalls {
        layer,
        ids: vec![id],
    })
}

pub(super) fn remove_walls(
    document: &mut MapDocument,
    layer: LayerId,
    ids: &[WallId],
) -> Result<EditCommand, CommandError> {
    let walls = editable_walls_mut(document, layer)?;
    let mut indices = wall_indices(walls, ids)?;
    indices.sort_unstable();
    indices.dedup();
    let mut removed: Vec<(usize, Wall)> = indices
        .into_iter()
        .rev()
        .map(|index| (index, walls.remove(index)))
        .collect();
    removed.reverse();
    Ok(EditCommand::RestoreWalls {
        layer,
        walls: removed,
    })
}

pub(super) fn restore_walls(
    document: &mut MapDocument,
    layer: LayerId,
    walls: Vec<(usize, Wall)>,
) -> Result<EditCommand, CommandError> {
    check_editable(document, layer)?;
    let incoming: Vec<&Wall> = walls.iter().map(|(_, wall)| wall).collect();
    check_new_walls(document, &[], &incoming)?;
    let target = editable_walls_mut(document, layer)?;
    check_restore_indices(target.len(), &walls)?;
    let ids = walls.iter().map(|(_, wall)| wall.id()).collect();
    for (index, wall) in walls {
        target.insert(index, wall);
    }
    Ok(EditCommand::RemoveWalls { layer, ids })
}

pub(super) fn replace_walls(
    document: &mut MapDocument,
    layer: LayerId,
    walls: Vec<Wall>,
) -> Result<EditCommand, CommandError> {
    let ids: Vec<WallId> = walls.iter().map(Wall::id).collect();
    let indices = wall_indices(editable_walls_mut(document, layer)?, &ids)?;
    let incoming: Vec<&Wall> = walls.iter().collect();
    check_new_walls(document, &ids, &incoming)?;
    let target = editable_walls_mut(document, layer)?;
    let previous = indices
        .into_iter()
        .zip(walls)
        .map(|(index, wall)| std::mem::replace(&mut target[index], wall))
        .collect();
    Ok(EditCommand::ReplaceWalls {
        layer,
        walls: previous,
    })
}

pub(super) fn arrange_walls(
    document: &mut MapDocument,
    layer: LayerId,
    order: Vec<(usize, WallId)>,
) -> Result<EditCommand, CommandError> {
    let previous = arrange(editable_walls_mut(document, layer)?, order)?;
    Ok(EditCommand::ArrangeWalls {
        layer,
        order: previous,
    })
}

/// Os comandos de forma só valem na camada de Chão: numa de outro tipo a forma
/// sumiria em silêncio.
pub(super) fn ensure_floor(document: &mut MapDocument, id: LayerId) -> Result<(), CommandError> {
    match existing_layer_mut(document, id)?.content() {
        LayerContent::Floor { .. } => Ok(()),
        LayerContent::Walls { .. }
        | LayerContent::Objects { .. }
        | LayerContent::Lighting { .. }
        | LayerContent::Notes { .. } => Err(CommandError::WrongLayerKind {
            id,
            expected: "floor",
        }),
    }
}

/// As paredes da camada, recusando camada de outro tipo e a travada, nesta
/// ordem.
fn editable_walls_mut(
    document: &mut MapDocument,
    id: LayerId,
) -> Result<&mut Vec<Wall>, CommandError> {
    let layer = existing_layer_mut(document, id)?;
    if !matches!(layer.content(), LayerContent::Walls { .. }) {
        return Err(CommandError::WrongLayerKind {
            id,
            expected: "walls",
        });
    }
    if layer.locked() {
        return Err(CommandError::LayerLocked { id });
    }
    layer.walls_mut().ok_or(CommandError::WrongLayerKind {
        id,
        expected: "walls",
    })
}

fn check_editable(document: &mut MapDocument, id: LayerId) -> Result<(), CommandError> {
    editable_walls_mut(document, id).map(|_| ())
}

/// A posição de cada id na camada, na ordem pedida; o primeiro id que não
/// está na camada recusa tudo.
fn wall_indices(walls: &[Wall], ids: &[WallId]) -> Result<Vec<usize>, CommandError> {
    ids.iter()
        .map(|&id| {
            walls
                .iter()
                .position(|wall| wall.id() == id)
                .ok_or(CommandError::WallNotFound { id })
        })
        .collect()
}

/// O documento não abre com id de parede ou de abertura repetido, então as
/// paredes que entram não podem trazer id já usado fora das `replaced` (as
/// que elas substituem) nem repetir id entre si.
fn check_new_walls(
    document: &MapDocument,
    replaced: &[WallId],
    incoming: &[&Wall],
) -> Result<(), CommandError> {
    let kept = || {
        (document.layers().iter())
            .flat_map(Layer::walls)
            .filter(|wall| !replaced.contains(&wall.id()))
    };
    let mut wall_ids: HashSet<Uuid> = kept().map(|wall| wall.id().as_uuid()).collect();
    let mut opening_ids: HashSet<Uuid> = kept().flat_map(opening_uuids).collect();
    for wall in incoming {
        let repeated = repeated_id(wall, &mut wall_ids, &mut opening_ids);
        if let Some(id) = repeated {
            return Err(CommandError::DuplicateId { id });
        }
    }
    Ok(())
}

fn opening_uuids(wall: &Wall) -> Vec<Uuid> {
    (wall.openings().iter())
        .map(|opening| opening.id.as_uuid())
        .collect()
}

/// O primeiro id da parede (ela mesma ou uma abertura) que já estava
/// tomado; os ids novos ficam anotados nos conjuntos.
fn repeated_id(
    wall: &Wall,
    wall_ids: &mut HashSet<Uuid>,
    opening_ids: &mut HashSet<Uuid>,
) -> Option<Uuid> {
    let id = wall.id().as_uuid();
    if !wall_ids.insert(id) {
        return Some(id);
    }
    opening_uuids(wall)
        .into_iter()
        .find(|&opening| !opening_ids.insert(opening))
}

/// Cada parede entra na posição dela com as anteriores já inseridas: a
/// faixa da n-ésima é `0..=` tamanho de antes + n.
fn check_restore_indices(len: usize, walls: &[(usize, Wall)]) -> Result<(), CommandError> {
    for (inserted, &(index, _)) in walls.iter().enumerate() {
        let len = len + inserted;
        if index > len {
            return Err(CommandError::IndexOutOfRange { index, len });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
