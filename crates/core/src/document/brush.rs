//! Os valores do traço de pincel (e da borracha): largura, desfoque da borda e
//! o caminho por onde passou.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::geometry::WorldPoint;

/// Largura do traço em células, garantida em `0.25..=10.0`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::BrushWidth;
///
/// assert_eq!(BrushWidth::new(0.25)?.get(), 0.25);
/// assert!(BrushWidth::new(10.5).is_err());
/// # Ok::<(), daidalos_core::document::BrushError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct BrushWidth(f32);

/// Quanto a borda do traço desfoca: 0 é borda dura, 1 o máximo.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::Softness;
///
/// assert_eq!(Softness::new(0.6)?.get(), 0.6);
/// assert!(Softness::new(1.1).is_err());
/// # Ok::<(), daidalos_core::document::BrushError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Softness(f32);

/// Como desenhar a borda de um traço: um miolo cheio mais estreito, borrado
/// por um desfoque gaussiano.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{BrushWidth, Softness};
///
/// let edge = Softness::new(1.0)?.edge(BrushWidth::new(2.0)?);
/// assert_eq!((edge.core_width, edge.deviation), (1.0, 0.25));
/// # Ok::<(), daidalos_core::document::BrushError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftEdge {
    /// Largura do traço a desenhar antes do desfoque, em células.
    pub core_width: f32,
    /// Desvio-padrão do desfoque, em células; 0 é borda dura.
    pub deviation: f32,
}

/// Valor de traço recusado, citando o que veio e o que se espera.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::BrushWidth;
///
/// let refused = BrushWidth::new(0.2).unwrap_err();
/// assert_eq!(refused.to_string(), "brush width must be 0.25..=10 cells, got 0.2");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum BrushError {
    /// Largura fora de `0.25..=10.0` células, ou `NaN`.
    #[error("brush width must be 0.25..=10 cells, got {value}")]
    Width {
        /// A largura recusada.
        value: f32,
    },
    /// Desfoque fora de `0.0..=1.0`, ou `NaN`.
    #[error("softness must be 0.0..=1.0, got {value}")]
    Softness {
        /// O desfoque recusado.
        value: f32,
    },
    /// Traço sem nenhum ponto.
    #[error("brush stroke must have >= 1 point, got 0")]
    NoPoints,
}

/// Um traço: os pontos por onde o pincel passou, a largura e o desfoque. Um
/// ponto só é uma bolinha.
///
/// No JSON é `{"points":[[0,0],[2,1]],"width":2.0,"softness":0.5}`; ler passa
/// pelo construtor.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{BrushPath, BrushWidth, Softness};
/// use daidalos_core::geometry::WorldPoint;
///
/// let dab = BrushPath::new(vec![WorldPoint::new(1.0, 1.0)?], BrushWidth::DEFAULT, Softness::DEFAULT)?;
/// assert_eq!(dab.points(), [WorldPoint::new(1.0, 1.0)?]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawBrushPath")]
pub struct BrushPath {
    points: Vec<WorldPoint>,
    width: BrushWidth,
    softness: Softness,
}

/// O traço como gravado, antes de passar pelo construtor.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBrushPath {
    points: Vec<WorldPoint>,
    width: BrushWidth,
    softness: Softness,
}

impl BrushWidth {
    /// A largura de um pincel recém-escolhido: 2 células.
    pub const DEFAULT: Self = Self(2.0);

