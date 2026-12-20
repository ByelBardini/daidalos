//! `edit_objects`: as operações sobre objetos já postos. A conta de cada uma é
//! a da ferramenta Selecionar do editor.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, LayerId, MapDocument, ObjectId, ObjectScale, PlacedObject, Rotation, TintStrength,
};
use daidalos_core::geometry::WorldPoint;

use super::Made;
use super::params::{Axis, ObjectOperation};
use crate::editor::grouping::whole;
use crate::editor::object_placing::Mirror;
use crate::editor::object_selection::{
    ObjectAction, ObjectLayerSelection, TintEdit, scaled, turned,
};
use crate::mcp::edit_session::{Draft, parse_id};
use crate::mcp::failure::ToolFailure;

/// Os objetos da camada dos ids pedidos e quais deles foram pedidos.
struct Picked {
    layer: LayerId,
    objects: Vec<PlacedObject>,
    ids: Vec<ObjectId>,
}

impl Picked {
    fn selection(&self) -> ObjectLayerSelection<'_> {
        ObjectLayerSelection {
            objects: &self.objects,
            selected: &self.ids,
        }
    }

    /// Na ordem de desenho.
    fn chosen(&self) -> impl Iterator<Item = &PlacedObject> {
        self.objects
            .iter()
            .filter(|object| self.ids.contains(&object.id))
    }

    /// Os pedidos mais os colegas de grupo deles.
    fn with_group_mates(mut self) -> Self {
        self.ids = whole(&self.objects, self.ids);
        self
    }
}

pub(super) fn commands(
    document: &MapDocument,
    operations: &[ObjectOperation],
    mut made: Made<'_>,
) -> Result<Vec<EditCommand>, ToolFailure> {
    if operations.is_empty() {
        return Err(ToolFailure::new("invalid operations: expected at least 1"));
    }
    Draft::of_operations(document, operations, |draft, operation| {
        apply(draft, operation, &mut made)
    })
}

fn apply(
    draft: &mut Draft,
    operation: &ObjectOperation,
    made: &mut Made<'_>,
) -> Result<(), ToolFailure> {
    let picked = picked(draft.document(), object_ids(operation))?;
    match operation {
        ObjectOperation::Move { dx, dy, x, y, .. } => {
            let offset = movement(&picked, (*dx, *dy), (*x, *y))?;
            replace(draft, &picked, |object| shifted(object, offset))
        }
        ObjectOperation::Rotate { degrees, by, .. } => rotate(draft, &picked, *degrees, *by),
        ObjectOperation::Scale { scale, factor, .. } => resize(draft, &picked, *scale, *factor),
        ObjectOperation::Mirror { axis, .. } => {
            let axis = match axis {
                Axis::Horizontal => Mirror::Horizontal,
                Axis::Vertical => Mirror::Vertical,
            };
            act(draft, &picked, ObjectAction::Mirror(axis))
        }
        ObjectOperation::Tint {
            color,
            strength,
            clear,
            ..
        } => {
            let asked = TintAsk {
                color: color.as_deref(),
                strength: *strength,
                clear: *clear,
            };
            tint(draft, &picked, &asked)
        }
        ObjectOperation::SetLight { light, .. } => replace(draft, &picked, |object| {
            Ok(PlacedObject {
                light: light.resolve(object.light)?,
                ..object.clone()
            })
        }),
        ObjectOperation::SetBlocksLight { blocks_light, .. } => replace(draft, &picked, |object| {
            Ok(PlacedObject {
                blocks_light: *blocks_light,
                ..object.clone()
            })
        }),
        ObjectOperation::Group { .. } => group(draft, &picked.with_group_mates(), made),
        ObjectOperation::Ungroup { .. } => replace(draft, &picked.with_group_mates(), |object| {
            Ok(PlacedObject {
                group: None,
                ..object.clone()
            })
        }),
        ObjectOperation::ToFront { .. } => act(draft, &picked, ObjectAction::BringToFront),
        ObjectOperation::ToBack { .. } => act(draft, &picked, ObjectAction::SendToBack),
        ObjectOperation::Duplicate { dx, dy, .. } => {
            let offset = dx.is_some() || dy.is_some();
            let offset = offset.then(|| (dx.unwrap_or(0.0), dy.unwrap_or(0.0)));
            duplicate(draft, &picked, offset, made)
        }
        ObjectOperation::Remove { .. } => act(draft, &picked, ObjectAction::Delete),
    }
}

