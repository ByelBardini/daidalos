use crate::document::{Layer, MapDocument, OpeningKind, PlacedObject, Wall, WallSegment};
use crate::geometry::{OrientedBox, WorldPoint, wall_pieces};

/// O que barra a luz no documento: as paredes das camadas visíveis (porta
/// fechada barra; vão de janela e de porta aberta deixam passar) e as caixas
/// dos objetos marcados.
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

/// A parede menos os vãos de janela e de porta aberta: a porta fechada barra.
fn blocking_segments(wall: &Wall) -> Vec<WallSegment> {
    wall_pieces(&see_through_only(wall))
        .iter()
        .flat_map(|piece| piece.windows(2))
        .map(|pair| WallSegment {
            start: pair[0],
            end: pair[1],
        })
        .collect()
}

/// A mesma parede só com o que a luz atravessa, para o `wall_pieces` abrir só
/// esses vãos.
#[expect(
    clippy::expect_used,
    reason = "tirar aberturas de uma parede válida a mantém válida"
)]
fn see_through_only(wall: &Wall) -> Wall {
    let holes = wall
        .openings()
        .iter()
        .filter(|opening| opening.kind == OpeningKind::Window || opening.open);
    Wall::new(
        wall.id(),
        wall.points().to_vec(),
        wall.is_closed(),
        wall.thickness(),
        wall.paint().clone(),
        holes.cloned().collect(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::test_support::{map_with, opening, wall};

    /// Quantos trechos barram a luz numa parede com a abertura.
    fn pieces_with(kind: OpeningKind, open: bool) -> usize {
        let mut hole = opening(kind);
        hole.open = open;
        let walls = vec![wall(1, &[(0.0, 0.0), (4.0, 0.0)], vec![hole])];
        let map = map_with(walls, Vec::new());
        LightBlockers::from_document(&map).wall_segments().len()
    }

    #[test]
    fn closed_door_blocks_the_whole_segment() {
        assert_eq!(pieces_with(OpeningKind::Door, false), 1);
    }

    #[test]
    fn open_door_lets_the_light_through_the_gap() {
        assert_eq!(pieces_with(OpeningKind::Door, true), 2);
    }

    #[test]
    fn window_keeps_letting_the_light_through() {
        assert_eq!(pieces_with(OpeningKind::Window, false), 2);
    }
}
