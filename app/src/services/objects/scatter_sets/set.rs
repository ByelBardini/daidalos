//! O conjunto e as regras dele, conferidas na construção e na leitura do arquivo.

use daidalos_core::document::{LightSource, ObjectRef, ObjectSize};
use serde::{Deserialize, Serialize};

/// Nome de conjunto: sem espaço nas pontas, 1..=80 caracteres, sem controle.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ScatterSetName;
///
/// let name = ScatterSetName::new("  Floresta ")?;
/// assert_eq!(name.as_str(), "Floresta");
/// assert!(ScatterSetName::new("  ").is_err());
/// # Ok::<(), daidalos_app::services::ScatterSetError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ScatterSetName(String);

/// Um objeto do conjunto, com o que o pincel precisa para carimbá-lo.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::SetObject;
/// use daidalos_core::document::{ObjectAssetId, ObjectRef, ObjectSize};
///
/// let barrel = SetObject {
///     asset: ObjectRef::Builtin { id: ObjectAssetId::new("barril")? },
///     size: ObjectSize::new(1.0, 1.0)?,
///     light: None,
///     blocks_light: true,
/// };
/// assert!(barrel.blocks_light);
/// # Ok::<(), daidalos_core::document::ObjectError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetObject {
    /// A referência que o documento grava.
    pub asset: ObjectRef,
    /// Tamanho em células, na escala 1.
    pub size: ObjectSize,
    /// A luz com que o objeto entra no mapa.
    pub light: Option<LightSource>,
    /// Se o objeto entra fazendo sombra.
    pub blocks_light: bool,
}

/// Os valores da barra "Dispersão" como foram salvos; quem aplica os prende nas
/// faixas da barra.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::SetBrush;
///
/// let brush = SetBrush {
///     radius: 1.5,
///     density: 3,
///     scale_min: 60,
///     scale_max: 110,
///     random_rotation: true,
/// };
/// assert_eq!(brush.density, 3);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetBrush {
    /// Raio em células.
    pub radius: f32,
    /// Objetos por carimbo.
    pub density: u8,
    /// Escala mínima em %.
    pub scale_min: u16,
    /// Escala máxima em %.
    pub scale_max: u16,
    /// Se cada objeto gira ao acaso.
    pub random_rotation: bool,
}

/// Um conjunto salvo: nome, de 1 a 100 objetos e a barra.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{ScatterSet, ScatterSetName, SetBrush};
///
/// let brush = SetBrush {
///     radius: 1.5,
///     density: 3,
///     scale_min: 60,
///     scale_max: 110,
///     random_rotation: true,
/// };
/// let empty = ScatterSet::new(ScatterSetName::new("Floresta")?, vec![], brush);
/// assert!(empty.is_err());
/// # Ok::<(), daidalos_app::services::ScatterSetError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawScatterSet")]
pub struct ScatterSet {
    name: ScatterSetName,
    objects: Vec<SetObject>,
    brush: SetBrush,
}

/// O conjunto como gravado, antes de conferir as regras.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawScatterSet {
    name: ScatterSetName,
    objects: Vec<SetObject>,
    brush: SetBrush,
}

/// Conjunto recusado, citando o valor e a regra.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{ScatterSetError, ScatterSetName};
///
/// let error = ScatterSetName::new("a\tb").unwrap_err();
/// assert!(matches!(error, ScatterSetError::Name { .. }));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ScatterSetError {
    /// Nome vazio, longo demais ou com caractere de controle.
    #[error(
        "scatter set name must have 1..={max} characters and no control characters, got {value:?}",
        max = ScatterSetName::MAX_CHARS
    )]
    Name {
        /// O texto recebido.
        value: String,
    },
    /// Nenhum objeto, ou objetos demais.
    #[error(
        "scatter set must have 1..={max} objects, got {count}",
        max = ScatterSet::MAX_OBJECTS
    )]
    ObjectCount {
        /// Quantos vieram.
        count: usize,
    },
    /// Raio que o arquivo não consegue guardar.
    #[error("scatter set brush radius must be a finite number of cells, got {value}")]
    Radius {
        /// O valor recebido.
        value: f32,
    },
}