fn object_ids(operation: &ObjectOperation) -> &[String] {
    match operation {
        ObjectOperation::Move { object_ids, .. }
        | ObjectOperation::Rotate { object_ids, .. }
        | ObjectOperation::Scale { object_ids, .. }
        | ObjectOperation::Mirror { object_ids, .. }
        | ObjectOperation::Tint { object_ids, .. }
        | ObjectOperation::SetLight { object_ids, .. }
        | ObjectOperation::SetBlocksLight { object_ids, .. }
        | ObjectOperation::Group { object_ids }
        | ObjectOperation::Ungroup { object_ids }
        | ObjectOperation::ToFront { object_ids }
        | ObjectOperation::ToBack { object_ids }
        | ObjectOperation::Duplicate { object_ids, .. }
        | ObjectOperation::Remove { object_ids } => object_ids,
    }
}

fn picked(document: &MapDocument, texts: &[String]) -> Result<Picked, ToolFailure> {
    let parsed = texts
        .iter()
        .map(|text| parse_id("object_id", text).map(ObjectId::from_uuid));
    let ids = parsed.collect::<Result<Vec<_>, _>>()?;
    let Some(first) = ids.first() else {
        return Err(ToolFailure::new(
            "invalid object_ids: expected at least 1 id",
        ));
    };
    let has = |id: &ObjectId, objects: &[PlacedObject]| objects.iter().any(|one| one.id == *id);
    let mut layers = document.layers().iter();
    let layer = layers.find(|layer| has(first, layer.objects()));
    let objects = layer.map_or(&[][..], |layer| layer.objects());
    if let Some(missing) = ids.iter().find(|id| !has(id, objects)) {
        let reason = "expected ids of placed objects of this map, all in one layer";
        return Err(ToolFailure::invalid(
            "object_id",
            &missing.to_string(),
            &reason,
        ));
    }
    let layer = layer.map(daidalos_core::document::Layer::id);
    Ok(Picked {
        layer: layer.ok_or_else(|| ToolFailure::new("the objects have no layer"))?,
        objects: objects.to_vec(),
        ids,
    })
}

/// Troca os escolhidos que `change` mudar; nenhum mudado, nenhum comando.
fn replace(
    draft: &mut Draft,
    picked: &Picked,
    change: impl Fn(&PlacedObject) -> Result<PlacedObject, ToolFailure>,
) -> Result<(), ToolFailure> {
    let mut changed = Vec::new();
    for object in picked.chosen() {
        let next = change(object)?;
        if next != *object {
            changed.push(next);
        }
    }
    put(draft, picked.layer, changed)
}

fn put(draft: &mut Draft, layer: LayerId, objects: Vec<PlacedObject>) -> Result<(), ToolFailure> {
    if objects.is_empty() {
        return Ok(());
    }
    draft.apply(EditCommand::ReplaceObjects { layer, objects })
}

fn act(draft: &mut Draft, picked: &Picked, action: ObjectAction) -> Result<(), ToolFailure> {
    let edit = action.edit(picked.layer, picked.selection(), None);
    edit.map_or(Ok(()), |edit| draft.apply(edit.command))
}

fn point(x: f32, y: f32) -> Result<WorldPoint, ToolFailure> {
    WorldPoint::new(x, y).map_err(|error| ToolFailure::new(error.to_string()))
}

fn shifted(object: &PlacedObject, (dx, dy): (f32, f32)) -> Result<PlacedObject, ToolFailure> {
    Ok(PlacedObject {
        position: point(object.position.x() + dx, object.position.y() + dy)?,
        ..object.clone()
    })
}

/// O deslocamento pedido: direto, ou até o centro novo de um objeto só.
fn movement(
    picked: &Picked,
    offset: (Option<f32>, Option<f32>),
    center: (Option<f32>, Option<f32>),
) -> Result<(f32, f32), ToolFailure> {
    let by_offset = offset.0.is_some() || offset.1.is_some();
    let by_center = center.0.is_some() || center.1.is_some();
    if by_offset == by_center {
        return Err(ToolFailure::new("move expects either dx/dy or x/y"));
    }
    if by_offset {
        return Ok((offset.0.unwrap_or(0.0), offset.1.unwrap_or(0.0)));
    }
    let mut chosen = picked.chosen();
    let (Some(only), None) = (chosen.next(), chosen.next()) else {
        return Err(ToolFailure::new(
            "move with x/y expects a single object; use dx/dy for several",
        ));
    };
    let from = only.position;
    let x = center.0.unwrap_or_else(|| from.x());
    let y = center.1.unwrap_or_else(|| from.y());
    Ok((x - from.x(), y - from.y()))
}

