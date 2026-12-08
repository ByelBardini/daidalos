use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::area_fill::AreaFill;
use super::color::Color;
use super::grid::{GridSettings, MAP_BACKGROUND_DEFAULT};
use super::ids::{LayerId, ObjectId, OpeningId, ShapeId, WallId};
use super::layer::Layer;
use super::migration::{MigrationError, RawMapDocument, UpgradedDocument, upgrade};
use super::placed_object::PlacedObject;
use super::wall::Wall;
use crate::geometry::WorldRect;

/// Versão do esquema do documento do mapa. Só o caminho de leitura
/// (`upgrade`) conhece versões antigas; o documento em memória está sempre em
/// [`SchemaVersion::CURRENT`].
///
/// # Examples
///
/// ```
/// use daidalos_core::document::SchemaVersion;
///
/// assert_eq!(SchemaVersion::CURRENT.get(), 6);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(into = "u32")]
pub struct SchemaVersion(u32);

impl SchemaVersion {
    /// A versão que este código escreve. Mudou a forma do documento: sobe
    /// este número e acrescenta o passo em `upgrade`.
    pub const CURRENT: Self = Self(6);

    /// O número da versão.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::SchemaVersion;
    ///
    /// assert_eq!(u32::from(SchemaVersion::CURRENT), SchemaVersion::CURRENT.get());
    /// ```
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl From<SchemaVersion> for u32 {
    fn from(version: SchemaVersion) -> Self {
        version.get()
    }
}

/// Nome do mapa: sem espaço nas pontas, com 1..=120 caracteres. A regra do
/// nome mora só aqui; a API o reexporta como `MapName`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::DocumentName;
///
/// let name = DocumentName::new("  Taverna  ")?;
/// assert_eq!(name.as_str(), "Taverna");
/// assert!(DocumentName::new("   ").is_err());
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DocumentName(String);

/// Nome do mapa fora da faixa, citando o tamanho depois do trim.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, DocumentNameError};
///
/// assert_eq!(DocumentName::new(""), Err(DocumentNameError::Length { length: 0 }));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DocumentNameError {
    /// Fora de 1..=120 caracteres depois de tirar o espaço das pontas.
    #[error("map name must have 1..={max} characters after trimming, got {length}", max = DocumentName::MAX_CHARS)]
    Length {
        /// Quantos caracteres (`char`) sobraram depois do trim.
        length: usize,
    },
}

impl DocumentName {
    /// Tamanho máximo, em `char`, depois do trim.
    pub const MAX_CHARS: usize = 120;

