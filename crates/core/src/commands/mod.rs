//! Os comandos de edição do documento e o histórico de desfazer/refazer.
//!
//! Toda edição do mapa passa por um [`EditCommand`]: aplicar devolve o
//! inverso, e o [`History`] guarda os inversos para desfazer e refazer.

mod error;
mod history;
mod layer_commands;
mod object_commands;
mod shape_commands;
mod wall_commands;

pub use error::CommandError;
pub use history::{HISTORY_LIMIT, History};

use crate::document::{
    AreaFill, Layer, LayerId, LayerName, MapDocument, ObjectId, Opacity, Paint, PlacedObject,
    ShapeId, ShapeStroke, Wall, WallId,
};
use crate::geometry::ShapeGeometry;
use shape_commands::StylePatch;

/// Uma edição do documento. [`EditCommand::apply`] devolve o comando que a
/// desfaz; um comando recusado não muda o documento.
///
/// # Examples
///
/// ```
/// use daidalos_core::commands::EditCommand;
/// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
///
/// let mut map = MapDocument::new(DocumentName::new("Cripta")?);
/// let before = map.clone();
/// let inverse = EditCommand::SetLayerLocked { id: LayerId::FIRST, locked: true }.apply(&mut map)?;
/// assert!(map.layers()[0].locked());
/// inverse.apply(&mut map)?;
/// assert_eq!(map, before);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum EditCommand {
    /// Põe a camada na posição `index` (0 = embaixo de todas). Inverso:
    /// [`EditCommand::RemoveLayer`].
    AddLayer {
        /// A camada, com o conteúdo.
        layer: Layer,
        /// A posição, `0..=` número de camadas.
        index: usize,
    },
    /// Tira a camada. Inverso: [`EditCommand::AddLayer`] com o conteúdo e a
    /// posição de antes.
    RemoveLayer {
        /// A camada.
        id: LayerId,
    },
    /// Troca o nome da camada.
    RenameLayer {
        /// A camada.
        id: LayerId,
        /// O nome novo.
        name: LayerName,
    },
    /// Leva a camada para a posição `to_index` da lista (0 = embaixo).
    MoveLayer {
        /// A camada.
        id: LayerId,
        /// A posição final, `0..` número de camadas.
        to_index: usize,
    },
    /// Mostra ou oculta a camada.
    SetLayerVisible {
        /// A camada.
        id: LayerId,
        /// Se aparece.
        visible: bool,
    },
    /// Trava ou destrava a camada.
    SetLayerLocked {
        /// A camada.
        id: LayerId,
        /// Se recusa edição de forma.
        locked: bool,
    },
    /// Troca a opacidade da camada.
    SetLayerOpacity {
        /// A camada.
        id: LayerId,
        /// A opacidade nova.
        opacity: Opacity,
    },
    /// Põe a forma no topo da camada. Inverso: [`EditCommand::RemoveShapes`].
    /// Recusa camada travada e id de forma que já existe no documento.
    AddShape {
        /// A camada.
        layer: LayerId,
        /// A forma, com o id novo.
        shape: AreaFill,
    },
    /// Tira as formas da camada. Inverso: [`EditCommand::RestoreShapes`] com
    /// cada forma e o índice de antes.
    RemoveShapes {
        /// A camada.
        layer: LayerId,
        /// As formas; todas precisam estar na camada.
        ids: Vec<ShapeId>,
    },
    /// Devolve formas tiradas, cada uma no seu índice (em ordem crescente).
    /// Inverso: [`EditCommand::RemoveShapes`].
    RestoreShapes {
        /// A camada.
        layer: LayerId,
        /// `(índice, forma)`, do menor índice para o maior.
        shapes: Vec<(usize, AreaFill)>,
    },
    /// Troca a geometria das formas (mover e redimensionar). Inverso: o mesmo
    /// comando com as geometrias de antes.
    ReplaceGeometry {
        /// A camada.
        layer: LayerId,
        /// A geometria nova de cada forma.
        changes: Vec<(ShapeId, ShapeGeometry)>,
    },
    /// Troca o preenchimento e/ou o contorno das formas. Inverso:
    /// [`EditCommand::RestoreStyles`] com o estilo de antes de cada uma.
    SetShapeStyle {
        /// A camada.
        layer: LayerId,
        /// As formas.
        ids: Vec<ShapeId>,
        /// O preenchimento novo; `None` não mexe, `Some(None)` tira o
        /// preenchimento.
        fill: Option<Option<Paint>>,
        /// O contorno novo; `None` não mexe, `Some(None)` tira o contorno.
        stroke: Option<Option<ShapeStroke>>,
    },
    /// Põe em cada forma o seu estilo. Inverso: o mesmo comando com os
    /// estilos de antes.
    RestoreStyles {
        /// A camada.
        layer: LayerId,
        /// `(forma, preenchimento, contorno)`.
        styles: Vec<(ShapeId, Option<Paint>, Option<ShapeStroke>)>,
    },
    /// Põe a parede no topo da camada de Paredes. Inverso:
    /// [`EditCommand::RemoveWalls`]. Recusa camada de Chão, camada travada e
    /// id de parede ou de abertura que já existe no documento.
    AddWall {
        /// A camada de Paredes.
        layer: LayerId,
        /// A parede, com os ids novos.
        wall: Wall,
    },
    /// Tira as paredes da camada. Inverso: [`EditCommand::RestoreWalls`] com
    /// cada parede inteira (aberturas incluídas) e o índice de antes.
    RemoveWalls {
        /// A camada de Paredes.
        layer: LayerId,
        /// As paredes; todas precisam estar na camada.
        ids: Vec<WallId>,
    },
    /// Devolve paredes tiradas, cada uma no seu índice (em ordem crescente).
    /// Inverso: [`EditCommand::RemoveWalls`].
    RestoreWalls {
        /// A camada de Paredes.
        layer: LayerId,
        /// `(índice, parede)`, do menor índice para o maior.
        walls: Vec<(usize, Wall)>,
    },
    /// Troca, por id e mantendo a ordem, paredes que já estão na camada
    /// (mover, editar vértices e aberturas, estilo): um passo para várias.
    /// Inverso: o mesmo comando com as paredes de antes.
    ReplaceWalls {
        /// A camada de Paredes.
        layer: LayerId,
        /// As paredes novas, cada uma com o id da que substitui.
        walls: Vec<Wall>,
    },
    /// Põe os objetos no topo da camada de Objetos, na ordem da lista (um
    /// carimbo da dispersão é um passo só). Inverso:
    /// [`EditCommand::RemoveObjects`]. Recusa camada de outro tipo, camada
    /// travada e id de objeto repetido.
    AddObjects {
        /// A camada de Objetos.
        layer: LayerId,
        /// Os objetos, com os ids novos.
        objects: Vec<PlacedObject>,
    },
    /// Tira os objetos da camada. Inverso: [`EditCommand::RestoreObjects`]
    /// com cada objeto e o índice de antes.
    RemoveObjects {
        /// A camada de Objetos.
        layer: LayerId,
        /// Os objetos; todos precisam estar na camada.
        ids: Vec<ObjectId>,
    },
    /// Devolve objetos tirados, cada um no seu índice (em ordem crescente).
    /// Inverso: [`EditCommand::RemoveObjects`].
    RestoreObjects {
        /// A camada de Objetos.
        layer: LayerId,
        /// `(índice, objeto)`, do menor índice para o maior.
        objects: Vec<(usize, PlacedObject)>,
    },
    /// Muda a ordem de desenho dentro da camada: cada id vai para a posição
    /// pedida (0 = embaixo de todos), em ordem crescente de posição. Inverso:
    /// [`EditCommand::ArrangeObjects`] com as posições de antes.
    ArrangeObjects {
        /// A camada.
        layer: LayerId,
        /// Posição e id de cada objeto movido.
        order: Vec<(usize, ObjectId)>,
    },
    /// Troca, por id e mantendo a ordem, objetos que já estão na camada
    /// (mover, girar, escalar, espelhar). Inverso: o mesmo comando com os
    /// objetos de antes.
    ReplaceObjects {
        /// A camada de Objetos.
        layer: LayerId,
        /// Os objetos novos, cada um com o id do que substitui.
        objects: Vec<PlacedObject>,
    },
    /// Vários comandos como um passo só: aplica em ordem e, se um falha,
    /// desfaz os já aplicados (atômico). Inverso: `Batch` dos inversos, do
    /// último para o primeiro.
    Batch(Vec<EditCommand>),
}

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
            Self::ReplaceGeometry { layer, changes } => {
                shape_commands::replace_geometry(document, layer, changes)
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
            Self::AddWall { layer, wall } => wall_commands::add_wall(document, layer, wall),
            Self::RemoveWalls { layer, ids } => wall_commands::remove_walls(document, layer, &ids),
            Self::RestoreWalls { layer, walls } => {
                wall_commands::restore_walls(document, layer, walls)
            }
            Self::ReplaceWalls { layer, walls } => {
                wall_commands::replace_walls(document, layer, walls)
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
            Self::Batch(commands) => apply_batch(document, commands),
        }
    }

    /// A camada de um comando de forma; esses só valem na camada de Chão.
    const fn shape_layer(&self) -> Option<LayerId> {
        match self {
            Self::AddShape { layer, .. }
            | Self::RemoveShapes { layer, .. }
            | Self::RestoreShapes { layer, .. }
            | Self::ReplaceGeometry { layer, .. }
            | Self::SetShapeStyle { layer, .. }
            | Self::RestoreStyles { layer, .. } => Some(*layer),
            _ => None,
        }
    }
}

