use std::f32::consts::TAU;
use std::ops::RangeInclusive;

use thiserror::Error;

use super::WorldPoint;
use crate::document::{ObjectError, ObjectScale, Rotation};

/// Teto de objetos que um só traço cria.
///
/// # Examples
///
/// ```
/// assert_eq!(daidalos_core::geometry::MAX_SCATTER_PER_STROKE, 500);
/// ```
pub const MAX_SCATTER_PER_STROKE: usize = 500;

/// O pincel de dispersão já validado.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::ScatterSettings;
///
/// assert!(ScatterSettings::new(1.5, 3, 0.6..=1.1, true).is_ok());
/// assert!(ScatterSettings::new(1.5, 0, 0.6..=1.1, true).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScatterSettings {
    radius: f32,
    density: u8,
    scale_min: ObjectScale,
    scale_max: ObjectScale,
    random_rotation: bool,
}

/// Um objeto sorteado: onde, qual dos marcados, com que giro e escala.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{ScatterSettings, WorldPoint, scatter_along};
///
/// let settings = ScatterSettings::new(1.0, 1, 1.0..=1.0, false)?;
/// let placed = scatter_along(&[WorldPoint::new(0.0, 0.0)?], &settings, 1, 7);
/// assert_eq!((placed[0].choice, placed[0].scale.get()), (0, 1.0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScatterPlacement {
    /// Centro do objeto, sem snap.
    pub position: WorldPoint,
    /// Índice em `0..choices`.
    pub choice: usize,
    /// Giro sorteado, ou 0.
    pub rotation: Rotation,
    /// Escala sorteada na faixa do pincel.
    pub scale: ObjectScale,
}

/// Pincel recusado, citando o valor e a regra.
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{ScatterError, ScatterSettings};
///
/// assert_eq!(
///     ScatterSettings::new(1.0, 11, 1.0..=1.0, true),
///     Err(ScatterError::DensityOutOfRange { value: 11 })
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ScatterError {
    /// Raio fora de `0.5..=10` (ou `NaN`).
    #[error("scatter radius must be 0.5..=10 cells, got {value}")]
    RadiusOutOfRange {
        /// O raio recusado.
        value: f32,
    },
    /// Densidade fora de `1..=10`.
    #[error("scatter density must be 1..=10 objects per stamp, got {value}")]
    DensityOutOfRange {
        /// A densidade recusada.
        value: u8,
    },
    /// Escala mínima acima da máxima.
    #[error("scatter scale range must have min <= max, got {min}..={max}")]
    ScaleRangeInverted {
        /// O começo recebido.
        min: f32,
        /// O fim recebido.
        max: f32,
    },
    /// Um dos extremos não é uma [`ObjectScale`].
    #[error(transparent)]
    Scale(#[from] ObjectError),
}

impl ScatterSettings {
    /// Raio em `0.5..=10` células, densidade em `1..=10` objetos por carimbo e
    /// faixa de escala dentro da [`ObjectScale`].
    ///
    /// # Errors
    ///
    /// [`ScatterError`] com o primeiro valor recusado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::geometry::ScatterSettings;
    ///
    /// assert!(ScatterSettings::new(10.0, 10, 0.1..=10.0, false).is_ok());
    /// assert!(ScatterSettings::new(1.0, 1, 2.0..=1.0, false).is_err());
    /// ```
    pub fn new(
        radius: f32,
        density: u8,
        scales: RangeInclusive<f32>,
        random_rotation: bool,
    ) -> Result<Self, ScatterError> {
        if !(0.5..=10.0).contains(&radius) {
            return Err(ScatterError::RadiusOutOfRange { value: radius });
        }
        if !(1..=10).contains(&density) {
            return Err(ScatterError::DensityOutOfRange { value: density });
        }
        let (scale_min, scale_max) = scale_bounds(scales)?;
        Ok(Self {
            radius,
            density,
            scale_min,
            scale_max,
            random_rotation,
        })
    }

    /// Sorteia um objeto no disco. Consome sempre os mesmos números, para o
    /// giro ligado ou não deixar o resto da lista no lugar.
    fn placement(
        &self,
        center: WorldPoint,
        choices: usize,
        draws: &mut SplitMix64,
    ) -> ScatterPlacement {
        let choice = draws.index_below(choices);
        // a raiz espalha por área: sem ela os objetos se amontoam no centro
        let reach = self.radius * draws.unit().sqrt();
        let (sin, cos) = (draws.unit() * TAU).sin_cos();
        let turn = draws.unit() * 360.0;
        let (min, max) = (self.scale_min.get(), self.scale_max.get());
        let scale = min + (max - min) * draws.unit();
        ScatterPlacement {
            position: center.offset(reach * cos, reach * sin).unwrap_or(center),
            choice,
            rotation: Rotation::new(if self.random_rotation { turn } else { 0.0 })
                .unwrap_or_default(),
            scale: ObjectScale::new(scale).unwrap_or(self.scale_min),
        }
    }
}

/// Espalha objetos ao longo do traço: um carimbo no primeiro ponto e outro a
/// cada raio percorrido, cada um com `density` objetos no disco do raio. A
/// mesma semente repete a lista, e estender o traço só acrescenta no fim.
/// Vazio sem traço ou sem objeto para escolher (`choices` 0).
///
/// # Examples
///
/// ```
/// use daidalos_core::geometry::{ScatterSettings, WorldPoint, scatter_along};
///
/// let settings = ScatterSettings::new(1.0, 3, 0.6..=1.1, true)?;
/// let path = [WorldPoint::new(0.0, 0.0)?, WorldPoint::new(2.0, 0.0)?];
/// let placed = scatter_along(&path, &settings, 4, 42);
/// assert_eq!(placed.len(), 9);
/// assert_eq!(placed, scatter_along(&path, &settings, 4, 42));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn scatter_along(
    path: &[WorldPoint],
    settings: &ScatterSettings,
    choices: usize,
    seed: u64,
) -> Vec<ScatterPlacement> {
    if choices == 0 {
        return Vec::new();
    }
    let mut draws = SplitMix64(seed);
    stamp_centers(path, settings.radius)
        .into_iter()
        .flat_map(|center| std::iter::repeat_n(center, usize::from(settings.density)))
        .take(MAX_SCATTER_PER_STROKE)
        .map(|center| settings.placement(center, choices, &mut draws))
        .collect()
}

