use crate::document::{Layer, MapDocument, OpeningKind, PlacedObject, Wall, WallSegment};
use crate::geometry::{OrientedBox, WorldPoint, wall_pieces};

/// O que barra a luz no documento: as paredes das camadas visíveis (porta
/// barra, vão de janela deixa passar) e as caixas dos objetos marcados.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use daidalos_core::lighting::LightBlockers;
///
/// let map = MapDocument::new(DocumentName::new("Cripta")?);
/// assert_eq!(LightBlockers::from_document(&map), LightBlockers::default());
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LightBlockers {
    walls: Vec<WallSegment>,
    boxes: Vec<OrientedBox>,
}

impl LightBlockers {
    /// Junta os bloqueadores; vale para todas as luzes do mesmo documento.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, MapDocument};
    /// use daidalos_core::lighting::LightBlockers;
    ///
    /// let map = MapDocument::new(DocumentName::new("Cripta")?);
    /// let blockers = LightBlockers::from_document(&map);
    /// assert_eq!(blockers, LightBlockers::default());
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub fn from_document(document: &MapDocument) -> Self {
        let layers = || document.layers().iter().filter(|layer| layer.visible());
        let walls = layers().flat_map(Layer::walls);
        let objects = layers().flat_map(Layer::objects);
        Self {
            walls: walls.flat_map(blocking_segments).collect(),
            boxes: objects
                .filter(|object| object.blocks_light)
                .map(PlacedObject::oriented_box)
                .collect(),
        }
    }

    /// Só os segmentos de parede.
    pub(super) fn wall_segments(&self) -> &[WallSegment] {
        &self.walls
    }

    /// Os segmentos que barram uma luz em `origin`: a caixa que contém a origem
    /// (a do próprio objeto aceso) fica de fora.
    pub(super) fn segments_around(&self, origin: WorldPoint) -> Vec<WallSegment> {
        let outside = self.boxes.iter().filter(|b| !b.contains(origin));
        let sides = outside.flat_map(|b| box_sides(*b));
        self.walls.iter().copied().chain(sides).collect()
    }
}

/// A parede menos os vãos de janela: a porta continua barrando.
fn blocking_segments(wall: &Wall) -> Vec<WallSegment> {
    wall_pieces(&without_doors(wall))
        .iter()
        .flat_map(|piece| piece.windows(2))
        .map(|pair| WallSegment {
            start: pair[0],
            end: pair[1],
        })
        .collect()
}

/// A mesma parede só com as janelas, para o `wall_pieces` abrir só elas.
#[expect(
    clippy::expect_used,
    reason = "tirar aberturas de uma parede válida a mantém válida"
)]
fn without_doors(wall: &Wall) -> Wall {
    let windows = wall
        .openings()
        .iter()
        .filter(|opening| opening.kind == OpeningKind::Window);
    Wall::new(
        wall.id(),
        wall.points().to_vec(),
        wall.is_closed(),
        wall.thickness(),
        wall.paint().clone(),
        windows.cloned().collect(),
    )
    .expect("a valid wall stays valid with fewer openings")
}

fn box_sides(blocker: OrientedBox) -> [WallSegment; 4] {
    let corners = blocker.corners();
    [0, 1, 2, 3].map(|side| WallSegment {
        start: corners[side],
        end: corners[(side + 1) % 4],
    })
}
