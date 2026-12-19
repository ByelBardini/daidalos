//! As operações de iluminação. Luz, área e nota (`note_commands`) têm as
//! mesmas quatro, escritas uma vez sobre [`LightingItem`]; cada uma devolve o inverso e confere tudo
//! (camada, tipo, trava, ids, posições) antes de mexer: recusada, o documento
//! fica como estava.

use std::collections::HashSet;
use std::hash::Hash;

use uuid::Uuid;

use super::layer_commands::existing_layer_mut;
use super::{CommandError, EditCommand};
use crate::document::{
    AreaId, Layer, LayerId, LightArea, LightId, LightingSettings, MapDocument, PointLight,
};

/// O que é editado por id dentro de uma camada: luz, área e nota.
pub(super) trait LightingItem: Sized {
    type Id: Copy + Eq + Hash;

    /// O tipo de camada em que o item mora, como o `WrongLayerKind` o cita.
    const LAYER_KIND: &'static str;

    fn id(&self) -> Self::Id;
    fn all(layer: &Layer) -> &[Self];
    fn all_mut(layer: &mut Layer) -> Option<&mut Vec<Self>>;
    fn uuid(id: Self::Id) -> Uuid;
    fn not_found(id: Self::Id) -> CommandError;
    fn removal(layer: LayerId, ids: Vec<Self::Id>) -> EditCommand;
    fn restoring(layer: LayerId, items: Vec<(usize, Self)>) -> EditCommand;
    fn replacing(layer: LayerId, items: Vec<Self>) -> EditCommand;
}

impl LightingItem for PointLight {
    type Id = LightId;

    const LAYER_KIND: &'static str = "lighting";

    fn id(&self) -> LightId {
        self.id
    }

    fn all(layer: &Layer) -> &[Self] {
        layer.lights()
    }

    fn all_mut(layer: &mut Layer) -> Option<&mut Vec<Self>> {
        layer.lights_mut()
    }

    fn uuid(id: LightId) -> Uuid {
        id.as_uuid()
    }

    fn not_found(id: LightId) -> CommandError {
        CommandError::LightNotFound { id }
    }

    fn removal(layer: LayerId, ids: Vec<LightId>) -> EditCommand {
        EditCommand::RemoveLights { layer, ids }
    }

    fn restoring(layer: LayerId, lights: Vec<(usize, Self)>) -> EditCommand {
        EditCommand::RestoreLights { layer, lights }
    }

    fn replacing(layer: LayerId, lights: Vec<Self>) -> EditCommand {
        EditCommand::ReplaceLights { layer, lights }
    }
}

impl LightingItem for LightArea {
    type Id = AreaId;

    const LAYER_KIND: &'static str = "lighting";

    fn id(&self) -> AreaId {
        self.id
    }

    fn all(layer: &Layer) -> &[Self] {
        layer.areas()
    }

    fn all_mut(layer: &mut Layer) -> Option<&mut Vec<Self>> {
        layer.areas_mut()
    }

    fn uuid(id: AreaId) -> Uuid {
        id.as_uuid()
    }

    fn not_found(id: AreaId) -> CommandError {
        CommandError::AreaNotFound { id }
    }

    fn removal(layer: LayerId, ids: Vec<AreaId>) -> EditCommand {
        EditCommand::RemoveAreas { layer, ids }
    }

    fn restoring(layer: LayerId, areas: Vec<(usize, Self)>) -> EditCommand {
        EditCommand::RestoreAreas { layer, areas }
    }

    fn replacing(layer: LayerId, areas: Vec<Self>) -> EditCommand {
        EditCommand::ReplaceAreas { layer, areas }
    }
}

pub(super) fn set_lighting(document: &mut MapDocument, settings: LightingSettings) -> EditCommand {
    let previous = document.lighting();
    document.set_lighting(settings);
    EditCommand::SetLighting { settings: previous }
}

pub(super) fn add<T: LightingItem>(
    document: &mut MapDocument,
    layer: LayerId,
    items: Vec<T>,
) -> Result<EditCommand, CommandError> {
    editable_mut::<T>(document, layer)?;
    check_new(document, &items)?;
    let ids = items.iter().map(T::id).collect();
    editable_mut::<T>(document, layer)?.extend(items);
    Ok(T::removal(layer, ids))
}

