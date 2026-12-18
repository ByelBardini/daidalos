use serde::{Deserialize, Serialize};

mod name;
mod notes;

use super::area_fill::AreaFill;
use super::grid::Opacity;
use super::ids::LayerId;
use super::lighting::{LightArea, PointLight};
use super::notes::Note;
use super::placed_object::PlacedObject;
use super::wall::Wall;

pub use name::{LayerName, LayerNameError};

/// O nome da camada inicial; cabe em 1..=80 sem espaço nas pontas.
const FIRST_LAYER_NAME: &str = "Chão";

/// O nome da camada de Paredes do mapa novo.
const WALLS_LAYER_NAME: &str = "Paredes";

/// O nome da camada de Objetos do mapa novo.
const OBJECTS_LAYER_NAME: &str = "Objetos";

/// O nome da camada de Iluminação do mapa novo.
const LIGHTING_LAYER_NAME: &str = "Iluminação";

/// O que a camada guarda, pelo tipo dela: Chão, Paredes, Objetos, Iluminação e
/// Notas; tipo novo é outro schema.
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
    /// Iluminação: pontos de luz e áreas claras ou escuras. O ambiente é do
    /// mapa, não da camada.
    Lighting {
        /// Os pontos de luz.
        lights: Vec<PointLight>,
        /// As áreas, de baixo para cima (a de cima vale).
        areas: Vec<LightArea>,
    },
    /// Anotações do mestre, na ordem dos números dos pinos.
    Notes {
        /// As notas.
        notes: Vec<Note>,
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

    /// Camada de Iluminação vazia: visível, destravada, opacidade 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// let lighting = Layer::lighting_layer(LayerId::FOURTH, LayerName::new("Iluminação")?);
    /// assert!(lighting.lights().is_empty() && lighting.areas().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn lighting_layer(id: LayerId, name: LayerName) -> Self {
        Self {
            content: LayerContent::Lighting {
                lights: Vec::new(),
                areas: Vec::new(),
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

    /// A camada "Iluminação" do mapa novo, id [`LayerId::FOURTH`].
    pub(crate) fn first_lighting() -> Self {
        Self::lighting_layer(LayerId::FOURTH, LayerName(LIGHTING_LAYER_NAME.to_owned()))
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
            LayerContent::Walls { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Lighting { .. }
            | LayerContent::Notes { .. } => &[],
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
            LayerContent::Floor { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Lighting { .. }
            | LayerContent::Notes { .. } => &[],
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
            LayerContent::Floor { .. }
            | LayerContent::Walls { .. }
            | LayerContent::Lighting { .. }
            | LayerContent::Notes { .. } => &[],
        }
    }

    /// Os pontos de luz da camada; vazio numa camada que não é de Iluminação.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert!(Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).lights().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn lights(&self) -> &[PointLight] {
        match &self.content {
            LayerContent::Lighting { lights, .. } => lights,
            LayerContent::Floor { .. }
            | LayerContent::Walls { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Notes { .. } => &[],
        }
    }

    /// As áreas de luz da camada, de baixo para cima; vazio numa camada que não
    /// é de Iluminação.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{Layer, LayerId, LayerName};
    ///
    /// assert!(Layer::floor(LayerId::FIRST, LayerName::new("Chão")?).areas().is_empty());
    /// # Ok::<(), daidalos_core::document::LayerNameError>(())
    /// ```
    #[must_use]
    pub fn areas(&self) -> &[LightArea] {
        match &self.content {
            LayerContent::Lighting { areas, .. } => areas,
            LayerContent::Floor { .. }
            | LayerContent::Walls { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Notes { .. } => &[],
        }
    }
}

/// Mutação só para os comandos do core (undo/redo); fora do crate a camada é
/// lida, nunca alterada no lugar.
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
            LayerContent::Walls { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Lighting { .. }
            | LayerContent::Notes { .. } => &mut self.no_shapes,
        }
    }

    pub(crate) fn walls_mut(&mut self) -> Option<&mut Vec<Wall>> {
        match &mut self.content {
            LayerContent::Walls { walls } => Some(walls),
            LayerContent::Floor { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Lighting { .. }
            | LayerContent::Notes { .. } => None,
        }
    }

    pub(crate) fn objects_mut(&mut self) -> Option<&mut Vec<PlacedObject>> {
        match &mut self.content {
            LayerContent::Objects { objects } => Some(objects),
            LayerContent::Floor { .. }
            | LayerContent::Walls { .. }
            | LayerContent::Lighting { .. }
            | LayerContent::Notes { .. } => None,
        }
    }

    pub(crate) fn lights_mut(&mut self) -> Option<&mut Vec<PointLight>> {
        match &mut self.content {
            LayerContent::Lighting { lights, .. } => Some(lights),
            LayerContent::Floor { .. }
            | LayerContent::Walls { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Notes { .. } => None,
        }
    }

    pub(crate) fn areas_mut(&mut self) -> Option<&mut Vec<LightArea>> {
        match &mut self.content {
            LayerContent::Lighting { areas, .. } => Some(areas),
            LayerContent::Floor { .. }
            | LayerContent::Walls { .. }
            | LayerContent::Objects { .. }
            | LayerContent::Notes { .. } => None,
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
