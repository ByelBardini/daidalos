//! A aplicação de um [`EditCommand`]: só despacha para os módulos `*_commands`.

use super::shape_commands::{self, StylePatch};
use super::{
    CommandError, EditCommand, batch, export_commands, grid_commands, layer_commands,
    lighting_commands, note_commands, object_commands, wall_commands,
};
use crate::document::{LayerId, LightArea, MapDocument, Note, PointLight};

impl EditCommand {
    /// Aplica o comando e devolve o inverso.
    ///
    /// # Errors
    ///
    /// [`CommandError`] citando o id ou a posição recusada; o documento fica
    /// como estava.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::commands::{CommandError, EditCommand};
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let mut map = MapDocument::new(DocumentName::new("Cripta")?);
    /// let first = map.layers()[0].clone();
    /// let refused = EditCommand::AddLayer { layer: first, index: 0 }.apply(&mut map);
    /// assert!(matches!(refused, Err(CommandError::DuplicateId { .. })));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[expect(
        clippy::too_many_lines,
        reason = "um braço por variante: só despacha, a regra mora nos módulos *_commands"
    )]
    pub fn apply(self, document: &mut MapDocument) -> Result<Self, CommandError> {
        if let Some(layer) = self.shape_layer() {
            wall_commands::ensure_floor(document, layer)?;
        }
        match self {
            Self::AddLayer { layer, index } => layer_commands::add_layer(document, layer, index),
            Self::RemoveLayer { id } => layer_commands::remove_layer(document, id),
            Self::RenameLayer { id, name } => layer_commands::rename_layer(document, id, name),
            Self::MoveLayer { id, to_index } => layer_commands::move_layer(document, id, to_index),
            Self::SetLayerVisible { id, visible } => {
                layer_commands::set_layer_visible(document, id, visible)
            }
            Self::SetLayerLocked { id, locked } => {
                layer_commands::set_layer_locked(document, id, locked)
            }
            Self::SetLayerOpacity { id, opacity } => {
                layer_commands::set_layer_opacity(document, id, opacity)
            }
            Self::AddShape { layer, shape } => shape_commands::add_shape(document, layer, shape),
            Self::RemoveShapes { layer, ids } => {
                shape_commands::remove_shapes(document, layer, &ids)
            }
            Self::RestoreShapes { layer, shapes } => {
                shape_commands::restore_shapes(document, layer, shapes)
            }
            Self::ReplaceShapes { layer, shapes } => {
                shape_commands::replace_shapes(document, layer, shapes)
            }
            Self::SetShapeStyle {
                layer,
                ids,
                fill,
                stroke,
            } => {
                shape_commands::set_shape_style(document, layer, &ids, &StylePatch { fill, stroke })
            }
            Self::RestoreStyles { layer, styles } => {
                shape_commands::restore_styles(document, layer, styles)
            }
            Self::ArrangeShapes { layer, order } => {
                shape_commands::arrange_shapes(document, layer, order)
            }
            Self::AddWall { layer, wall } => wall_commands::add_wall(document, layer, wall),
            Self::RemoveWalls { layer, ids } => wall_commands::remove_walls(document, layer, &ids),
            Self::RestoreWalls { layer, walls } => {
                wall_commands::restore_walls(document, layer, walls)
            }
            Self::ReplaceWalls { layer, walls } => {
                wall_commands::replace_walls(document, layer, walls)
            }
            Self::ArrangeWalls { layer, order } => {
                wall_commands::arrange_walls(document, layer, order)
            }
            Self::AddObjects { layer, objects } => {
                object_commands::add_objects(document, layer, objects)
            }
            Self::RemoveObjects { layer, ids } => {
                object_commands::remove_objects(document, layer, &ids)
            }
            Self::RestoreObjects { layer, objects } => {
                object_commands::restore_objects(document, layer, objects)
            }
            Self::ArrangeObjects { layer, order } => {
                object_commands::arrange_objects(document, layer, order)
            }
            Self::ReplaceObjects { layer, objects } => {
                object_commands::replace_objects(document, layer, objects)
            }
            Self::SetLighting { settings } => {
                Ok(lighting_commands::set_lighting(document, settings))
            }
            Self::AddLights { layer, lights } => lighting_commands::add(document, layer, lights),
            Self::RemoveLights { layer, ids } => {
                lighting_commands::remove::<PointLight>(document, layer, &ids)
            }
            Self::RestoreLights { layer, lights } => {
                lighting_commands::restore(document, layer, lights)
            }
            Self::ReplaceLights { layer, lights } => {
                lighting_commands::replace(document, layer, lights)
            }
            Self::AddAreas { layer, areas } => lighting_commands::add(document, layer, areas),
            Self::RemoveAreas { layer, ids } => {
                lighting_commands::remove::<LightArea>(document, layer, &ids)
            }
            Self::RestoreAreas { layer, areas } => {
                lighting_commands::restore(document, layer, areas)
            }
            Self::ReplaceAreas { layer, areas } => {
                lighting_commands::replace(document, layer, areas)
            }
            Self::SetExportArea { area } => Ok(export_commands::set_export_area(document, area)),
            Self::AddNotes { layer, notes } => lighting_commands::add(document, layer, notes),
            Self::RemoveNotes { layer, ids } => {
                lighting_commands::remove::<Note>(document, layer, &ids)
            }
            Self::RestoreNotes { layer, notes } => {
                lighting_commands::restore(document, layer, notes)
            }
            Self::ReplaceNotes { layer, notes } => {
                lighting_commands::replace(document, layer, notes)
            }
            Self::MoveNote {
                layer,
                id,
                to_index,
            } => note_commands::move_note(document, layer, id, to_index),
            Self::SetGrid { settings } => Ok(grid_commands::set_grid(document, settings)),
            Self::Batch(commands) => batch::apply_batch(document, commands),
        }
    }

    /// A camada de um comando de forma; esses só valem na camada de Chão.
    const fn shape_layer(&self) -> Option<LayerId> {
        match self {
            Self::AddShape { layer, .. }
            | Self::RemoveShapes { layer, .. }
            | Self::RestoreShapes { layer, .. }
            | Self::ReplaceShapes { layer, .. }
            | Self::SetShapeStyle { layer, .. }
            | Self::RestoreStyles { layer, .. }
            | Self::ArrangeShapes { layer, .. } => Some(*layer),
            _ => None,
        }
    }
}
