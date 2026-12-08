use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::area_fill::AreaFill;
use super::grid::Opacity;
use super::ids::LayerId;
use super::placed_object::PlacedObject;
use super::wall::Wall;

/// O nome da camada inicial; cabe em 1..=80 sem espaço nas pontas.
const FIRST_LAYER_NAME: &str = "Chão";

/// O nome da camada de Paredes do mapa novo.
const WALLS_LAYER_NAME: &str = "Paredes";

/// O nome da camada de Objetos do mapa novo.
const OBJECTS_LAYER_NAME: &str = "Objetos";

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

/// O que a camada guarda, pelo tipo dela: Chão, Paredes e Objetos; os outros
/// tipos entram com as ferramentas deles (e outro schema).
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
    /// Paredes, cada uma com as portas e janelas dela, na ordem do vetor.
    Walls {
        /// As paredes, de baixo para cima.
        walls: Vec<Wall>,
    },
    /// Objetos, desenhados na ordem do vetor (o último por cima).
    Objects {
        /// Os objetos, de baixo para cima.
        objects: Vec<PlacedObject>,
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
    /// Vazio sempre: dá o que devolver a `shapes_mut` numa camada sem formas
    /// sem entrar no JSON.
    #[serde(skip)]
    no_shapes: Vec<AreaFill>,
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
            no_shapes: Vec::new(),
        }
    }

    /// Camada de Paredes vazia: visível, destravada, opacidade 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// let walls = Layer::walls_layer(LayerId::SECOND, LayerName::new("Paredes")?);
    /// assert!(walls.walls().is_empty() && walls.shapes().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn walls_layer(id: LayerId, name: LayerName) -> Self {
        Self {
            content: LayerContent::Walls { walls: Vec::new() },
            ..Self::floor(id, name)
        }
    }

    /// Camada de Objetos vazia: visível, destravada, opacidade 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// let objects = Layer::objects_layer(LayerId::THIRD, LayerName::new("Objetos")?);
    /// assert!(objects.objects().is_empty() && objects.shapes().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn objects_layer(id: LayerId, name: LayerName) -> Self {
        Self {
            content: LayerContent::Objects {
                objects: Vec::new(),
            },
            ..Self::floor(id, name)
        }
    }

    /// A camada com que todo mapa novo e todo mapa migrado do schema 1 nasce:
    /// Chão vazio "Chão", id [`LayerId::FIRST`].
    pub(crate) fn first_floor() -> Self {
        Self::floor(LayerId::FIRST, LayerName(FIRST_LAYER_NAME.to_owned()))
    }

    /// A camada "Paredes" do mapa novo, id [`LayerId::SECOND`].
    pub(crate) fn first_walls() -> Self {
        Self::walls_layer(LayerId::SECOND, LayerName(WALLS_LAYER_NAME.to_owned()))
    }

    /// A camada "Objetos" do mapa novo, id [`LayerId::THIRD`].
    pub(crate) fn first_objects() -> Self {
        Self::objects_layer(LayerId::THIRD, LayerName(OBJECTS_LAYER_NAME.to_owned()))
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

    /// As formas da camada, de baixo para cima; vazio numa camada que não é de Chão.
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
            LayerContent::Walls { .. } | LayerContent::Objects { .. } => &[],
        }
    }

    /// As paredes da camada, de baixo para cima; vazio numa camada que não é de Paredes.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert!(Layer::walls_layer(LayerId::SECOND, LayerName::new("Paredes")?).walls().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn walls(&self) -> &[Wall] {
        match &self.content {
            LayerContent::Walls { walls } => walls,
            LayerContent::Floor { .. } | LayerContent::Objects { .. } => &[],
        }
    }

    /// Os objetos da camada, de baixo para cima; vazio numa camada que não é de
    /// Objetos.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert!(Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).objects().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn objects(&self) -> &[PlacedObject] {
        match &self.content {
            LayerContent::Objects { objects } => objects,
            LayerContent::Floor { .. } | LayerContent::Walls { .. } => &[],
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
            LayerContent::Walls { .. } | LayerContent::Objects { .. } => &mut self.no_shapes,
        }
    }

    pub(crate) fn walls_mut(&mut self) -> Option<&mut Vec<Wall>> {
        match &mut self.content {
            LayerContent::Walls { walls } => Some(walls),
            LayerContent::Floor { .. } | LayerContent::Objects { .. } => None,
        }
    }

    pub(crate) fn objects_mut(&mut self) -> Option<&mut Vec<PlacedObject>> {
        match &mut self.content {
            LayerContent::Objects { objects } => Some(objects),
            LayerContent::Floor { .. } | LayerContent::Walls { .. } => None,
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
mod tests;
