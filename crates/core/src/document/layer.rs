use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::area_fill::AreaFill;
use super::grid::Opacity;
use super::ids::LayerId;

/// O nome da camada inicial; cabe em 1..=80 sem espaço nas pontas.
const FIRST_LAYER_NAME: &str = "Chão";

/// Nome da camada: sem espaço nas pontas, com 1..=80 caracteres.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::LayerName;
///
/// assert_eq!(LayerName::new("  Água do poço ")?.as_str(), "Água do poço");
/// assert!(LayerName::new("   ").is_err());
/// # Ok::<(), daidalos_core::document::LayerNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LayerName(String);

/// Nome de camada fora da faixa, citando o tamanho depois do trim.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{LayerName, LayerNameError};
///
/// assert_eq!(LayerName::new(""), Err(LayerNameError::Length { length: 0 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LayerNameError {
    /// Fora de 1..=80 caracteres depois de tirar o espaço das pontas.
    #[error("layer name must have 1..={max} characters after trimming, got {length}", max = LayerName::MAX_CHARS)]
    Length {
        /// Quantos caracteres (`char`) sobraram depois do trim.
        length: usize,
    },
}

impl LayerName {
    /// Tamanho máximo, em `char`, depois do trim.
    pub const MAX_CHARS: usize = 80;

    /// Tira o espaço das pontas e aceita 1..=80 caracteres.
    ///
    /// # Errors
    ///
    /// [`LayerNameError::Length`] quando sobra nada ou mais de 80 `char`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LayerName;
    ///
    /// assert!(LayerName::new(&"é".repeat(80)).is_ok());
    /// assert!(LayerName::new(&"a".repeat(81)).is_err());
    /// ```
    pub fn new(text: &str) -> Result<Self, LayerNameError> {
        let trimmed = text.trim();
        let length = trimmed.chars().count();
        if !(1..=Self::MAX_CHARS).contains(&length) {
            return Err(LayerNameError::Length { length });
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// O nome, já sem espaço nas pontas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::LayerName;
    ///
    /// assert_eq!(LayerName::new("Chão")?.as_str(), "Chão");
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for LayerName {
    type Error = LayerNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<LayerName> for String {
    fn from(name: LayerName) -> Self {
        name.0
    }
}

/// O que a camada guarda, pelo tipo dela. Hoje só o Chão; os outros tipos
/// entram com as ferramentas deles (e outro schema).
///
/// # Examples
///
/// ```
/// use daidalos_core::document::LayerContent;
///
/// let floor = LayerContent::Floor { shapes: Vec::new() };
/// assert_eq!(serde_json::to_string(&floor)?, r#"{"kind":"floor","shapes":[]}"#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LayerContent {
    /// Chão: formas pintadas, desenhadas na ordem do vetor (a última por cima).
    Floor {
        /// As formas, de baixo para cima.
        shapes: Vec<AreaFill>,
    },
}

/// Uma camada do mapa: nome, visibilidade, trava, opacidade e o conteúdo.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Layer, LayerId, LayerName};
///
/// let floor = Layer::floor(LayerId::FIRST, LayerName::new("Chão")?);
/// assert!(floor.visible() && !floor.locked());
/// assert!(floor.shapes().is_empty());
/// # Ok::<(), daidalos_core::document::LayerNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    id: LayerId,
    name: LayerName,
    visible: bool,
    locked: bool,
    opacity: Opacity,
    content: LayerContent,
}

impl Layer {
    /// Camada de Chão vazia: visível, destravada, opacidade 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// let floor = Layer::floor(LayerId::FIRST, LayerName::new("Chão")?);
    /// assert_eq!(floor.opacity().get(), 1.0);
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn floor(id: LayerId, name: LayerName) -> Self {
        Self {
            id,
            name,
            visible: true,
            locked: false,
            opacity: opaque(),
            content: LayerContent::Floor { shapes: Vec::new() },
        }
    }

    /// A camada com que todo mapa novo e todo mapa migrado do schema 1 nasce:
    /// Chão vazio "Chão", id [`LayerId::FIRST`].
    pub(crate) fn first_floor() -> Self {
        Self::floor(LayerId::FIRST, LayerName(FIRST_LAYER_NAME.to_owned()))
    }

    /// O id da camada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert_eq!(Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).id(), LayerId::FIRST);
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub const fn id(&self) -> LayerId {
        self.id
    }

    /// O nome da camada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// let floor = Layer::floor(LayerId::FIRST, LayerName::new("Chão")?);
    /// assert_eq!(floor.name().as_str(), "Chão");
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub const fn name(&self) -> &LayerName {
        &self.name
    }

    /// Se a camada aparece (no editor e na exportação).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert!(Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).visible());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub const fn visible(&self) -> bool {
        self.visible
    }

    /// Se a camada recusa edição de forma.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert!(!Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).locked());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub const fn locked(&self) -> bool {
        self.locked
    }

    /// A opacidade da camada inteira.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert_eq!(Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).opacity().get(), 1.0);
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub const fn opacity(&self) -> Opacity {
        self.opacity
    }