fn apply_batch(
    document: &mut MapDocument,
    commands: Vec<EditCommand>,
) -> Result<EditCommand, CommandError> {
    let mut inverses = Vec::with_capacity(commands.len());
    for command in commands {
        match command.apply(document) {
            Ok(inverse) => inverses.push(inverse),
            Err(refused) => {
                roll_back(document, inverses);
                return Err(refused);
            }
        }
    }
    inverses.reverse();
    Ok(EditCommand::Batch(inverses))
}

#[expect(
    clippy::expect_used,
    reason = "o inverso de um comando que acabou de ser aplicado vale no documento que ele deixou"
)]
fn roll_back(document: &mut MapDocument, inverses: Vec<EditCommand>) {
    for inverse in inverses.into_iter().rev() {
        inverse
            .apply(document)
            .expect("the inverse of a command just applied always applies");
    }
}

#[cfg(test)]
mod fixtures {
    use uuid::Uuid;

    use crate::document::{
        AreaFill, Color, DocumentName, Layer, LayerId, LayerName, MapDocument, Paint, ShapeId,
    };
    use crate::geometry::{ShapeGeometry, WorldPoint};

    pub(super) fn layer_id(n: u128) -> LayerId {
        LayerId::from_uuid(Uuid::from_u128(n))
    }

