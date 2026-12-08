//! As operações de objeto. Cada uma devolve o seu inverso e confere tudo
//! (camada, tipo, trava, ids, posições) antes de mexer: recusada, o documento
//! fica como estava.

use std::collections::HashSet;

use super::layer_commands::existing_layer_mut;
use super::{CommandError, EditCommand};
use crate::document::{Layer, LayerContent, LayerId, MapDocument, ObjectId, PlacedObject};

pub(super) fn add_objects(
    document: &mut MapDocument,
    layer: LayerId,
    objects: Vec<PlacedObject>,
) -> Result<EditCommand, CommandError> {
    check_editable(document, layer)?;
    check_new_objects(document, &objects)?;
    let ids = objects.iter().map(|object| object.id).collect();
    editable_objects_mut(document, layer)?.extend(objects);
    Ok(EditCommand::RemoveObjects { layer, ids })
}

pub(super) fn remove_objects(
    document: &mut MapDocument,
    layer: LayerId,
    ids: &[ObjectId],
) -> Result<EditCommand, CommandError> {
    let objects = editable_objects_mut(document, layer)?;
    let mut indices = object_indices(objects, ids)?;
    indices.sort_unstable();
    indices.dedup();
    let mut removed: Vec<(usize, PlacedObject)> = indices
        .into_iter()
        .rev()
        .map(|index| (index, objects.remove(index)))
        .collect();
    removed.reverse();
    Ok(EditCommand::RestoreObjects {
        layer,
        objects: removed,
    })
}

pub(super) fn restore_objects(
    document: &mut MapDocument,
    layer: LayerId,
    objects: Vec<(usize, PlacedObject)>,
) -> Result<EditCommand, CommandError> {
    check_editable(document, layer)?;
    check_new_objects(document, objects.iter().map(|(_, object)| object))?;
    let target = editable_objects_mut(document, layer)?;
    check_restore_indices(target.len(), &objects)?;
    let ids = objects.iter().map(|(_, object)| object.id).collect();
    for (index, object) in objects {
        target.insert(index, object);
    }
    Ok(EditCommand::RemoveObjects { layer, ids })
}

pub(super) fn arrange_objects(
    document: &mut MapDocument,
    layer: LayerId,
    mut order: Vec<(usize, ObjectId)>,
) -> Result<EditCommand, CommandError> {
    let target = editable_objects_mut(document, layer)?;
    let ids: Vec<ObjectId> = order.iter().map(|&(_, id)| id).collect();
    let mut previous: Vec<(usize, ObjectId)> = object_indices(target, &ids)?
        .into_iter()
        .zip(ids.iter().copied())
        .collect();
    check_distinct(&ids)?;
    order.sort_unstable_by_key(|&(index, _)| index);
    check_arrange_indices(target.len(), &order)?;
    previous.sort_unstable_by_key(|&(index, _)| index);
    reinsert(target, &previous, &order);
    Ok(EditCommand::ArrangeObjects {
        layer,
        order: previous,
    })
}

/// Tira os objetos de `from` (do maior índice para o menor) e os põe em `to`.
fn reinsert(target: &mut Vec<PlacedObject>, from: &[(usize, ObjectId)], to: &[(usize, ObjectId)]) {
    let mut moved: Vec<PlacedObject> = from
        .iter()
        .rev()
        .map(|&(index, _)| target.remove(index))
        .collect();
    for &(index, id) in to {
        if let Some(found) = moved.iter().position(|object| object.id == id) {
            target.insert(index, moved.swap_remove(found));
        }
    }
}

/// Posições distintas e dentro da camada, já em ordem crescente.
fn check_arrange_indices(len: usize, order: &[(usize, ObjectId)]) -> Result<(), CommandError> {
    let mut lowest = 0;
    for &(index, _) in order {
        if index < lowest || index >= len {
            return Err(CommandError::ObjectPositionOutOfRange { index, len });
        }
        lowest = index + 1;
    }
    Ok(())
}

pub(super) fn replace_objects(
    document: &mut MapDocument,
    layer: LayerId,
    objects: Vec<PlacedObject>,
) -> Result<EditCommand, CommandError> {
    let ids: Vec<ObjectId> = objects.iter().map(|object| object.id).collect();
    let target = editable_objects_mut(document, layer)?;
    let indices = object_indices(target, &ids)?;
    check_distinct(&ids)?;
    let previous = indices
        .into_iter()
        .zip(objects)
        .map(|(index, object)| std::mem::replace(&mut target[index], object))
        .collect();
    Ok(EditCommand::ReplaceObjects {
        layer,
        objects: previous,
    })
}

/// O documento não abre com id de objeto repetido, então os objetos que entram
/// não podem trazer id já usado nem repetir id entre si.
pub(super) fn check_new_objects<'a>(
    document: &MapDocument,
    incoming: impl IntoIterator<Item = &'a PlacedObject>,
) -> Result<(), CommandError> {
    let mut taken: HashSet<ObjectId> = (document.layers().iter())
        .flat_map(Layer::objects)
        .map(|object| object.id)
        .collect();
    let repeated = incoming.into_iter().find(|object| !taken.insert(object.id));
    repeated.map_or(Ok(()), |object| Err(duplicate(object.id)))
}

fn check_distinct(ids: &[ObjectId]) -> Result<(), CommandError> {
    let mut seen = HashSet::new();
    let repeated = ids.iter().find(|&&id| !seen.insert(id));
    repeated.map_or(Ok(()), |&id| Err(duplicate(id)))
}

fn duplicate(id: ObjectId) -> CommandError {
    CommandError::DuplicateId { id: id.as_uuid() }
}

/// Os objetos da camada, recusando camada de outro tipo e a travada, nesta
/// ordem.
fn editable_objects_mut(
    document: &mut MapDocument,
    id: LayerId,
) -> Result<&mut Vec<PlacedObject>, CommandError> {
    let layer = existing_layer_mut(document, id)?;
    let wrong_kind = CommandError::WrongLayerKind {
        id,
        expected: "objects",
    };
    if !matches!(layer.content(), LayerContent::Objects { .. }) {
        return Err(wrong_kind);
    }
    if layer.locked() {
        return Err(CommandError::LayerLocked { id });
    }
    layer.objects_mut().ok_or(wrong_kind)
}

fn check_editable(document: &mut MapDocument, id: LayerId) -> Result<(), CommandError> {
    editable_objects_mut(document, id).map(|_| ())
}

/// A posição de cada id na camada, na ordem pedida; o primeiro id que não
/// está na camada recusa tudo.
fn object_indices(objects: &[PlacedObject], ids: &[ObjectId]) -> Result<Vec<usize>, CommandError> {
    ids.iter()
        .map(|&id| {
            objects
                .iter()
                .position(|object| object.id == id)
                .ok_or(CommandError::ObjectNotFound { id })
        })
        .collect()
}

/// Cada objeto entra na posição dele com os anteriores já inseridos: a faixa
/// do n-ésimo é `0..=` tamanho de antes + n.
fn check_restore_indices(
    len: usize,
    objects: &[(usize, PlacedObject)],
) -> Result<(), CommandError> {
    for (inserted, &(index, _)) in objects.iter().enumerate() {
        let len = len + inserted;
        if index > len {
            return Err(CommandError::IndexOutOfRange { index, len });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