    /// O conteúdo, pelo tipo da camada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerContent, LayerId, LayerName};
    ///
    /// let floor = Layer::floor(LayerId::FIRST, LayerName::new("Chão")?);
    /// assert_eq!(floor.content(), &LayerContent::Floor { shapes: Vec::new() });
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub const fn content(&self) -> &LayerContent {
        &self.content
    }

    /// As formas da camada, de baixo para cima.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert!(Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).shapes().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn shapes(&self) -> &[AreaFill] {
        match &self.content {
            LayerContent::Floor { shapes } => shapes,
        }
    }
}

/// Mutação só para os comandos do core (undo/redo); fora do crate a camada é
/// lida, nunca alterada no lugar.
#[allow(
    dead_code,
    reason = "os comandos de camada e de forma (crates/core/src/commands) chamam; até lá só os testes"
)]
impl Layer {
    pub(crate) fn set_name(&mut self, name: LayerName) {
        self.name = name;
    }

    pub(crate) const fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub(crate) const fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub(crate) const fn set_opacity(&mut self, opacity: Opacity) {
        self.opacity = opacity;
    }

    pub(crate) fn shapes_mut(&mut self) -> &mut Vec<AreaFill> {
        match &mut self.content {
            LayerContent::Floor { shapes } => shapes,
        }
    }
}

#[expect(
    clippy::expect_used,
    reason = "1.0 está dentro de 0.0..=1.0: a construção não falha"
)]
fn opaque() -> Opacity {
    Opacity::new(1.0).expect("1.0 is within the opacity range 0.0..=1.0")
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::document::{Color, Paint, ShapeId};
    use crate::geometry::{ShapeGeometry, WorldPoint};

    fn floor() -> Layer {
        Layer::floor(LayerId::FIRST, LayerName::new("Chão").unwrap())
    }

    fn dot(id: u128) -> AreaFill {
        let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0).unwrap(), 1.0, 1.0).unwrap();
        AreaFill::new(
            ShapeId::from_uuid(Uuid::from_u128(id)),
            circle,
            Some(Paint::Solid(Color::rgb(0, 0, 0))),
            None,
        )
    }

    #[test]
    fn blank_layer_name_refuses_with_length_zero() {
        let refused = LayerName::new("   ").unwrap_err();
        assert_eq!(refused, LayerNameError::Length { length: 0 });
        assert_eq!(
            refused.to_string(),
            "layer name must have 1..=80 characters after trimming, got 0"
        );
    }

    #[test]
    fn layer_name_of_81_chars_refuses_citing_81() {
        let refused = LayerName::new(&"a".repeat(81)).unwrap_err();
        assert_eq!(refused, LayerNameError::Length { length: 81 });
        assert!(refused.to_string().ends_with("got 81"), "{refused}");
    }

    #[test]
    fn layer_name_trims_the_ends() {
        assert_eq!(
            LayerName::new("  Água do poço ").unwrap().as_str(),
            "Água do poço"
        );
    }

    #[test]
    fn new_floor_is_visible_unlocked_opaque_and_empty() {
        let layer = floor();
        assert_eq!(layer.id(), LayerId::FIRST);
        assert_eq!(layer.name().as_str(), "Chão");
        assert!(layer.visible());
        assert!(!layer.locked());
        assert_eq!(layer.opacity().get(), 1.0);
        assert_eq!(layer.shapes(), []);
    }

    #[test]
    fn first_floor_is_the_valid_chao_layer_with_the_fixed_id() {
        assert_eq!(Layer::first_floor(), floor());
    }

    #[test]
    fn floor_serializes_with_kind_tag() {
        let json = serde_json::to_string(&floor()).unwrap();
        assert_eq!(
            json,
            r#"{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}}"#
        );
        assert_eq!(serde_json::from_str::<Layer>(&json).unwrap(), floor());
    }

    #[test]
    fn unknown_layer_kind_is_refused() {
        let json = serde_json::to_string(&floor())
            .unwrap()
            .replace(r#""kind":"floor""#, r#""kind":"walls""#);
        let refused = serde_json::from_str::<Layer>(&json).unwrap_err();
        assert!(refused.to_string().contains("walls"), "{refused}");
    }

    #[test]
    fn unknown_field_in_floor_content_is_refused() {
        let json = serde_json::to_string(&floor())
            .unwrap()
            .replace(r#""shapes":[]"#, r#""shapes":[],"texture":"pedra""#);
        let refused = serde_json::from_str::<Layer>(&json).unwrap_err();
        assert!(refused.to_string().contains("texture"), "{refused}");
    }

    #[test]
    fn crate_setters_change_only_their_field() {
        let mut layer = floor();
        layer.set_name(LayerName::new("Água").unwrap());
        layer.set_visible(false);
        layer.set_locked(true);
        layer.set_opacity(Opacity::new(0.5).unwrap());
        layer.shapes_mut().push(dot(1));
        assert_eq!(layer.name().as_str(), "Água");
        assert!(!layer.visible() && layer.locked());
        assert_eq!(layer.opacity().get(), 0.5);
        assert_eq!(layer.shapes(), [dot(1)]);
        assert_eq!(layer.id(), LayerId::FIRST);
    }
}
