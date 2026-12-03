use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::color::Color;
use super::grid::{GridSettings, MAP_BACKGROUND_DEFAULT};
use super::migration::{MigrationError, RawMapDocument, upgrade};

/// Versão do esquema do documento do mapa. Só o caminho de leitura
/// (`upgrade`) conhece versões antigas; o documento em memória está sempre em
/// [`SchemaVersion::CURRENT`].
///
/// # Examples
///
/// ```
/// use daidalos_core::document::SchemaVersion;
///
/// assert_eq!(SchemaVersion::CURRENT.get(), 1);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(into = "u32")]
pub struct SchemaVersion(u32);

impl SchemaVersion {
    /// A versão que este código escreve. Mudou a forma do documento: sobe
    /// este número e acrescenta o passo em `upgrade`.
    pub const CURRENT: Self = Self(1);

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

/// O documento do mapa (schema 1): nome, grid e fundo, sem camadas. Lê por um
/// único caminho que conhece a versão do esquema e escreve sempre a atual.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument, SchemaVersion};
///
/// let map = MapDocument::new(DocumentName::new("Cripta do Rei Afogado")?);
/// assert_eq!(map.schema_version(), SchemaVersion::CURRENT);
/// assert_eq!(map.name().as_str(), "Cripta do Rei Afogado");
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawMapDocument", deny_unknown_fields)]
pub struct MapDocument {
    schema_version: SchemaVersion,
    name: DocumentName,
    grid: GridSettings,
    background: Color,
}

impl MapDocument {
    /// Mapa novo no esquema atual, com o grid padrão e o fundo pergaminho.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{DocumentName, GridSettings, MapDocument, MAP_BACKGROUND_DEFAULT};
    ///
    /// let map = MapDocument::new(DocumentName::new("Taverna")?);
    /// assert_eq!(map.grid(), GridSettings::default());
    /// assert_eq!(map.background(), MAP_BACKGROUND_DEFAULT);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub fn new(name: DocumentName) -> Self {
        Self {
            schema_version: SchemaVersion::CURRENT,
            name,
            grid: GridSettings::default(),
            background: MAP_BACKGROUND_DEFAULT,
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
}

impl TryFrom<RawMapDocument> for MapDocument {
    type Error = MigrationError;

    fn try_from(raw: RawMapDocument) -> Result<Self, Self::Error> {
        let current = upgrade(raw)?;
        Ok(Self {
            schema_version: SchemaVersion::CURRENT,
            name: current.name,
            grid: current.grid,
            background: current.background,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFERENCE_JSON: &str = r##"{"schema_version":1,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8"}"##;

    fn crypt() -> MapDocument {
        MapDocument::new(DocumentName::new("Cripta do Rei Afogado").unwrap())
    }

    #[test]
    fn new_document_serializes_to_the_reference_json() {
        assert_eq!(serde_json::to_string(&crypt()).unwrap(), REFERENCE_JSON);
    }

    #[test]
    fn reference_json_reads_back_the_same_document() {
        let read: MapDocument = serde_json::from_str(REFERENCE_JSON).unwrap();
        assert_eq!(read, crypt());
    }

    #[test]
    fn new_document_has_current_schema_default_grid_and_parchment() {
        let map = crypt();
        assert_eq!(map.schema_version().get(), 1);
        assert_eq!(map.grid(), GridSettings::default());
        assert_eq!(map.background(), MAP_BACKGROUND_DEFAULT);
    }

    #[test]
    fn name_trims_the_ends() {
        assert_eq!(
            DocumentName::new("  Taverna  ").unwrap().as_str(),
            "Taverna"
        );
    }

    #[test]
    fn empty_or_blank_name_refuses_with_length_zero() {
        for text in ["", "   "] {
            let refused = DocumentName::new(text).unwrap_err();
            assert_eq!(refused, DocumentNameError::Length { length: 0 });
            assert_eq!(
                refused.to_string(),
                "map name must have 1..=120 characters after trimming, got 0"
            );
        }
    }

    #[test]
    fn name_of_121_chars_refuses_citing_121() {
        let refused = DocumentName::new(&"a".repeat(121)).unwrap_err();
        assert_eq!(refused, DocumentNameError::Length { length: 121 });
        assert!(refused.to_string().ends_with("got 121"), "{refused}");
    }

    #[test]
    fn name_counts_chars_not_bytes() {
        assert!(DocumentName::new(&"é".repeat(120)).is_ok());
    }

    #[test]
    fn blank_name_in_json_is_refused() {
        let json = REFERENCE_JSON.replace("Cripta do Rei Afogado", "  ");
        let refused = serde_json::from_str::<MapDocument>(&json).unwrap_err();
        assert!(refused.to_string().contains("got 0"), "{refused}");
    }

    #[test]
    fn layers_field_is_refused() {
        let json = REFERENCE_JSON.replace(r#""background""#, r#""layers":[],"background""#);
        let refused = serde_json::from_str::<MapDocument>(&json).unwrap_err();
        assert!(refused.to_string().contains("layers"), "{refused}");
    }

    #[test]
    fn future_schema_version_in_json_is_refused_citing_it() {
        let json = REFERENCE_JSON.replace(r#""schema_version":1"#, r#""schema_version":2"#);
        let refused = serde_json::from_str::<MapDocument>(&json).unwrap_err();
        assert!(
            refused.to_string().contains("must be <= 1, got 2"),
            "{refused}"
        );
    }

    #[test]
    fn schema_version_zero_in_json_is_refused() {
        let json = REFERENCE_JSON.replace(r#""schema_version":1"#, r#""schema_version":0"#);
        let refused = serde_json::from_str::<MapDocument>(&json).unwrap_err();
        assert!(
            refused.to_string().contains("must be 1..=1, got 0"),
            "{refused}"
        );
    }

    #[test]
    fn rename_changes_only_the_name() {
        let mut map = crypt();
        map.rename(DocumentName::new("Taverna").unwrap());
        let expected = MapDocument {
            name: DocumentName::new("Taverna").unwrap(),
            ..crypt()
        };
        assert_eq!(map, expected);
    }
}
