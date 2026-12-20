//! `place_objects`: do pedido ao `AddObjects`.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, LayerContent, LayerId, MapDocument, ObjectId, ObjectScale, PlacedObject, Rotation, Tint,
    TintStrength,
};
use daidalos_core::geometry::WorldPoint;

use super::Made;
use super::params::{NewObject, NewTint};
use crate::editor::object_placing::off_walls;
use crate::editor::object_selection::TintEdit;
use crate::mcp::catalog::ObjectEntry;
use crate::mcp::failure::ToolFailure;
use crate::mcp::lights::layer_or_first;

fn refused(error: impl std::fmt::Display) -> ToolFailure {
    ToolFailure::new(error.to_string())
}

pub(super) fn objects_layer(
    document: &MapDocument,
    wanted: Option<&str>,
) -> Result<LayerId, ToolFailure> {
    layer_or_first(document, wanted, "objects", |content| {
        matches!(content, LayerContent::Objects { .. })
    })
}

/// O objeto do catálogo com esse id ou hash; o de kit vale mais que o avulso,
/// porque traz luz e sombra.
pub(super) fn entry_of<'a>(
    catalog: &'a [ObjectEntry],
    asset: &str,
) -> Result<&'a ObjectEntry, ToolFailure> {
    let same = catalog.iter().filter(|entry| entry.key() == asset);
    same.max_by_key(|entry| entry.kit.is_some()).ok_or_else(|| {
        let reason = "not found, expected an object id or hash from list_catalog";
        ToolFailure::invalid("asset", &asset, &reason)
    })
}

/// Os objetos pedidos, ainda sem id.
pub(super) fn resolved(
    asked: &[NewObject],
    catalog: &[ObjectEntry],
) -> Result<Vec<PlacedObject>, ToolFailure> {
    if asked.is_empty() {
        return Err(ToolFailure::new("invalid objects: expected at least 1"));
    }
    let each = asked
        .iter()
        .enumerate()
        .map(|(index, ask)| placed(ask, catalog).map_err(|failure| failure.at_operation(index)));
    each.collect()
}

fn placed(ask: &NewObject, catalog: &[ObjectEntry]) -> Result<PlacedObject, ToolFailure> {
    let entry = entry_of(catalog, &ask.asset)?;
    let light = match &ask.light {
        Some(choice) => choice.resolve(entry.light)?,
        None => entry.light,
    };
    let rotation = ask.rotation.map(Rotation::new).transpose();
    let scale = ask.scale.map(ObjectScale::new).transpose();
    Ok(PlacedObject {
        id: ObjectId::from_uuid(uuid::Uuid::nil()),
        asset: entry.asset.clone(),
        position: WorldPoint::new(ask.x, ask.y).map_err(refused)?,
        size: entry.size,
        rotation: rotation.map_err(refused)?.unwrap_or_default(),
        scale: scale.map_err(refused)?.unwrap_or_default(),
        flip_x: ask.flip_x,
        flip_y: ask.flip_y,
        light,
        blocks_light: ask.blocks_light.unwrap_or(entry.blocks_light),
        tint: ask.tint.as_ref().map(tint).transpose()?,
        group: None,
    })
}

fn tint(ask: &NewTint) -> Result<Tint, ToolFailure> {
    let color = Color::from_hex(&ask.color)
        .map_err(|error| ToolFailure::invalid("tint color", &ask.color, &error))?;
    let strength = ask.strength.map(TintStrength::new).transpose();
    let strength = strength.map_err(refused)?;
    let first = TintEdit::Color(color).applied(None);
    let mut tint = first.ok_or_else(|| ToolFailure::new("the tint could not be built"))?;
    tint.strength = strength.unwrap_or(tint.strength);
    Ok(tint)
}

pub(super) fn commands(
    document: &MapDocument,
    layer: Option<&str>,
    objects: &[PlacedObject],
    made: &mut Made<'_>,
) -> Result<Vec<EditCommand>, ToolFailure> {
    let layer = objects_layer(document, layer)?;
    let mut added = Vec::with_capacity(objects.len());
    for object in objects {
        let object = PlacedObject {
            id: made.ids.object_id(),
            ..object.clone()
        };
        made.created.push(object.id.to_string());
        let toward = object.position;
        added.push(off_walls(object, toward, document));
    }
    Ok(vec![EditCommand::AddObjects {
        layer,
        objects: added,
    }])
}