    pub(super) fn layer(n: u128) -> Layer {
        Layer::floor(layer_id(n), LayerName::new(&format!("Camada {n}")).unwrap())
    }

    /// A camada "Chão" de sempre embaixo e as camadas 2..=`count` por cima.
    pub(super) fn document_with_layers(count: u128) -> MapDocument {
        let mut document = MapDocument::new(DocumentName::new("Cripta").unwrap());
        document.layers_mut().truncate(1);
        document.layers_mut().extend((2..=count).map(layer));
        document
    }

    pub(super) fn with_shapes(mut target: Layer, ids: &[u128]) -> Layer {
        for &id in ids {
            let center = WorldPoint::new(0.0, 0.0).unwrap();
            let circle = ShapeGeometry::ellipse(center, 1.0, 1.0).unwrap();
            let shape_id = ShapeId::from_uuid(Uuid::from_u128(id));
            let shape = AreaFill::new(
                shape_id,
                circle,
                Some(Paint::Solid(Color::rgb(0, 0, 0))),
                None,
            );
            target.shapes_mut().push(shape);
        }
        target
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{document_with_layers, layer, layer_id};
    use super::*;

    fn hide(id: LayerId) -> EditCommand {
        EditCommand::SetLayerVisible { id, visible: false }
    }

    #[test]
    fn batch_applies_in_order_and_inverse_runs_backwards() {
        let before = document_with_layers(1);
        let mut document = before.clone();
        let add = EditCommand::AddLayer {
            layer: layer(2),
            index: 1,
        };
        let batch = EditCommand::Batch(vec![add, hide(layer_id(2))]);
        let inverse = batch.apply(&mut document).unwrap();
        assert!(!document.layers()[1].visible());
        let expected = EditCommand::Batch(vec![
            EditCommand::SetLayerVisible {
                id: layer_id(2),
                visible: true,
            },
            EditCommand::RemoveLayer { id: layer_id(2) },
        ]);
        assert_eq!(inverse, expected);
        inverse.apply(&mut document).unwrap();
        assert_eq!(document, before);
    }

    #[test]
    fn batch_with_invalid_second_command_refuses_and_leaves_document_as_before() {
        let before = document_with_layers(2);
        let mut document = before.clone();
        let batch = EditCommand::Batch(vec![
            hide(LayerId::FIRST),
            EditCommand::RemoveLayer { id: layer_id(99) },
            hide(layer_id(2)),
        ]);
        let refused = batch.apply(&mut document).unwrap_err();
        assert_eq!(refused, CommandError::LayerNotFound { id: layer_id(99) });
        assert_eq!(document, before);
    }

    #[test]
    fn empty_batch_changes_nothing_and_inverts_to_empty_batch() {
        let mut document = document_with_layers(1);
        let inverse = EditCommand::Batch(Vec::new()).apply(&mut document).unwrap();
        assert_eq!(inverse, EditCommand::Batch(Vec::new()));
        assert_eq!(document, document_with_layers(1));
    }
}