    /// Tira o espaço das pontas e aceita 1..=120 caracteres.
    ///
    /// # Errors
    ///
    /// [`DocumentNameError::Length`] quando sobra nada ou mais de 120 `char`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::DocumentName;
    ///
    /// assert!(DocumentName::new(&"é".repeat(120)).is_ok());
    /// assert!(DocumentName::new(&"a".repeat(121)).is_err());
    /// ```
    pub fn new(text: &str) -> Result<Self, DocumentNameError> {
        let trimmed = text.trim();
        let length = trimmed.chars().count();
        if !(1..=Self::MAX_CHARS).contains(&length) {
            return Err(DocumentNameError::Length { length });
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// O nome, já sem espaço nas pontas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::DocumentName;
    ///
    /// assert_eq!(DocumentName::new("Cripta")?.as_str(), "Cripta");
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DocumentName {
    type Error = DocumentNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<DocumentName> for String {
    fn from(name: DocumentName) -> Self {
        name.0
    }
}

/// Documento lido que não vale: versão desconhecida, forma errada para a
/// versão, ou id repetido.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{LayerId, MapDocumentError};
///
/// assert_eq!(
///     MapDocumentError::DuplicateLayerId { id: LayerId::FIRST }.to_string(),
///     "map document has duplicate layer id 00000000-0000-7000-8000-000000000001",
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MapDocumentError {
    /// A versão do esquema não migra (ver [`MigrationError`]).
    #[error(transparent)]
    Migration(#[from] MigrationError),
    /// Duas camadas com o mesmo id.
    #[error("map document has duplicate layer id {id}")]
    DuplicateLayerId {
        /// O id repetido.
        id: LayerId,
    },
    /// Duas formas com o mesmo id, na mesma camada ou em camadas diferentes.
    #[error("map document has duplicate shape id {id}")]
    DuplicateShapeId {
        /// O id repetido.
        id: ShapeId,
    },
    /// Duas paredes com o mesmo id, na mesma camada ou em camadas diferentes.
    #[error("map document has duplicate wall id {id}")]
    DuplicateWallId {
        /// O id repetido.
        id: WallId,
    },
    /// Duas portas ou janelas com o mesmo id, na mesma parede ou em outra.
    #[error("map document has duplicate opening id {id}")]
    DuplicateOpeningId {
        /// O id repetido.
        id: OpeningId,
    },
    /// Dois objetos com o mesmo id, na mesma camada ou em camadas diferentes.
    #[error("map document has duplicate object id {id}")]
    DuplicateObjectId {
        /// O id repetido.
        id: ObjectId,
    },
}

/// O documento do mapa (schema 6): nome, grid, fundo e camadas de baixo para
/// cima. Lê por um único caminho que conhece a versão do esquema e escreve
/// sempre a atual. Fora do crate é só leitura: a edição passa pelos comandos.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument, SchemaVersion};
///
/// let map = MapDocument::new(DocumentName::new("Cripta do Rei Afogado")?);
/// assert_eq!(map.schema_version(), SchemaVersion::CURRENT);
/// assert_eq!(map.name().as_str(), "Cripta do Rei Afogado");
/// assert_eq!(map.layers().len(), 3);
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawMapDocument", deny_unknown_fields)]
pub struct MapDocument {
    schema_version: SchemaVersion,
    name: DocumentName,
    grid: GridSettings,
    background: Color,
    layers: Vec<Layer>,
}

impl MapDocument {
    /// Mapa novo no esquema atual, com o grid padrão, o fundo pergaminho e
    /// três camadas vazias, de baixo para cima: "Chão" ([`LayerId::FIRST`]),
    /// "Paredes" ([`LayerId::SECOND`]) e "Objetos" ([`LayerId::THIRD`]).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, GridSettings, LayerId, MapDocument, MAP_BACKGROUND_DEFAULT};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.grid(), GridSettings::default());
    /// assert_eq!(map.background(), MAP_BACKGROUND_DEFAULT);
    /// assert_eq!(map.layers()[0].id(), LayerId::FIRST);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub fn new(name: DocumentName) -> Self {
        Self {
            schema_version: SchemaVersion::CURRENT,
            name,
            grid: GridSettings::default(),
            background: MAP_BACKGROUND_DEFAULT,
            layers: vec![
                Layer::first_floor(),
                Layer::first_walls(),
                Layer::first_objects(),
            ],
        }
    }

    /// Troca só o nome.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let mut map = MapDocument::new(DocumentName::new("Taverna")?);
    /// map.rename(DocumentName::new("Estalagem")?);
    /// assert_eq!(map.name().as_str(), "Estalagem");
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    pub fn rename(&mut self, name: DocumentName) {
        self.name = name;
    }

    /// A versão do esquema (sempre [`SchemaVersion::CURRENT`] em memória).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, MapDocument, SchemaVersion};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.schema_version(), SchemaVersion::CURRENT);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub const fn schema_version(&self) -> SchemaVersion {
        self.schema_version
    }

    /// O nome do mapa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.name().as_str(), "Taverna");
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub const fn name(&self) -> &DocumentName {
        &self.name
    }

    /// A aparência do grid.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, GridSettings, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.grid(), GridSettings::default());
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub const fn grid(&self) -> GridSettings {
        self.grid
    }

    /// A cor de fundo do mapa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, MapDocument, MAP_BACKGROUND_DEFAULT};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.background(), MAP_BACKGROUND_DEFAULT);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub const fn background(&self) -> Color {
        self.background
    }

    /// As camadas, de baixo para cima (a última é desenhada por cima).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.layers()[0].name().as_str(), "Chão");
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// A camada com o id, se existe.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert!(map.layer(LayerId::FIRST).is_some());
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id() == id)
    }

