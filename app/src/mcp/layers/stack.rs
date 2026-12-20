//! As operações de `edit_layers` sobre a pilha de camadas.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{Layer, LayerId, LayerName, Opacity};
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use crate::mcp::edit_session::{Draft, layer_id, locked_layer};
use crate::mcp::failure::ToolFailure;
use crate::services::IdSource;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct EditLayers {
    /// The map to edit.
    pub(super) map_id: String,
    /// Applied in order.
    pub(super) operations: Vec<LayerOperation>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub(in crate::mcp) enum LayerType {
    Floor,
    Walls,
    Objects,
    Lighting,
    Notes,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::mcp) enum LayerOperation {
    /// A new empty layer.
    Add {
        #[serde(rename = "type")]
        kind: LayerType,
        name: String,
        /// Position, 0 = bottom. Default: on top.
        index: Option<usize>,
    },
    Rename {
        layer_id: String,
        name: String,
    },
    Move {
        layer_id: String,
        /// Final position, 0 = bottom.
        to_index: usize,
    },
    SetVisible {
        layer_id: String,
        visible: bool,
    },
    SetLocked {
        layer_id: String,
        locked: bool,
    },
    SetOpacity {
        layer_id: String,
        /// 0.0 to 1.0.
        opacity: f32,
    },
    /// Removes the layer and everything on it. A locked layer is refused.
    Remove {
        layer_id: String,
    },
}

/// Aplica a operação; devolve o id da camada criada, se criou uma.
pub(super) fn apply(
    draft: &mut Draft,
    operation: &LayerOperation,
    ids: &dyn IdSource,
) -> Result<Option<LayerId>, ToolFailure> {
    let mut created = None;
    let command = match operation {
        LayerOperation::Add { kind, name, index } => {
            let id = ids.layer_id();
            created = Some(id);
            let layer = new_layer(*kind, id, layer_name(name)?);
            let index = index.unwrap_or(draft.document().layers().len());
            EditCommand::AddLayer { layer, index }
        }
        LayerOperation::Rename { layer_id: id, name } => EditCommand::RenameLayer {
            id: layer_id(id)?,
            name: layer_name(name)?,
        },
        LayerOperation::Move {
            layer_id: id,
            to_index,
        } => EditCommand::MoveLayer {
            id: layer_id(id)?,
            to_index: *to_index,
        },
        LayerOperation::SetVisible {
            layer_id: id,
            visible,
        } => EditCommand::SetLayerVisible {
            id: layer_id(id)?,
            visible: *visible,
        },
        LayerOperation::SetLocked {
            layer_id: id,
            locked,
        } => EditCommand::SetLayerLocked {
            id: layer_id(id)?,
            locked: *locked,
        },
        LayerOperation::SetOpacity {
            layer_id: id,
            opacity,
        } => EditCommand::SetLayerOpacity {
            id: layer_id(id)?,
            opacity: Opacity::new(*opacity).map_err(|error| ToolFailure::new(error.to_string()))?,
        },
        LayerOperation::Remove { layer_id: id } => removal(draft, layer_id(id)?)?,
    };
    draft.apply(command)?;
    Ok(created)
}

/// O core deixa remover camada travada; pelo MCP ela é destravada antes.
fn removal(draft: &Draft, id: LayerId) -> Result<EditCommand, ToolFailure> {
    match draft.document().layer(id) {
        Some(layer) if layer.locked() => Err(locked_layer(layer)),
        _ => Ok(EditCommand::RemoveLayer { id }),
    }
}

fn layer_name(text: &str) -> Result<LayerName, ToolFailure> {
    LayerName::new(text).map_err(|error| ToolFailure::invalid("name", &text, &error))
}

fn new_layer(kind: LayerType, id: LayerId, name: LayerName) -> Layer {
    match kind {
        LayerType::Floor => Layer::floor(id, name),
        LayerType::Walls => Layer::walls_layer(id, name),
        LayerType::Objects => Layer::objects_layer(id, name),
        LayerType::Lighting => Layer::lighting_layer(id, name),
        LayerType::Notes => Layer::notes_layer(id, name),
    }
}
