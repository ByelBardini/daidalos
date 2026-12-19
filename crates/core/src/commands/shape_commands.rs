//! As operações de forma. Cada uma devolve o seu inverso e confere tudo
//! (camada, trava, ids, posições) antes de mexer: recusada, o documento fica
//! como estava.

pub(super) mod arrange;

use super::layer_commands::{document_has_shape, existing_layer_mut};
use super::{CommandError, EditCommand};
use crate::document::{AreaFill, Layer, LayerId, MapDocument, Paint, ShapeId, ShapeStroke};

/// O que o `SetShapeStyle` troca; `None` deixa o valor da forma como está.
pub(super) struct StylePatch {
    #[expect(
        clippy::option_option,
        reason = "espelha o fill do EditCommand::SetShapeStyle: None não mexe, Some(None) tira o preenchimento"
    )]
    pub(super) fill: Option<Option<Paint>>,
    #[expect(
        clippy::option_option,
        reason = "espelha o stroke do EditCommand::SetShapeStyle: None não mexe, Some(None) tira o contorno"
    )]
    pub(super) stroke: Option<Option<ShapeStroke>>,
}

pub(super) fn add_shape(
    document: &mut MapDocument,
    layer: LayerId,
    shape: AreaFill,
) -> Result<EditCommand, CommandError> {
    check_editable(document, layer)?;
    let id = shape.id();
    if document_has_shape(document, id) {
        return Err(CommandError::DuplicateId { id: id.as_uuid() });
    }
    existing_layer_mut(document, layer)?
        .shapes_mut()
        .push(shape);
    Ok(EditCommand::RemoveShapes {
        layer,
        ids: vec![id],
    })
}

pub(super) fn remove_shapes(
    document: &mut MapDocument,
    layer: LayerId,
    ids: &[ShapeId],
) -> Result<EditCommand, CommandError> {
    let target = editable_layer_mut(document, layer)?;
    let mut indices = shape_indices(target.shapes(), ids)?;
    indices.sort_unstable();
    indices.dedup();
    let shapes = target.shapes_mut();
    let mut removed: Vec<(usize, AreaFill)> = indices
        .into_iter()
        .rev()
        .map(|index| (index, shapes.remove(index)))
        .collect();
    removed.reverse();
    Ok(EditCommand::RestoreShapes {
        layer,
        shapes: removed,
    })
}

pub(super) fn restore_shapes(
    document: &mut MapDocument,
    layer: LayerId,
    shapes: Vec<(usize, AreaFill)>,
) -> Result<EditCommand, CommandError> {
    check_editable(document, layer)?;
    check_new_shape_ids(document, &shapes)?;
    let target = existing_layer_mut(document, layer)?;
    check_restore_indices(target.shapes().len(), &shapes)?;
    let ids = shapes.iter().map(|(_, shape)| shape.id()).collect();
    for (index, shape) in shapes {
        target.shapes_mut().insert(index, shape);
    }
    Ok(EditCommand::RemoveShapes { layer, ids })
}

pub(super) fn replace_shapes(
    document: &mut MapDocument,
    layer: LayerId,
    shapes: Vec<AreaFill>,
) -> Result<EditCommand, CommandError> {
    let changes = shapes
        .into_iter()
        .map(|shape| (shape.id(), shape))
        .collect();
    let previous = rewrite_shapes(document, layer, changes, |old, shape| (shape, old.clone()))?;
    Ok(EditCommand::ReplaceShapes {
        layer,
        shapes: previous.into_iter().map(|(_, shape)| shape).collect(),
    })
}

