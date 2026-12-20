//! De `edit_lights` para comandos.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaEffect, AreaId, Darkness, LayerContent, LayerId, LightArea, LightId, LightSource,
    LightingSettings, MapDocument, PointLight,
};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};

use super::params::{
    AmbientChange, AreaShapeAsk, EffectAsk, LightOperation, SourceValues, hex, refused,
};
use super::{EditLights, layer_or_first};
use crate::editor::area_drawing::{AreaEffectKind, AreaTint};
use crate::editor::light_placing::LightPlacing;
use crate::mcp::edit_session::{Draft, parse_id};
use crate::mcp::failure::ToolFailure;
use crate::services::IdSource;

pub(super) fn commands(
    document: &MapDocument,
    ask: &EditLights,
    ids: &dyn IdSource,
    created: &mut Vec<String>,
) -> Result<Vec<EditCommand>, ToolFailure> {
    if ask.enabled.is_none() && ask.ambient.is_none() && ask.operations.is_empty() {
        return Err(ToolFailure::new(
            "nothing to change, expected enabled, ambient or operations",
        ));
    }
    let settings = settings(document.lighting(), ask.enabled, ask.ambient.as_ref())?;
    let mut commands = Vec::new();
    if settings != document.lighting() {
        commands.push(EditCommand::SetLighting { settings });
    }
    let edits = Draft::of_operations(document, &ask.operations, |draft, operation| {
        created.extend(apply(draft, operation, ids)?);
        Ok(())
    })?;
    commands.extend(edits);
    Ok(commands)
}

fn settings(
    mut settings: LightingSettings,
    enabled: Option<bool>,
    ambient: Option<&AmbientChange>,
) -> Result<LightingSettings, ToolFailure> {
    settings.enabled = enabled.unwrap_or(settings.enabled);
    let Some(change) = ambient else {
        return Ok(settings);
    };
    if let Some(text) = &change.color {
        settings.ambient.color = hex("ambient color", text)?;
    }
    if let Some(value) = change.darkness {
        settings.ambient.darkness = Darkness::new(value).map_err(refused)?;
    }
    Ok(settings)
}

/// Aplica a operação; devolve o id do que ela criou.
fn apply(
    draft: &mut Draft,
    operation: &LightOperation,
    ids: &dyn IdSource,
) -> Result<Option<String>, ToolFailure> {
    match operation {
        LightOperation::AddLight { .. } => return add_light(draft, operation, ids).map(Some),
        LightOperation::AddArea { .. } => return add_area(draft, operation, ids).map(Some),
        LightOperation::ChangeLight {
            light_id,
            color,
            intensity,
            radius,
            softness,
        } => {
            let (layer, mut light) = found_light(draft.document(), light_id)?;
            let values = SourceValues {
                color: color.as_deref(),
                intensity: *intensity,
                radius: *radius,
                softness: *softness,
            };
            light.source = values.applied(light.source)?;
            replace_light(draft, layer, light)?;
        }
        LightOperation::MoveLight { light_id, x, y } => {
            let (layer, mut light) = found_light(draft.document(), light_id)?;
            light.position = point(*x, *y)?;
            replace_light(draft, layer, light)?;
        }
        LightOperation::RemoveLight { light_id } => {
            let (layer, light) = found_light(draft.document(), light_id)?;
            let ids = vec![light.id];
            draft.apply(EditCommand::RemoveLights { layer, ids })?;
        }
        LightOperation::ChangeArea { .. } => change_area(draft, operation)?,
        LightOperation::MoveArea { area_id, dx, dy } => {
            let (layer, mut area) = found_area(draft.document(), area_id)?;
            area.geometry = area.geometry.translated(*dx, *dy).map_err(refused)?;
            replace_area(draft, layer, area)?;
        }
        LightOperation::RemoveArea { area_id } => {
            let (layer, area) = found_area(draft.document(), area_id)?;
            let ids = vec![area.id];
            draft.apply(EditCommand::RemoveAreas { layer, ids })?;
        }
    }
    Ok(None)
}

fn lighting_layer(document: &MapDocument, wanted: Option<&str>) -> Result<LayerId, ToolFailure> {
    layer_or_first(document, wanted, "lighting", |content| {
        matches!(content, LayerContent::Lighting { .. })
    })
}

fn add_light(
    draft: &mut Draft,
    operation: &LightOperation,
    ids: &dyn IdSource,
) -> Result<String, ToolFailure> {
    let LightOperation::AddLight {
        layer_id,
        x,
        y,
        color,
        intensity,
        radius,
        softness,
    } = operation
    else {
        return Err(ToolFailure::new("expected an add_light operation"));
    };
    let layer = lighting_layer(draft.document(), layer_id.as_deref())?;
    let values = SourceValues {
        color: color.as_deref(),
        intensity: *intensity,
        radius: *radius,
        softness: *softness,
    };
    let mut placing = LightPlacing::default();
    placing.set_source(values.applied(LightSource::DEFAULT)?);
    let at = point(*x, *y)?;
    let light = placing.placed_on(ids.light_id(), (at, at), draft.document());
    let lights = vec![light];
    draft.apply(EditCommand::AddLights { layer, lights })?;
    Ok(light.id.to_string())
}

fn add_area(
    draft: &mut Draft,
    operation: &LightOperation,
    ids: &dyn IdSource,
) -> Result<String, ToolFailure> {
    let LightOperation::AddArea {
        layer_id,
        shape,
        effect,
        color,
        darkness,
        intensity,
        radius,
        softness,
    } = operation
    else {
        return Err(ToolFailure::new("expected an add_area operation"));
    };
    let layer = lighting_layer(draft.document(), layer_id.as_deref())?;
    let values = SourceValues {
        color: color.as_deref(),
        intensity: *intensity,
        radius: *radius,
        softness: *softness,
    };
    let area = LightArea {
        id: ids.area_id(),
        geometry: geometry(shape)?,
        effect: dressed(AreaTint::default(), Some(*effect), values, *darkness)?,
    };
    let id = area.id.to_string();
    let areas = vec![area];
    draft.apply(EditCommand::AddAreas { layer, areas })?;
    Ok(id)
}