fn scale_bounds(scales: RangeInclusive<f32>) -> Result<(ObjectScale, ObjectScale), ScatterError> {
    let (min, max) = scales.into_inner();
    let bounds = (ObjectScale::new(min)?, ObjectScale::new(max)?);
    if min > max {
        return Err(ScatterError::ScaleRangeInverted { min, max });
    }
    Ok(bounds)
}

/// Os centros dos carimbos, no máximo um por objeto do teto.
fn stamp_centers(path: &[WorldPoint], spacing: f32) -> Vec<WorldPoint> {
    let Some(&first) = path.first() else {
        return Vec::new();
    };
    let mut centers = vec![first];
    let mut walked = 0.0;
    for pair in path.windows(2) {
        walked = stamp_segment(&mut centers, (pair[0], pair[1]), walked, spacing);
    }
    centers
}

/// Carimba o trecho e devolve o comprimento percorrido até o fim dele. O
/// carimbo `k` fica a `k × spacing` do começo, sem somar erro a cada passo.
fn stamp_segment(
    centers: &mut Vec<WorldPoint>,
    (from, to): (WorldPoint, WorldPoint),
    walked: f32,
    spacing: f32,
) -> f32 {
    let (dx, dy) = (to.x() - from.x(), to.y() - from.y());
    let length = dx.hypot(dy);
    let end = walked + length;
    while centers.len() < MAX_SCATTER_PER_STROKE {
        let at = f32::from(u16::try_from(centers.len()).unwrap_or(u16::MAX)) * spacing;
        if at > end {
            break;
        }
        let along = (at - walked) / length;
        centers.push(from.offset(dx * along, dy * along).unwrap_or(from));
    }
    end
}

/// Gerador `SplitMix64`: pequeno, igual em toda máquina e sem crate de sorteio.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Em `0.0..1.0`, pelos 16 bits altos (os que cabem exatos em `f32`).
    fn unit(&mut self) -> f32 {
        let [high, low, ..] = self.next_bits().to_be_bytes();
        f32::from(u16::from_be_bytes([high, low])) / 65_536.0
    }

    /// Em `0..bound`; `bound` não pode ser 0.
    fn index_below(&mut self, bound: usize) -> usize {
        let wide = u64::try_from(bound).unwrap_or(u64::MAX);
        usize::try_from(self.next_bits() % wide).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests;
