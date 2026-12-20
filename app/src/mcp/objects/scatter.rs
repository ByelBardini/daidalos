//! `scatter_objects`: o pincel de dispersão do editor, sem cursor.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::MapDocument;
use daidalos_core::geometry::WorldPoint;

use super::Made;
use super::params::ScatterObjects;
use super::place::{entry_of, objects_layer};
use crate::editor::frame::ObjectChoice;
use crate::editor::scatter_painting::{ScatterBrush, ScatterPainting};
use crate::mcp::McpPorts;
use crate::mcp::catalog::object_entries;
use crate::mcp::failure::ToolFailure;
use crate::services::ScatterSetName;

/// O pincel já montado e o traço pedido.
pub(super) struct Plan {
    painting: ScatterPainting,
    path: Vec<WorldPoint>,
    seed: u64,
}

impl Plan {
    pub(super) fn new(ask: &ScatterObjects, ports: &McpPorts) -> Result<Self, ToolFailure> {
        let path = path_of(&ask.path)?;
        let mut painting = match (&ask.objects, &ask.set) {
            (Some(objects), None) => marked(objects, ports)?,
            (None, Some(name)) => from_set(name, ports)?,
            _ => {
                return Err(ToolFailure::new("expected exactly one of objects or set"));
            }
        };
        painting.set_brush(brush(painting.brush(), ask)?);
        Ok(Self {
            painting,
            path,
            seed: ask.seed.unwrap_or_else(|| fresh_seed(ports)),
        })
    }

    pub(super) const fn seed(&self) -> u64 {
        self.seed
    }

    pub(super) fn commands(
        &self,
        document: &MapDocument,
        layer: Option<&str>,
        made: &mut Made<'_>,
    ) -> Result<Vec<EditCommand>, ToolFailure> {
        let layer = objects_layer(document, layer)?;
        let mut painting = self.painting.clone();
        let mut points = self.path.iter().copied();
        if let Some(first) = points.next() {
            painting.begin(first, self.seed);
        }
        points.for_each(|point| painting.extend(point));
        let objects = painting.finish(document, || made.ids.object_id());
        if objects.is_empty() {
            return Ok(Vec::new());
        }
        made.created
            .extend(objects.iter().map(|object| object.id.to_string()));
        Ok(vec![EditCommand::AddObjects { layer, objects }])
    }
}

fn path_of(points: &[[f32; 2]]) -> Result<Vec<WorldPoint>, ToolFailure> {
    if points.is_empty() {
        return Err(ToolFailure::new(
            "invalid path: expected at least 1 [x, y] point",
        ));
    }
    let each = points.iter().map(|&[x, y]| {
        WorldPoint::new(x, y).map_err(|error| ToolFailure::new(format!("invalid path: {error}")))
    });
    each.collect()
}

fn marked(objects: &[String], ports: &McpPorts) -> Result<ScatterPainting, ToolFailure> {
    if objects.is_empty() {
        return Err(ToolFailure::new(
            "invalid objects: expected at least 1 object id or hash",
        ));
    }
    let catalog = object_entries(ports)?;
    let mut painting = ScatterPainting::default();
    for (index, asset) in objects.iter().enumerate() {
        // Marcar de novo desmarca: o repetido é pulado.
        if objects.iter().take(index).any(|earlier| earlier == asset) {
            continue;
        }
        let entry = entry_of(&catalog, asset)?;
        painting.toggle(ObjectChoice {
            asset: entry.asset.clone(),
            size: entry.size,
            light: entry.light,
            blocks_light: entry.blocks_light,
        });
    }
    Ok(painting)
}

fn from_set(name: &str, ports: &McpPorts) -> Result<ScatterPainting, ToolFailure> {
    let wanted =
        ScatterSetName::new(name).map_err(|error| ToolFailure::invalid("set", &name, &error))?;
    let sets = ports.stores.scatter_sets.list();
    let sets = sets.map_err(|error| ToolFailure::new(error.to_string()))?;
    let found = sets
        .iter()
        .find(|set| set.name().folded() == wanted.folded());
    let set = found.ok_or_else(|| {
        let reason = "not found, expected a name from list_catalog kind scatter_sets";
        ToolFailure::invalid("set", &name, &reason)
    })?;
    let mut painting = ScatterPainting::default();
    painting.apply(set);
    Ok(painting)
}

/// A barra com os valores pedidos, presos nas faixas dela.
fn brush(mut brush: ScatterBrush, ask: &ScatterObjects) -> Result<ScatterBrush, ToolFailure> {
    if let Some(radius) = ask.radius {
        if !radius.is_finite() {
            let reason = "expected a number of cells";
            return Err(ToolFailure::invalid("radius", &radius, &reason));
        }
        brush = brush.with_radius(radius);
    }
    if let Some(density) = ask.density {
        brush = brush.with_density(density);
    }
    if let Some(percent) = ask.scale_min {
        brush = brush.with_scale_min(percent);
    }
    if let Some(percent) = ask.scale_max {
        brush = brush.with_scale_max(percent);
    }
    if let Some(random) = ask.random_rotation {
        brush = brush.with_random_rotation(random);
    }
    Ok(brush)
}

/// Os bits do fim de um id novo, que são aleatórios no UUID v7.
fn fresh_seed(ports: &McpPorts) -> u64 {
    let bits = ports.ids.object_id().as_uuid().as_u128() & u128::from(u64::MAX);
    u64::try_from(bits).unwrap_or_default()
}