fn change_area(draft: &mut Draft, operation: &LightOperation) -> Result<(), ToolFailure> {
    let LightOperation::ChangeArea {
        area_id,
        shape,
        effect,
        color,
        darkness,
        intensity,
        radius,
        softness,
    } = operation
    else {
        return Err(ToolFailure::new("expected a change_area operation"));
    };
    let (layer, mut area) = found_area(draft.document(), area_id)?;
    if let Some(shape) = shape {
        area.geometry = geometry(shape)?;
    }
    let values = SourceValues {
        color: color.as_deref(),
        intensity: *intensity,
        radius: *radius,
        softness: *softness,
    };
    area.effect = dressed(AreaTint::from(area.effect), *effect, values, *darkness)?;
    replace_area(draft, layer, area)
}

/// O efeito com o tipo e os campos dados; campo que o tipo não tem é recusado.
fn dressed(
    mut tint: AreaTint,
    kind: Option<EffectAsk>,
    values: SourceValues<'_>,
    darkness: Option<f32>,
) -> Result<AreaEffect, ToolFailure> {
    if let Some(kind) = kind {
        tint.kind = match kind {
            EffectAsk::Ambient => AreaEffectKind::Ambient,
            EffectAsk::MagicDarkness => AreaEffectKind::MagicDarkness,
            EffectAsk::Light => AreaEffectKind::Light,
        };
    }
    check_fields(tint.kind, values, darkness)?;
    match tint.kind {
        AreaEffectKind::Ambient => {
            if let Some(text) = values.color {
                tint.ambient.color = hex("color", text)?;
            }
            if let Some(value) = darkness {
                tint.ambient.darkness = Darkness::new(value).map_err(refused)?;
            }
        }
        AreaEffectKind::Light => tint.glow = values.applied(tint.glow)?,
        AreaEffectKind::MagicDarkness => {}
    }
    Ok(tint.effect())
}

fn check_fields(
    kind: AreaEffectKind,
    values: SourceValues<'_>,
    darkness: Option<f32>,
) -> Result<(), ToolFailure> {
    let glow = values.intensity.is_some() || values.radius.is_some() || values.softness.is_some();
    let (refused, message) = match kind {
        AreaEffectKind::Ambient => (glow, "effect ambient takes only color and darkness"),
        AreaEffectKind::Light => (
            darkness.is_some(),
            "effect light takes only color, intensity, radius and softness",
        ),
        AreaEffectKind::MagicDarkness => (
            glow || darkness.is_some() || values.color.is_some(),
            "effect magic_darkness takes no color, darkness, intensity, radius or softness",
        ),
    };
    if refused {
        return Err(ToolFailure::new(message));
    }
    Ok(())
}

fn geometry(shape: &AreaShapeAsk) -> Result<ShapeGeometry, ToolFailure> {
    let built = match shape {
        AreaShapeAsk::Rect {
            x,
            y,
            width,
            height,
        } => {
            if !(*width > 0.0 && *height > 0.0) {
                let size = (width, height);
                let reason = "expected width and height above 0";
                return Err(ToolFailure::invalid("rect size", &size, &reason));
            }
            let corners = (point(*x, *y)?, point(x + width, y + height)?);
            ShapeGeometry::rect(WorldRect::from_corners(corners.0, corners.1))
        }
        AreaShapeAsk::Ellipse { x, y, rx, ry } => ShapeGeometry::ellipse(point(*x, *y)?, *rx, *ry),
        AreaShapeAsk::Polygon { points } => {
            let points = points.iter().map(|&[x, y]| point(x, y));
            ShapeGeometry::polygon(points.collect::<Result<_, _>>()?)
        }
    };
    built.map_err(refused)
}

fn point(x: f32, y: f32) -> Result<WorldPoint, ToolFailure> {
    WorldPoint::new(x, y).map_err(refused)
}

fn found_light(document: &MapDocument, text: &str) -> Result<(LayerId, PointLight), ToolFailure> {
    let id = LightId::from_uuid(parse_id("light_id", text)?);
    let mut layers = document.layers().iter();
    let found = layers.find_map(|layer| {
        let light = layer.lights().iter().find(|light| light.id == id)?;
        Some((layer.id(), *light))
    });
    found.ok_or_else(|| {
        ToolFailure::invalid("light_id", &text, &"expected the id of a light of this map")
    })
}

fn found_area(document: &MapDocument, text: &str) -> Result<(LayerId, LightArea), ToolFailure> {
    let id = AreaId::from_uuid(parse_id("area_id", text)?);
    let mut layers = document.layers().iter();
    let found = layers.find_map(|layer| {
        let area = layer.areas().iter().find(|area| area.id == id)?;
        Some((layer.id(), area.clone()))
    });
    found.ok_or_else(|| {
        ToolFailure::invalid("area_id", &text, &"expected the id of an area of this map")
    })
}

fn replace_light(draft: &mut Draft, layer: LayerId, light: PointLight) -> Result<(), ToolFailure> {
    let lights = vec![light];
    draft.apply(EditCommand::ReplaceLights { layer, lights })
}

fn replace_area(draft: &mut Draft, layer: LayerId, area: LightArea) -> Result<(), ToolFailure> {
    let areas = vec![area];
    draft.apply(EditCommand::ReplaceAreas { layer, areas })
}