    /// A caixa que junta as formas, os pontos das paredes (sem a espessura) e
    /// os objetos (já girados e na escala) das camadas visíveis; `None` quando não há o que enquadrar ("Enquadrar tudo" sem o que enquadrar).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.content_bounds(), None);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub fn content_bounds(&self) -> Option<WorldRect> {
        let visible = self.layers.iter().filter(|layer| layer.visible());
        visible
            .flat_map(|layer| {
                let shapes = layer.shapes().iter().map(AreaFill::bounds);
                let walls = layer.walls().iter().filter_map(wall_bounds);
                let objects = layer.objects().iter().map(PlacedObject::bounds);
                shapes.chain(walls).chain(objects)
            })
            .reduce(WorldRect::union)
    }
}

/// Mutação só para os comandos do core (undo/redo).
#[allow(
    dead_code,
    reason = "os comandos de camada e de forma (crates/core/src/commands) chamam; até lá só os testes"
)]
impl MapDocument {
    pub(crate) const fn layers_mut(&mut self) -> &mut Vec<Layer> {
        &mut self.layers
    }

    pub(crate) fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|layer| layer.id() == id)
    }
}

impl TryFrom<RawMapDocument> for MapDocument {
    type Error = MapDocumentError;

    fn try_from(raw: RawMapDocument) -> Result<Self, Self::Error> {
        let current: UpgradedDocument = upgrade(raw)?;
        check_unique_ids(&current.layers)?;
        Ok(Self {
            schema_version: SchemaVersion::CURRENT,
            name: current.name,
            grid: current.grid,
            background: current.background,
            layers: current.layers,
        })
    }
}

fn wall_bounds(wall: &Wall) -> Option<WorldRect> {
    let first = *wall.points().first()?;
    wall.points()
        .iter()
        .map(|point| WorldRect::from_corners(first, *point))
        .reduce(WorldRect::union)
}

/// Os comandos acham camada, forma, parede e objeto pelo id: id repetido tornaria a
/// edição ambígua, então o documento que o tem não abre.
fn check_unique_ids(layers: &[Layer]) -> Result<(), MapDocumentError> {
    let mut layer_ids = HashSet::new();
    let mut shape_ids = HashSet::new();
    let mut wall_ids = HashSet::new();
    let mut opening_ids = HashSet::new();
    let mut object_ids = HashSet::new();
    for layer in layers {
        if !layer_ids.insert(layer.id()) {
            return Err(MapDocumentError::DuplicateLayerId { id: layer.id() });
        }
        let repeated = layer
            .shapes()
            .iter()
            .find(|shape| !shape_ids.insert(shape.id()));
        if let Some(shape) = repeated {
            return Err(MapDocumentError::DuplicateShapeId { id: shape.id() });
        }
        check_unique_walls(layer.walls(), &mut wall_ids, &mut opening_ids)?;
        check_unique_objects(layer.objects(), &mut object_ids)?;
    }
    Ok(())
}

fn check_unique_walls(
    walls: &[Wall],
    wall_ids: &mut HashSet<WallId>,
    opening_ids: &mut HashSet<OpeningId>,
) -> Result<(), MapDocumentError> {
    for wall in walls {
        if !wall_ids.insert(wall.id()) {
            return Err(MapDocumentError::DuplicateWallId { id: wall.id() });
        }
        let repeated = wall
            .openings()
            .iter()
            .find(|opening| !opening_ids.insert(opening.id));
        if let Some(opening) = repeated {
            return Err(MapDocumentError::DuplicateOpeningId { id: opening.id });
        }
    }
    Ok(())
}

fn check_unique_objects(
    objects: &[PlacedObject],
    object_ids: &mut HashSet<ObjectId>,
) -> Result<(), MapDocumentError> {
    let repeated = objects.iter().find(|object| !object_ids.insert(object.id));
    match repeated {
        Some(object) => Err(MapDocumentError::DuplicateObjectId { id: object.id }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