impl ScatterSetName {
    /// Tamanho máximo, em `char`, depois do trim.
    pub const MAX_CHARS: usize = 80;

    /// Tira o espaço das pontas e confere o nome.
    ///
    /// # Errors
    ///
    /// [`ScatterSetError::Name`] citando o texto recebido.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ScatterSetName;
    ///
    /// assert!(ScatterSetName::new(&"é".repeat(80)).is_ok());
    /// assert!(ScatterSetName::new(&"a".repeat(81)).is_err());
    /// ```
    pub fn new(text: &str) -> Result<Self, ScatterSetError> {
        let trimmed = text.trim();
        let visible = (1..=Self::MAX_CHARS).contains(&trimmed.chars().count());
        if !visible || trimmed.chars().any(char::is_control) {
            let value = text.to_owned();
            return Err(ScatterSetError::Name { value });
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// O nome, já aparado, com a caixa digitada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ScatterSetName;
    ///
    /// assert_eq!(ScatterSetName::new("Ruínas")?.as_str(), "Ruínas");
    /// # Ok::<(), daidalos_app::services::ScatterSetError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// O nome sem caixa: dois nomes iguais aqui são o mesmo conjunto.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::ScatterSetName;
    ///
    /// assert_eq!(ScatterSetName::new("FLORESTA")?.folded(), "floresta");
    /// # Ok::<(), daidalos_app::services::ScatterSetError>(())
    /// ```
    #[must_use]
    pub fn folded(&self) -> String {
        self.0.to_lowercase()
    }
}

impl TryFrom<String> for ScatterSetName {
    type Error = ScatterSetError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<ScatterSetName> for String {
    fn from(name: ScatterSetName) -> Self {
        name.0
    }
}

impl ScatterSet {
    /// Quantos objetos cabem num conjunto.
    pub const MAX_OBJECTS: usize = 100;

    /// Junta nome, objetos (na ordem em que entram) e barra.
    ///
    /// # Errors
    ///
    /// [`ScatterSetError`] sem objeto, com mais de 100 ou com raio não finito.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{ScatterSet, ScatterSetName, SetBrush, SetObject};
    /// use daidalos_core::document::{ObjectAssetId, ObjectRef, ObjectSize};
    ///
    /// let barrel = SetObject {
    ///     asset: ObjectRef::Builtin { id: ObjectAssetId::new("barril")? },
    ///     size: ObjectSize::new(1.0, 1.0)?,
    ///     light: None,
    ///     blocks_light: true,
    /// };
    /// let brush = SetBrush {
    ///     radius: 1.5,
    ///     density: 3,
    ///     scale_min: 60,
    ///     scale_max: 110,
    ///     random_rotation: true,
    /// };
    /// let set = ScatterSet::new(ScatterSetName::new("Adega")?, vec![barrel], brush)?;
    /// assert_eq!(set.objects().len(), 1);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(
        name: ScatterSetName,
        objects: Vec<SetObject>,
        brush: SetBrush,
    ) -> Result<Self, ScatterSetError> {
        let count = objects.len();
        if !(1..=Self::MAX_OBJECTS).contains(&count) {
            return Err(ScatterSetError::ObjectCount { count });
        }
        if !brush.radius.is_finite() {
            let value = brush.radius;
            return Err(ScatterSetError::Radius { value });
        }
        Ok(Self {
            name,
            objects,
            brush,
        })
    }

    /// O nome.
    #[must_use]
    pub const fn name(&self) -> &ScatterSetName {
        &self.name
    }

    /// Os objetos, na ordem em que foram marcados.
    #[must_use]
    pub fn objects(&self) -> &[SetObject] {
        &self.objects
    }

    /// Os valores da barra.
    #[must_use]
    pub const fn brush(&self) -> SetBrush {
        self.brush
    }

    /// O mesmo conjunto com outro nome.
    pub(super) fn renamed(self, name: ScatterSetName) -> Self {
        Self { name, ..self }
    }
}

impl TryFrom<RawScatterSet> for ScatterSet {
    type Error = ScatterSetError;

    fn try_from(raw: RawScatterSet) -> Result<Self, Self::Error> {
        Self::new(raw.name, raw.objects, raw.brush)
    }
}
