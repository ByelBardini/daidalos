//! Onde o sprite de uma porta ou janela cai no mundo: a única conta, usada pela
//! exportação, pelo SVG do editor e pela área do mapa.

use super::{WorldError, WorldPoint, WorldRect};
use crate::document::{Opening, OpeningSprite, Wall, WallSegment};

/// Quanto o sprite passa da espessura da parede, na altura, em células.
const HEIGHT_BEYOND_WALL: f32 = 0.36;
/// Ponta da folha que não estica, em células: os 70 px de cada lado da imagem.
const CAP: f32 = 0.25;
/// A mesma ponta, como fração da largura da imagem (70 de 280).
const CAP_SOURCE: f32 = 0.25;
/// Lado do batente ao longo da parede.
const JAMB_ALONG: f32 = 0.08;
/// Quanto o batente passa da espessura, através da parede.
const JAMB_BEYOND_WALL: f32 = 0.1;
/// Meio menor que isto não vira fatia.
const NO_MIDDLE: f32 = 1e-4;

/// Um trecho vertical da imagem e onde ele cai.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::SpriteSlice;
///
/// let slice = SpriteSlice { from: 0.0, to: 0.25, transform: [2.0, 0.0, 0.0, 4.0, 1.0, 1.0] };
/// let corner = slice.at(1.0, 1.0)?;
/// assert_eq!((corner.x(), corner.y()), (3.0, 5.0));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteSlice {
    /// Onde o trecho começa na imagem, de 0 (esquerda) a 1.
    pub from: f32,
    /// Onde o trecho termina na imagem.
    pub to: f32,
    /// Leva o quadro unitário do trecho ao mundo, na ordem do `matrix()` do
    /// SVG `[a, b, c, d, e, f]`: `x = a·u + c·v + e` e `y = b·u + d·v + f`,
    /// com `u` de `from` a `to` e `v` de cima a baixo da imagem.
    pub transform: [f32; 6],
}

impl SpriteSlice {
    /// O ponto do mundo em `(u, v)` do quadro unitário.
    ///
    /// # Errors
    ///
    /// [`WorldError::NonFinite`] quando a conta passa do alcance de `f32`.
    ///
    /// # Examples
    ///
    /// Ver [`SpriteSlice`].
    pub fn at(&self, across: f32, down: f32) -> Result<WorldPoint, WorldError> {
        let [ux, uy, vx, vy, left, top] = self.transform;
        WorldPoint::new(
            ux * across + vx * down + left,
            uy * across + vy * down + top,
        )
    }
}

/// O desenho de uma abertura em mundo.
///
/// # Examples
///
/// Ver [`opening_layout`].
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningLayout {
    /// As fatias do sprite, folha por folha, da dobradiça para a ponta.
    pub slices: Vec<SpriteSlice>,
    /// Os batentes das duas pontas do vão, desenhados por cima das fatias.
    pub jambs: [[WorldPoint; 4]; 2],
    /// A caixa de tudo o que se desenha, folha aberta incluída.
    pub bounds: WorldRect,
}

/// Onde desenhar `opening` de `wall`. `None` quando o segmento dela não existe
/// na parede ou a conta sai do mundo.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{
///     Color, Opening, OpeningId, OpeningKind, OpeningSprite, OpeningWidth, Paint, SegmentFraction,
///     Wall, WallId, WallThickness,
/// };
/// use daidalos_core::geometry::{WorldPoint, opening_layout};
/// use uuid::Uuid;
///
/// let door = Opening {
///     id: OpeningId::from_uuid(Uuid::from_u128(2)),
///     kind: OpeningKind::Door,
///     segment: 0,
///     center: SegmentFraction::MIDDLE,
///     width: OpeningWidth::DEFAULT,
///     sprite: OpeningSprite::DoorWood,
///     open: false,
///     flip_x: false,
///     flip_y: false,
/// };
/// let wall = Wall::new(
///     WallId::from_uuid(Uuid::from_u128(1)),
///     vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(4.0, 0.0)?],
///     false,
///     WallThickness::DEFAULT,
///     Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
///     vec![door.clone()],
/// )?;
/// let layout = opening_layout(&wall, &door).expect("the segment exists");
/// assert_eq!(layout.slices.len(), 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn opening_layout(wall: &Wall, opening: &Opening) -> Option<OpeningLayout> {
    let segment = wall.segments().nth(opening.segment)?;
    let gap = Gap::of(segment, opening);
    let height = wall.thickness().get() + HEIGHT_BEYOND_WALL;
    let slices: Vec<SpriteSlice> = gap
        .leaves(opening)
        .into_iter()
        .flat_map(|leaf| leaf.slices(height))
        .collect();
    let jambs = gap.jambs(wall.thickness().get() + JAMB_BEYOND_WALL)?;
    let bounds = bounds_of(&slices, &jambs)?;
    Some(OpeningLayout {
        slices,
        jambs,
        bounds,
    })
}