fn rotate(
    draft: &mut Draft,
    picked: &Picked,
    degrees: Option<f32>,
    by: Option<f32>,
) -> Result<(), ToolFailure> {
    let refused = |error: daidalos_core::document::ObjectError| ToolFailure::new(error.to_string());
    match (degrees, by) {
        (Some(degrees), None) => {
            let rotation = Rotation::new(degrees).map_err(refused)?;
            replace(draft, picked, |object| {
                Ok(PlacedObject {
                    rotation,
                    ..object.clone()
                })
            })
        }
        (None, Some(by)) => {
            Rotation::new(by).map_err(refused)?;
            let pivot = picked.selection().pivot();
            let pivot = pivot.ok_or_else(|| ToolFailure::new("nothing to rotate"))?;
            replace(draft, picked, |object| Ok(turned(object, pivot, by)))
        }
        _ => Err(ToolFailure::new("rotate expects either degrees or by")),
    }
}

fn resize(
    draft: &mut Draft,
    picked: &Picked,
    scale: Option<f32>,
    factor: Option<f32>,
) -> Result<(), ToolFailure> {
    match (scale, factor) {
        (Some(scale), None) => {
            let scale =
                ObjectScale::new(scale).map_err(|error| ToolFailure::new(error.to_string()))?;
            replace(draft, picked, |object| {
                Ok(PlacedObject {
                    scale,
                    ..object.clone()
                })
            })
        }
        (None, Some(factor)) => {
            if !(factor.is_finite() && factor > 0.0) {
                let reason = "expected a number above 0";
                return Err(ToolFailure::invalid("factor", &factor, &reason));
            }
            let pivot = picked.selection().pivot();
            let pivot = pivot.ok_or_else(|| ToolFailure::new("nothing to scale"))?;
            put(
                draft,
                picked.layer,
                scaled(picked.selection(), pivot, factor),
            )
        }
        _ => Err(ToolFailure::new("scale expects either scale or factor")),
    }
}

struct TintAsk<'a> {
    color: Option<&'a str>,
    strength: Option<f32>,
    clear: bool,
}

fn tint(draft: &mut Draft, picked: &Picked, asked: &TintAsk<'_>) -> Result<(), ToolFailure> {
    let &TintAsk {
        color,
        strength,
        clear,
    } = asked;
    let given = color.is_some() || strength.is_some();
    if clear == given {
        return Err(ToolFailure::new(
            "tint expects color and/or strength, or clear: true",
        ));
    }
    let color = color
        .map(|text| {
            Color::from_hex(text).map_err(|error| ToolFailure::invalid("tint color", &text, &error))
        })
        .transpose()?;
    let strength = strength
        .map(TintStrength::new)
        .transpose()
        .map_err(|error| ToolFailure::new(error.to_string()))?;
    replace(draft, picked, |object| {
        let mut tint = object.tint;
        if clear {
            tint = TintEdit::Clear.applied(tint);
        }
        if let Some(color) = color {
            tint = TintEdit::Color(color).applied(tint);
        }
        if let Some(strength) = strength {
            // Sem cor ainda, a força entra sobre o branco, como na barra.
            tint = TintEdit::Strength(strength.get() * 100.0).applied(tint);
            tint = tint.map(|mut tint| {
                tint.strength = strength;
                tint
            });
        }
        Ok(PlacedObject {
            tint,
            ..object.clone()
        })
    })
}

fn group(draft: &mut Draft, picked: &Picked, made: &Made<'_>) -> Result<(), ToolFailure> {
    let count = picked.chosen().count();
    if count < 2 {
        return Err(ToolFailure::new(format!(
            "group expects at least 2 objects, got {count}"
        )));
    }
    let group = Some(made.ids.group_id());
    replace(draft, picked, |object| {
        Ok(PlacedObject {
            group,
            ..object.clone()
        })
    })
}

/// O Ctrl+D do editor; com deslocamento dado, as cópias vão para lá.
fn duplicate(
    draft: &mut Draft,
    picked: &Picked,
    offset: Option<(f32, f32)>,
    made: &mut Made<'_>,
) -> Result<(), ToolFailure> {
    let edit = ObjectAction::Duplicate.edit(picked.layer, picked.selection(), Some(made.ids));
    let Some(EditCommand::AddObjects { layer, mut objects }) = edit.map(|edit| edit.command) else {
        return Ok(());
    };
    if let Some((dx, dy)) = offset {
        for (copy, original) in objects.iter_mut().zip(picked.chosen()) {
            copy.position = point(original.position.x() + dx, original.position.y() + dy)?;
        }
    }
    made.created
        .extend(objects.iter().map(|object| object.id.to_string()));
    draft.apply(EditCommand::AddObjects { layer, objects })
}
