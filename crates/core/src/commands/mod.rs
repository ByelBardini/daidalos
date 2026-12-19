//! Os comandos de edição do documento e o histórico de desfazer/refazer.
//!
//! Toda edição do mapa passa por um [`EditCommand`]: aplicar devolve o
//! inverso, e o [`History`] guarda os inversos para desfazer e refazer.

mod apply;
mod batch;
mod error;
mod export_commands;
mod grid_commands;
mod history;
mod layer_commands;
mod lighting_commands;
mod note_commands;
mod object_commands;
mod shape_commands;
mod wall_commands;

pub use error::CommandError;
pub use history::{HISTORY_LIMIT, History};

use crate::document::{
    AreaFill, AreaId, ExportArea, GridSettings, Layer, LayerId, LayerName, LightArea, LightId,
    LightingSettings, Note, NoteId, ObjectId, Opacity, Paint, PlacedObject, PointLight, ShapeId,
    ShapeStroke, Wall, WallId,
};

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
    /// Troca itens do Chão por id, mantendo a ordem (mover, redimensionar,
    /// apagar com a borracha). Inverso: o mesmo comando com os de antes.
    ReplaceShapes {
        /// A camada.
        layer: LayerId,
        /// Os itens novos, cada um com o id do que substitui.
        shapes: Vec<AreaFill>,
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
    /// Muda a ordem de desenho das formas da camada: cada id vai para a
    /// posição pedida (0 = embaixo de todas). Inverso:
    /// [`EditCommand::ArrangeShapes`] com as posições de antes.
    ArrangeShapes {
        /// A camada.
        layer: LayerId,
        /// Posição e id de cada forma movida.
        order: Vec<(usize, ShapeId)>,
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
    /// Muda a ordem de desenho das paredes da camada: cada id vai para a
    /// posição pedida (0 = embaixo de todas). Inverso:
    /// [`EditCommand::ArrangeWalls`] com as posições de antes.
    ArrangeWalls {
        /// A camada de Paredes.
        layer: LayerId,
        /// Posição e id de cada parede movida.
        order: Vec<(usize, WallId)>,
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
    /// Troca a configuração de iluminação do mapa (liga, desliga, ambiente).
    /// Inverso: o mesmo comando com a de antes.
    SetLighting {
        /// A configuração nova.
        settings: LightingSettings,
    },
    /// Põe as luzes no topo da camada de Iluminação, na ordem da lista.
    /// Inverso: [`EditCommand::RemoveLights`]. Recusa camada de outro tipo,
    /// camada travada e id de luz repetido.
    AddLights {
        /// A camada de Iluminação.
        layer: LayerId,
        /// As luzes, com os ids novos.
        lights: Vec<PointLight>,
    },
    /// Tira as luzes da camada. Inverso: [`EditCommand::RestoreLights`]
    /// com cada luz e o índice de antes.
    RemoveLights {
        /// A camada de Iluminação.
        layer: LayerId,
        /// Todas precisam estar na camada.
        ids: Vec<LightId>,
    },
    /// Devolve luzes tiradas, cada uma no seu índice (em ordem
    /// crescente). Inverso: [`EditCommand::RemoveLights`].
    RestoreLights {
        /// A camada de Iluminação.
        layer: LayerId,
        /// `(índice, luz)`, do menor índice para o maior.
        lights: Vec<(usize, PointLight)>,
    },
    /// Troca, por id e mantendo a ordem, luzes que já estão na camada.
    /// Inverso: o mesmo comando com as de antes.
    ReplaceLights {
        /// A camada de Iluminação.
        layer: LayerId,
        /// As luzes novas, cada uma com o id da que substitui.
        lights: Vec<PointLight>,
    },
    /// Põe as áreas no topo da camada de Iluminação, na ordem da lista.
    /// Inverso: [`EditCommand::RemoveAreas`]. Recusa camada de outro tipo,
    /// camada travada e id de área repetido.
    AddAreas {
        /// A camada de Iluminação.
        layer: LayerId,
        /// As áreas, com os ids novos.
        areas: Vec<LightArea>,
    },
    /// Tira as áreas da camada. Inverso: [`EditCommand::RestoreAreas`]
    /// com cada área e o índice de antes.
    RemoveAreas {
        /// A camada de Iluminação.
        layer: LayerId,
        /// Todas precisam estar na camada.
        ids: Vec<AreaId>,
    },
    /// Devolve áreas tiradas, cada uma no seu índice (em ordem
    /// crescente). Inverso: [`EditCommand::RemoveAreas`].
    RestoreAreas {
        /// A camada de Iluminação.
        layer: LayerId,
        /// `(índice, área)`, do menor índice para o maior.
        areas: Vec<(usize, LightArea)>,
    },
    /// Troca, por id e mantendo a ordem, áreas que já estão na camada.
    /// Inverso: o mesmo comando com as de antes.
    ReplaceAreas {
        /// A camada de Iluminação.
        layer: LayerId,
        /// As áreas novas, cada uma com o id da que substitui.
        areas: Vec<LightArea>,
    },
    /// Põe as notas no fim da camada de Notas. Inverso:
    /// [`EditCommand::RemoveNotes`].
    AddNotes {
        /// A camada de Notas.
        layer: LayerId,
        /// As notas, com os ids novos.
        notes: Vec<Note>,
    },
    /// Tira as notas da camada. Inverso: [`EditCommand::RestoreNotes`].
    RemoveNotes {
        /// A camada de Notas.
        layer: LayerId,
        /// Todas precisam estar na camada.
        ids: Vec<NoteId>,
    },
    /// Devolve notas tiradas. Inverso: [`EditCommand::RemoveNotes`].
    RestoreNotes {
        /// A camada de Notas.
        layer: LayerId,
        /// `(índice, nota)`, do menor índice para o maior.
        notes: Vec<(usize, Note)>,
    },
    /// Troca notas por id, mantendo a ordem. Inverso: o mesmo com as de antes.
    ReplaceNotes {
        /// A camada de Notas.
        layer: LayerId,
        /// As notas novas, cada uma com o id da que substitui.
        notes: Vec<Note>,
    },
    /// Leva a nota para outra posição da camada (muda o número do pino).
    /// Inverso: o mesmo comando para o índice de origem.
    MoveNote {
        /// A camada de Notas.
        layer: LayerId,
        /// A nota.
        id: NoteId,
        /// A posição final, `0..` número de notas.
        to_index: usize,
    },
    /// Marca, troca ou tira (`None`) a área de exportação; não depende de
    /// camada nem de trava. Inverso: o mesmo comando com a de antes.
    SetExportArea {
        /// A área nova.
        area: Option<ExportArea>,
    },
    /// Troca a aparência do grid do mapa (cor, opacidade, espessura, traçado
    /// e se aparece); não depende de camada nem de trava. Inverso: o mesmo
    /// comando com o grid de antes.
    SetGrid {
        /// O grid novo.
        settings: GridSettings,
    },
    /// Vários comandos como um passo só: aplica em ordem e, se um falha,
    /// desfaz os já aplicados (atômico). Inverso: `Batch` dos inversos, do
    /// último para o primeiro.
    Batch(Vec<EditCommand>),
}

#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod tests;