pub(super) fn set_shape_style(
    document: &mut MapDocument,
    layer: LayerId,
    ids: &[ShapeId],
    patch: &StylePatch,
) -> Result<EditCommand, CommandError> {
    let target = editable_layer_mut(document, layer)?;
    let styles = ids
        .iter()
        .map(|&id| {
            let shape = find_shape(target.shapes(), id)?;
            let fill = patch.fill.clone().unwrap_or_else(|| shape.fill().cloned());
            let stroke = patch
                .stroke
                .clone()
                .unwrap_or_else(|| shape.stroke().cloned());
            Ok((id, fill, stroke))
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    restore_styles(document, layer, styles)
}

pub(super) fn restore_styles(
    document: &mut MapDocument,
    layer: LayerId,
    styles: Vec<(ShapeId, Option<Paint>, Option<ShapeStroke>)>,
) -> Result<EditCommand, CommandError> {
    let changes = styles
        .into_iter()
        .map(|(id, fill, stroke)| (id, (fill, stroke)))
        .collect();
    let previous = rewrite_shapes(document, layer, changes, |shape, (fill, stroke)| {
        let rewritten = shape.with_style(fill, stroke);
        (rewritten, (shape.fill().cloned(), shape.stroke().cloned()))
    })?;
    let styles = previous
        .into_iter()
        .map(|(id, (fill, stroke))| (id, fill, stroke))
        .collect();
    Ok(EditCommand::RestoreStyles { layer, styles })
}

pub(super) fn arrange_shapes(
    document: &mut MapDocument,
    layer: LayerId,
    order: Vec<(usize, ShapeId)>,
) -> Result<EditCommand, CommandError> {
    let target = editable_layer_mut(document, layer)?;
    let previous = arrange::arrange(target.shapes_mut(), order)?;
    Ok(EditCommand::ArrangeShapes {
        layer,
        order: previous,
    })
}

/// Reescreve cada forma pela `rewrite`, que devolve a forma nova e o valor
/// antigo. Os valores antigos voltam do último para o primeiro, então o
/// inverso vale mesmo com o mesmo id duas vezes.
fn rewrite_shapes<T>(
    document: &mut MapDocument,
    layer: LayerId,
    changes: Vec<(ShapeId, T)>,
    rewrite: impl Fn(&AreaFill, T) -> (AreaFill, T),
) -> Result<Vec<(ShapeId, T)>, CommandError> {
    let target = editable_layer_mut(document, layer)?;
    let ids: Vec<ShapeId> = changes.iter().map(|(id, _)| *id).collect();
    let indices = shape_indices(target.shapes(), &ids)?;
    let shapes = target.shapes_mut();
    let mut previous = Vec::with_capacity(changes.len());
    for (index, (id, value)) in indices.into_iter().zip(changes) {
        let (rewritten, old) = rewrite(&shapes[index], value);
        shapes[index] = rewritten;
        previous.push((id, old));
    }
    previous.reverse();
    Ok(previous)
}

/// A camada pelo id, recusando a travada: a trava só barra edição de forma.
fn editable_layer_mut(document: &mut MapDocument, id: LayerId) -> Result<&mut Layer, CommandError> {
    let layer = existing_layer_mut(document, id)?;
    if layer.locked() {
        return Err(CommandError::LayerLocked { id });
    }
    Ok(layer)
}

fn check_editable(document: &mut MapDocument, id: LayerId) -> Result<(), CommandError> {
    editable_layer_mut(document, id).map(|_| ())
}

fn find_shape(shapes: &[AreaFill], id: ShapeId) -> Result<&AreaFill, CommandError> {
    shapes
        .iter()
        .find(|shape| shape.id() == id)
        .ok_or(CommandError::ShapeNotFound { id })
}

/// A posição de cada id na camada, na ordem pedida; o primeiro id que não
/// está na camada recusa tudo.
fn shape_indices(shapes: &[AreaFill], ids: &[ShapeId]) -> Result<Vec<usize>, CommandError> {
    ids.iter()
        .map(|&id| {
            shapes
                .iter()
                .position(|shape| shape.id() == id)
                .ok_or(CommandError::ShapeNotFound { id })
        })
        .collect()
}

/// O documento não abre com id repetido, então a forma que volta não pode
/// trazer id que já exista nem repetir id da própria lista.
fn check_new_shape_ids(
    document: &MapDocument,
    shapes: &[(usize, AreaFill)],
) -> Result<(), CommandError> {
    for (position, (_, shape)) in shapes.iter().enumerate() {
        let id = shape.id();
        let repeated = shapes[..position].iter().any(|(_, seen)| seen.id() == id);
        if repeated || document_has_shape(document, id) {
            return Err(CommandError::DuplicateId { id: id.as_uuid() });
        }
    }
    Ok(())
}

/// Cada forma entra na posição dela com as anteriores já inseridas: a
/// faixa da n-ésima é `0..=` tamanho de antes + n.
fn check_restore_indices(len: usize, shapes: &[(usize, AreaFill)]) -> Result<(), CommandError> {
    for (inserted, &(index, _)) in shapes.iter().enumerate() {
        let len = len + inserted;
        if index > len {
            return Err(CommandError::IndexOutOfRange { index, len });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