    /// Aceita `0.25..=10.0` células.
    ///
    /// # Errors
    ///
    /// [`BrushError::Width`] fora da faixa ou para `NaN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::BrushWidth;
    ///
    /// assert!(BrushWidth::new(10.0).is_ok());
    /// assert!(BrushWidth::new(f32::NAN).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, BrushError> {
        if !(0.25..=10.0).contains(&value) {
            return Err(BrushError::Width { value });
        }
        Ok(Self(value))
    }

    /// A largura em células.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::BrushWidth;
    ///
    /// assert_eq!(BrushWidth::DEFAULT.get(), 2.0);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Softness {
    /// Borda dura.
    pub const DEFAULT: Self = Self(0.0);

    /// Aceita `0.0..=1.0`.
    ///
    /// # Errors
    ///
    /// [`BrushError::Softness`] fora da faixa ou para `NaN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Softness;
    ///
    /// assert!(Softness::new(0.0).is_ok());
    /// assert!(Softness::new(-0.1).is_err());
    /// ```
    pub fn new(value: f32) -> Result<Self, BrushError> {
        if !(0.0..=1.0).contains(&value) {
            return Err(BrushError::Softness { value });
        }
        Ok(Self(value))
    }

    /// O desfoque, de 0 a 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::Softness;
    ///
    /// assert_eq!(Softness::DEFAULT.get(), 0.0);
    /// ```
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// A borda de um traço desta largura. A faixa desfocada é
    /// `desfoque × largura / 2`: o miolo encolhe esse tanto e o desvio é um
    /// quarto dele, então o desfoque não passa da largura pedida.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{BrushWidth, Softness};
    ///
    /// let hard = Softness::DEFAULT.edge(BrushWidth::DEFAULT);
    /// assert_eq!((hard.core_width, hard.deviation), (2.0, 0.0));
    /// ```
    #[must_use]
    pub fn edge(self, width: BrushWidth) -> SoftEdge {
        let feather = self.0 * width.get() / 2.0;
        SoftEdge {
            core_width: width.get() - feather,
            deviation: feather / 4.0,
        }
    }
}

impl BrushPath {
    /// O traço pelos pontos na ordem percorrida.
    ///
    /// # Errors
    ///
    /// [`BrushError::NoPoints`] com a lista vazia.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{BrushPath, BrushWidth, Softness};
    ///
    /// let empty = BrushPath::new(vec![], BrushWidth::DEFAULT, Softness::DEFAULT);
    /// assert!(empty.is_err());
    /// ```
    pub fn new(
        points: Vec<WorldPoint>,
        width: BrushWidth,
        softness: Softness,
    ) -> Result<Self, BrushError> {
        if points.is_empty() {
            return Err(BrushError::NoPoints);
        }
        Ok(Self {
            points,
            width,
            softness,
        })
    }

    /// Os pontos do caminho; sempre pelo menos um.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{BrushPath, BrushWidth, Softness};
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let path = vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(2.0, 1.0)?];
    /// let stroke = BrushPath::new(path.clone(), BrushWidth::DEFAULT, Softness::DEFAULT)?;
    /// assert_eq!(stroke.points(), path);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn points(&self) -> &[WorldPoint] {
        &self.points
    }

    /// A largura do traço.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{BrushPath, BrushWidth, Softness};
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let dab = BrushPath::new(vec![WorldPoint::new(0.0, 0.0)?], BrushWidth::DEFAULT, Softness::DEFAULT)?;
    /// assert_eq!(dab.width(), BrushWidth::DEFAULT);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn width(&self) -> BrushWidth {
        self.width
    }

    /// O desfoque da borda.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{BrushPath, BrushWidth, Softness};
    /// use daidalos_core::geometry::WorldPoint;
    ///
    /// let dab = BrushPath::new(vec![WorldPoint::new(0.0, 0.0)?], BrushWidth::DEFAULT, Softness::DEFAULT)?;
    /// assert_eq!(dab.softness(), Softness::DEFAULT);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn softness(&self) -> Softness {
        self.softness
    }
}

impl Default for BrushWidth {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Default for Softness {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl TryFrom<f32> for BrushWidth {
    type Error = BrushError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<BrushWidth> for f32 {
    fn from(width: BrushWidth) -> Self {
        width.get()
    }
}

impl TryFrom<f32> for Softness {
    type Error = BrushError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Softness> for f32 {
    fn from(softness: Softness) -> Self {
        softness.get()
    }
}

impl TryFrom<RawBrushPath> for BrushPath {
    type Error = BrushError;

