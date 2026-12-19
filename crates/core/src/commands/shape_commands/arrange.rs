//! A mudança de ordem dentro de uma camada, igual para formas, paredes e
//! objetos.

use std::collections::HashSet;

use uuid::Uuid;

use crate::commands::CommandError;
use crate::document::{AreaFill, ObjectId, PlacedObject, ShapeId, Wall, WallId};

/// Um item que tem posição na ordem de desenho da camada.
pub(in crate::commands) trait Arranged {
    type Id: Copy + Eq + std::hash::Hash;
    fn arranged_id(&self) -> Self::Id;
    fn missing(id: Self::Id) -> CommandError;
    fn uuid(id: Self::Id) -> Uuid;
}

impl Arranged for AreaFill {
    type Id = ShapeId;
    fn arranged_id(&self) -> ShapeId {
        self.id()
    }
    fn missing(id: ShapeId) -> CommandError {
        CommandError::ShapeNotFound { id }
    }
    fn uuid(id: ShapeId) -> Uuid {
        id.as_uuid()
    }
}

impl Arranged for Wall {
    type Id = WallId;
    fn arranged_id(&self) -> WallId {
        self.id()
    }
    fn missing(id: WallId) -> CommandError {
        CommandError::WallNotFound { id }
    }
    fn uuid(id: WallId) -> Uuid {
        id.as_uuid()
    }
}

impl Arranged for PlacedObject {
    type Id = ObjectId;
    fn arranged_id(&self) -> ObjectId {
        self.id
    }
    fn missing(id: ObjectId) -> CommandError {
        CommandError::ObjectNotFound { id }
    }
    fn uuid(id: ObjectId) -> Uuid {
        id.as_uuid()
    }
}

/// Leva cada item de `order` para a posição pedida e devolve as posições de
/// antes; recusado (id que falta ou repetido, posição repetida ou fora), a
/// lista fica como estava.
pub(in crate::commands) fn arrange<T: Arranged>(
    items: &mut Vec<T>,
    mut order: Vec<(usize, T::Id)>,
) -> Result<Vec<(usize, T::Id)>, CommandError> {
    let mut previous = current_positions(items, &order)?;
    order.sort_unstable_by_key(|&(index, _)| index);
    check_positions(items.len(), &order)?;
    previous.sort_unstable_by_key(|&(index, _)| index);
    reinsert(items, &previous, &order);
    Ok(previous)
}

fn current_positions<T: Arranged>(
    items: &[T],
    order: &[(usize, T::Id)],
) -> Result<Vec<(usize, T::Id)>, CommandError> {
    let found = order
        .iter()
        .map(|&(_, id)| {
            let index = items.iter().position(|item| item.arranged_id() == id);
            index.map(|index| (index, id)).ok_or_else(|| T::missing(id))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut seen = HashSet::new();
    let repeated = order.iter().find(|&&(_, id)| !seen.insert(id));
    match repeated {
        Some(&(_, id)) => Err(CommandError::DuplicateId { id: T::uuid(id) }),
        None => Ok(found),
    }
}

/// Posições distintas e dentro da camada, já em ordem crescente.
fn check_positions<Id>(len: usize, order: &[(usize, Id)]) -> Result<(), CommandError> {
    let mut lowest = 0;
    for &(index, _) in order {
        if index < lowest || index >= len {
            return Err(CommandError::ObjectPositionOutOfRange { index, len });
        }
        lowest = index + 1;
    }
    Ok(())
}

/// Tira os itens de `from` (do maior índice para o menor) e os põe em `to`.
fn reinsert<T: Arranged>(items: &mut Vec<T>, from: &[(usize, T::Id)], to: &[(usize, T::Id)]) {
    let mut moved: Vec<T> = from
        .iter()
        .rev()
        .map(|&(index, _)| items.remove(index))
        .collect();
    for &(index, id) in to {
        if let Some(found) = moved.iter().position(|item| item.arranged_id() == id) {
            items.insert(index, moved.swap_remove(found));
        }
    }
}