/// Um vetor em células.
#[derive(Debug, Clone, Copy)]
struct Step(f32, f32);

impl Step {
    fn times(self, factor: f32) -> Self {
        Self(self.0 * factor, self.1 * factor)
    }

    fn plus(self, other: Self) -> Self {
        Self(self.0 + other.0, self.1 + other.1)
    }
}

/// O vão no segmento: o centro, a direção, a normal positiva e a meia largura.
#[derive(Clone, Copy)]
struct Gap {
    center: Step,
    along: Step,
    normal: Step,
    half: f32,
}

impl Gap {
    /// A `Wall` garante que o vão cabe, então o segmento tem comprimento.
    fn of(segment: WallSegment, opening: &Opening) -> Self {
        let start = Step(segment.start.x(), segment.start.y());
        let delta = Step(segment.end.x() - start.0, segment.end.y() - start.1);
        let along = delta.times(segment.length().recip());
        Self {
            center: start.plus(delta.times(opening.center.get())),
            along,
            normal: Step(-along.1, along.0),
            half: opening.width.get() / 2.0,
        }
    }

    /// As folhas: uma do vão inteiro ou, na porta dupla, duas espelhadas de
    /// meio vão, cada uma na sua ponta.
    fn leaves(self, opening: &Opening) -> Vec<Leaf> {
        let hinge_side = if opening.flip_x { -1.0 } else { 1.0 };
        let opening_side = if opening.flip_y { -1.0 } else { 1.0 };
        let double = opening.sprite == OpeningSprite::DoorDouble;
        let sides: &[f32] = if double { &[1.0, -1.0] } else { &[1.0] };
        let length = opening.width.get() / if double { 2.0 } else { 1.0 };
        sides
            .iter()
            .map(|side| {
                let along = self.along.times(side * hinge_side);
                let leaf = Leaf {
                    hinge: self.center.plus(along.times(-self.half)),
                    along,
                    across: self.normal.times(opening_side),
                    length,
                };
                if opening.open { leaf.swung() } else { leaf }
            })
            .collect()
    }

    /// Os dois batentes, por dentro de cada ponta do vão.
    fn jambs(self, depth: f32) -> Option<[[WorldPoint; 4]; 2]> {
        let jamb = |side: f32| {
            let end = self.center.plus(self.along.times(side * self.half));
            let inward = end.plus(self.along.times(-side * JAMB_ALONG));
            let out = self.normal.times(depth / 2.0);
            let back = self.normal.times(-depth / 2.0);
            let corners = [
                end.plus(back),
                inward.plus(back),
                inward.plus(out),
                end.plus(out),
            ];
            let points = corners.map(|Step(x, y)| WorldPoint::new(x, y).ok());
            let [first, second, third, fourth] = points;
            Some([first?, second?, third?, fourth?])
        };
        Some([jamb(-1.0)?, jamb(1.0)?])
    }
}

/// Uma folha: a dobradiça, para onde ela se estende e o lado de baixo da
/// imagem.
#[derive(Clone, Copy)]
struct Leaf {
    hinge: Step,
    along: Step,
    across: Step,
    length: f32,
}

impl Leaf {
    /// Girada 90° na dobradiça para o lado de `across`, sem virar a imagem.
    fn swung(self) -> Self {
        Self {
            along: self.across,
            across: self.along.times(-1.0),
            ..self
        }
    }

    /// As duas pontas e o meio que estica; o meio sem largura fica de fora.
    fn slices(self, height: f32) -> impl Iterator<Item = SpriteSlice> {
        let cap = CAP.min(self.length / 2.0);
        let far = self.length - cap;
        let cuts = [
            (0.0, CAP_SOURCE, 0.0, cap),
            (CAP_SOURCE, 1.0 - CAP_SOURCE, cap, far),
            (1.0 - CAP_SOURCE, 1.0, far, self.length),
        ];
        cuts.into_iter()
            .filter(|&(_, _, start, end)| end - start > NO_MIDDLE)
            .map(move |(from, to, start, end)| {
                let side = self.along.times(end - start);
                let drop = self.across.times(height);
                let corner = self.hinge.plus(self.along.times(start));
                let origin = corner.plus(self.across.times(-height / 2.0));
                SpriteSlice {
                    from,
                    to,
                    transform: [side.0, side.1, drop.0, drop.1, origin.0, origin.1],
                }
            })
    }
}

/// A caixa das fatias inteiras e dos batentes.
fn bounds_of(slices: &[SpriteSlice], jambs: &[[WorldPoint; 4]; 2]) -> Option<WorldRect> {
    let unit = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let drawn = slices
        .iter()
        .flat_map(|slice| unit.map(|(across, down)| slice.at(across, down).ok()));
    drawn
        .flatten()
        .chain(jambs.iter().flatten().copied())
        .map(|at| WorldRect::from_corners(at, at))
        .reduce(WorldRect::union)
}

#[cfg(test)]
mod tests;