    fn try_from(raw: RawBrushPath) -> Result<Self, Self::Error> {
        Self::new(raw.points, raw.width, raw.softness)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    #[test]
    fn brush_width_accepts_both_ends_of_the_range() {
        for value in [0.25, 10.0] {
            assert_eq!(BrushWidth::new(value).unwrap().get(), value);
        }
        assert_eq!(BrushWidth::default().get(), 2.0);
    }

    #[test]
    fn brush_width_outside_the_range_is_refused_citing_the_value() {
        for value in [0.2, 10.5, f32::NAN, f32::INFINITY] {
            let message = BrushWidth::new(value).unwrap_err().to_string();
            assert_eq!(
                message,
                format!("brush width must be 0.25..=10 cells, got {value}")
            );
        }
    }

    #[test]
    fn softness_accepts_both_ends_and_refuses_the_rest_citing_the_value() {
        for value in [0.0, 1.0] {
            assert_eq!(Softness::new(value).unwrap().get(), value);
        }
        assert_eq!(Softness::default().get(), 0.0);
        for value in [-0.1, 1.1, f32::NAN] {
            let message = Softness::new(value).unwrap_err().to_string();
            assert_eq!(message, format!("softness must be 0.0..=1.0, got {value}"));
        }
    }

    #[test]
    fn soft_edge_narrows_the_core_and_blurs_a_quarter_of_the_feather() {
        const CASES: [(f32, f32, f32, f32); 4] = [
            (2.0, 0.0, 2.0, 0.0),
            (2.0, 1.0, 1.0, 0.25),
            (2.0, 0.5, 1.5, 0.125),
            (8.0, 1.0, 4.0, 1.0),
        ];
        for (width, softness, core_width, deviation) in CASES {
            let edge = Softness::new(softness)
                .unwrap()
                .edge(BrushWidth::new(width).unwrap());
            let expected = SoftEdge {
                core_width,
                deviation,
            };
            assert_eq!(edge, expected, "width {width}, softness {softness}");
        }
    }

    #[test]
    fn brush_path_without_points_is_refused() {
        let refused = BrushPath::new(vec![], BrushWidth::DEFAULT, Softness::DEFAULT);
        assert_eq!(refused, Err(BrushError::NoPoints));
        assert_eq!(
            BrushError::NoPoints.to_string(),
            "brush stroke must have >= 1 point, got 0"
        );
    }

    #[test]
    fn brush_path_of_one_point_keeps_what_it_was_given() {
        let width = BrushWidth::new(0.5).unwrap();
        let softness = Softness::new(0.3).unwrap();
        let dab = BrushPath::new(vec![point(1.0, 2.0)], width, softness).unwrap();
        assert_eq!(dab.points(), [point(1.0, 2.0)]);
        assert_eq!((dab.width(), dab.softness()), (width, softness));
    }

    #[test]
    fn brush_path_json_goes_and_comes_back() {
        let json = r#"{"points":[[0.0,0.0],[2.0,1.0]],"width":2.0,"softness":0.5}"#;
        let path: BrushPath = serde_json::from_str(json).unwrap();
        assert_eq!(path.points(), [point(0.0, 0.0), point(2.0, 1.0)]);
        assert_eq!(serde_json::to_string(&path).unwrap(), json);
    }

    #[test]
    fn brush_path_json_goes_through_the_constructors() {
        const CASES: [(&str, &str); 4] = [
            (r#"{"points":[],"width":2,"softness":0}"#, "got 0"),
            (r#"{"points":[[0,0]],"width":20,"softness":0}"#, "got 20"),
            (r#"{"points":[[0,0]],"width":2,"softness":2}"#, "got 2"),
            (
                r#"{"points":[[0,0]],"width":2,"softness":0,"flow":1}"#,
                "flow",
            ),
        ];
        for (json, cited) in CASES {
            let message = serde_json::from_str::<BrushPath>(json)
                .unwrap_err()
                .to_string();
            assert!(message.contains(cited), "{json}: {message}");
        }
    }
}