pub(super) fn remove<T: LightingItem>(
    document: &mut MapDocument,
    layer: LayerId,
    ids: &[T::Id],
) -> Result<EditCommand, CommandError> {
    let target = editable_mut::<T>(document, layer)?;
    let mut indices = item_indices(target, ids)?;
    indices.sort_unstable();
    indices.dedup();
    let mut removed: Vec<(usize, T)> = indices
        .into_iter()
        .rev()
        .map(|index| (index, target.remove(index)))
        .collect();
    removed.reverse();
    Ok(T::restoring(layer, removed))
}

pub(super) fn restore<T: LightingItem>(
    document: &mut MapDocument,
    layer: LayerId,
    items: Vec<(usize, T)>,
) -> Result<EditCommand, CommandError> {
    editable_mut::<T>(document, layer)?;
    check_new(document, items.iter().map(|(_, item)| item))?;
    let target = editable_mut::<T>(document, layer)?;
    check_restore_positions(target.len(), &items)?;
    let ids = items.iter().map(|(_, item)| item.id()).collect();
    for (index, item) in items {
        target.insert(index, item);
    }
    Ok(T::removal(layer, ids))
}

pub(super) fn replace<T: LightingItem>(
    document: &mut MapDocument,
    layer: LayerId,
    items: Vec<T>,
) -> Result<EditCommand, CommandError> {
    let ids: Vec<T::Id> = items.iter().map(T::id).collect();
    let target = editable_mut::<T>(document, layer)?;
    let indices = item_indices(target, &ids)?;
    check_distinct::<T>(&ids)?;
    let previous = indices
        .into_iter()
        .zip(items)
        .map(|(index, item)| std::mem::replace(&mut target[index], item))
        .collect();
    Ok(T::replacing(layer, previous))
}

/// Os itens da camada, recusando camada de outro tipo e a travada,
/// nesta ordem.
pub(super) fn editable_mut<T: LightingItem>(
    document: &mut MapDocument,
    id: LayerId,
) -> Result<&mut Vec<T>, CommandError> {
    let layer = existing_layer_mut(document, id)?;
    let wrong_kind = CommandError::WrongLayerKind {
        id,
        expected: T::LAYER_KIND,
    };
    if T::all_mut(layer).is_none() {
        return Err(wrong_kind);
    }
    if layer.locked() {
        return Err(CommandError::LayerLocked { id });
    }
    T::all_mut(layer).ok_or(wrong_kind)
}

/// O documento não abre com id de luz ou de área repetido, então o que entra
/// não pode trazer id já usado em nenhuma camada nem repetir id entre si.
pub(super) fn check_new<'a, T: LightingItem + 'a>(
    document: &MapDocument,
    incoming: impl IntoIterator<Item = &'a T>,
) -> Result<(), CommandError> {
    let layers = document.layers().iter();
    let mut taken: HashSet<T::Id> = layers.flat_map(T::all).map(T::id).collect();
    let repeated = incoming.into_iter().find(|item| !taken.insert(item.id()));
    repeated.map_or(Ok(()), |item| Err(duplicate::<T>(item.id())))
}

fn check_distinct<T: LightingItem>(ids: &[T::Id]) -> Result<(), CommandError> {
    let mut seen = HashSet::new();
    let repeated = ids.iter().find(|&&id| !seen.insert(id));
    repeated.map_or(Ok(()), |&id| Err(duplicate::<T>(id)))
}

fn duplicate<T: LightingItem>(id: T::Id) -> CommandError {
    CommandError::DuplicateId { id: T::uuid(id) }
}

/// A posição de cada id na camada, na ordem pedida; o primeiro id que não
/// está na camada recusa tudo.
pub(super) fn item_indices<T: LightingItem>(
    items: &[T],
    ids: &[T::Id],
) -> Result<Vec<usize>, CommandError> {
    ids.iter()
        .map(|&id| {
            let position = items.iter().position(|item| item.id() == id);
            position.ok_or_else(|| T::not_found(id))
        })
        .collect()
}

/// Cada item entra na posição dele com os anteriores já inseridos: a faixa do
/// n-ésimo é `0..=` tamanho de antes + n.
fn check_restore_positions<T>(len: usize, items: &[(usize, T)]) -> Result<(), CommandError> {
    for (inserted, &(index, _)) in items.iter().enumerate() {
        let len = len + inserted;
        if index > len {
            return Err(CommandError::IndexOutOfRange { index, len });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
