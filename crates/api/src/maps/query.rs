//! A query string do `GET /maps`: o único lugar que a conhece, para o app
//! escrever e o server ler o mesmo par.

use std::fmt::{self, Write as _};

use serde::{Deserialize, Serialize};

use crate::library::{FolderId, TagId};

const ROOT_FOLDER: &str = "root";
const FOLDER_PARAM: &str = "folder";
const TAG_PARAM: &str = "tag";
const SEARCH_PARAM: &str = "q";
const SORT_PARAM: &str = "sort";
const ONE_SCOPE: &str = "map list takes one of folder, tag or q";
const SORTS: &str = "sort must be edited, name or created";
const PARAMS: &str = "map list takes folder, tag, q and sort";

/// Texto da busca: sem espaço nas pontas, 1..=120 caracteres.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::SearchText;
///
/// assert_eq!(SearchText::new("  cripta ")?.as_str(), "cripta");
/// assert!(SearchText::new("   ").is_err());
/// # Ok::<(), daidalos_api::maps::SearchTextError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SearchText(String);

impl SearchText {
    /// Tamanho máximo, em `char`.
    pub const MAX_CHARS: usize = 120;

    /// Tira o espaço das pontas e confere o tamanho.
    ///
    /// # Errors
    ///
    /// [`SearchTextError::Length`] fora de 1..=120 depois do trim.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::{SearchText, SearchTextError};
    ///
    /// let refused = SearchText::new(&"x".repeat(121));
    /// assert_eq!(refused, Err(SearchTextError::Length { length: 121 }));
    /// ```
    pub fn new(text: &str) -> Result<Self, SearchTextError> {
        let trimmed = text.trim();
        let length = trimmed.chars().count();
        if length == 0 || length > Self::MAX_CHARS {
            return Err(SearchTextError::Length { length });
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// O texto, já sem espaço nas pontas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::SearchText;
    ///
    /// assert_eq!(SearchText::new("ruína")?.as_str(), "ruína");
    /// # Ok::<(), daidalos_api::maps::SearchTextError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Por que um [`SearchText`] foi recusado.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::SearchTextError;
///
/// let message = SearchTextError::Length { length: 0 }.to_string();
/// assert!(message.contains("1..=120"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchTextError {
    /// Tamanho fora da faixa depois do trim.
    Length {
        /// Quantos caracteres sobraram.
        length: usize,
    },
}

impl fmt::Display for SearchTextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Length { length } = self;
        write!(
            formatter,
            "search text must have 1..={} characters after trimming, got {length}",
            SearchText::MAX_CHARS
        )
    }
}

impl std::error::Error for SearchTextError {}

/// De onde vêm os mapas da lista.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::FolderId;
/// use daidalos_api::maps::MapScope;
///
/// assert_ne!(MapScope::Folder(None), MapScope::Folder(Some(FolderId::new("f-1"))));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapScope {
    /// Os mapas de uma pasta (só o nível imediato); `None` = raiz.
    Folder(Option<FolderId>),
    /// Os mapas da tag, na biblioteca toda.
    Tag(TagId),
    /// Busca por nome do mapa e de tag, na biblioteca toda.
    Search(SearchText),
}

impl MapScope {
    fn to_pair(&self) -> (&'static str, &str) {
        match self {
            Self::Folder(None) => (FOLDER_PARAM, ROOT_FOLDER),
            Self::Folder(Some(id)) => (FOLDER_PARAM, id.as_str()),
            Self::Tag(id) => (TAG_PARAM, id.as_str()),
            Self::Search(text) => (SEARCH_PARAM, text.as_str()),
        }
    }

    fn from_pair(key: &str, value: &str) -> Result<Self, MapListQueryError> {
        match key {
            FOLDER_PARAM if value == ROOT_FOLDER => Ok(Self::Folder(None)),
            FOLDER_PARAM => Ok(Self::Folder(Some(FolderId::new(non_empty(key, value)?)))),
            TAG_PARAM => Ok(Self::Tag(TagId::new(non_empty(key, value)?))),
            _ => SearchText::new(value)
                .map(Self::Search)
                .map_err(MapListQueryError::Search),
        }
    }
}

fn non_empty<'a>(key: &str, value: &'a str) -> Result<&'a str, MapListQueryError> {
    if value.is_empty() {
        return Err(MapListQueryError::EmptyId {
            param: key.to_owned(),
        });
    }
    Ok(value)
}

/// A ordem da lista; o padrão é a última edição.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MapSort;
///
/// assert_eq!(MapSort::default(), MapSort::Edited);
/// assert_eq!(MapSort::Name.as_str(), "name");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapSort {
    /// Editado mais recente primeiro.
    #[default]
    Edited,
    /// Nome, de A a Z.
    Name,
    /// Criado mais recente primeiro.
    Created,
}

impl MapSort {
    /// O texto da query (`edited`, `name`, `created`).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::MapSort;
    ///
    /// assert_eq!(MapSort::Created.as_str(), "created");
    /// ```
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Edited => "edited",
            Self::Name => "name",
            Self::Created => "created",
        }
    }

    fn parse(value: &str) -> Result<Self, MapListQueryError> {
        [Self::Edited, Self::Name, Self::Created]
            .into_iter()
            .find(|sort| sort.as_str() == value)
            .ok_or_else(|| MapListQueryError::UnknownSort {
                value: value.to_owned(),
            })
    }
}

/// A query do `GET /maps`: um escopo e a ordem. Formas: `folder=root`,
/// `folder=<id>`, `tag=<id>` ou `q=<texto>`, sempre com `&sort=<ordem>`.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::{MapListQuery, MapScope, MapSort};
///
/// let query = MapListQuery { scope: MapScope::Folder(None), sort: MapSort::Edited };
/// assert_eq!(query.to_query_string(), "folder=root&sort=edited");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapListQuery {
    /// De onde vêm os mapas.
    pub scope: MapScope,
    /// A ordem.
    pub sort: MapSort,
}

impl MapListQuery {
    /// A query string, sem o `?`, com cada valor codificado em percentual.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::{MapListQuery, MapScope, MapSort, SearchText};
    ///
    /// let scope = MapScope::Search(SearchText::new("sala do trono")?);
    /// let query = MapListQuery { scope, sort: MapSort::Name };
    /// assert_eq!(query.to_query_string(), "q=sala%20do%20trono&sort=name");
    /// # Ok::<(), daidalos_api::maps::SearchTextError>(())
    /// ```
    #[must_use]
    pub fn to_query_string(&self) -> String {
        let (key, value) = self.scope.to_pair();
        format!(
            "{key}={}&{SORT_PARAM}={}",
            percent_encoded(value),
            self.sort.as_str()
        )
    }

    /// Lê os pares já decodificados (como o extrator `Query` do server os
    /// entrega). Exatamente um escopo; `sort` ausente é `edited`.
    ///
    /// # Errors
    ///
    /// [`MapListQueryError`] sem escopo, com dois, com parâmetro desconhecido
    /// ou repetido, ordem desconhecida, id vazio ou busca fora da faixa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::{MapListQuery, MapScope, MapSort};
    ///
    /// let pairs = [("folder".to_owned(), "root".to_owned())];
    /// let query = MapListQuery::from_query_pairs(&pairs)?;
    /// assert_eq!(query.scope, MapScope::Folder(None));
    /// assert_eq!(query.sort, MapSort::Edited);
    /// # Ok::<(), daidalos_api::maps::MapListQueryError>(())
    /// ```
    pub fn from_query_pairs(pairs: &[(String, String)]) -> Result<Self, MapListQueryError> {
        let mut scope: Option<(&str, MapScope)> = None;
        let mut sort = None;
        for (key, value) in pairs {
            match key.as_str() {
                SORT_PARAM => sort = Some(only_sort(sort, value)?),
                FOLDER_PARAM | TAG_PARAM | SEARCH_PARAM => {
                    let first = scope.as_ref().map(|(first, _)| *first);
                    scope = Some(only_scope(first, key, value)?);
                }
                _ => return Err(MapListQueryError::UnknownParam { name: key.clone() }),
            }
        }
        let (_, scope) = scope.ok_or(MapListQueryError::MissingScope)?;
        Ok(Self {
            scope,
            sort: sort.unwrap_or_default(),
        })
    }
}

fn only_sort(previous: Option<MapSort>, value: &str) -> Result<MapSort, MapListQueryError> {
    if previous.is_some() {
        return Err(MapListQueryError::RepeatedSort);
    }
    MapSort::parse(value)
}

fn only_scope<'a>(
    first: Option<&str>,
    key: &'a str,
    value: &str,
) -> Result<(&'a str, MapScope), MapListQueryError> {
    if let Some(first) = first {
        return Err(MapListQueryError::ManyScopes {
            first: first.to_owned(),
            second: key.to_owned(),
        });
    }
    Ok((key, MapScope::from_pair(key, value)?))
}

// Só os não reservados da RFC 3986 passam crus; o resto (acento inclusive) vai
// como `%XX` dos bytes UTF-8, que o server decodifica antes do `from_query_pairs`.
fn percent_encoded(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// Por que uma query do `GET /maps` foi recusada; cita o parâmetro ou o valor.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MapListQueryError;
///
/// let message = MapListQueryError::UnknownSort { value: "size".into() }.to_string();
/// assert!(message.contains("got size"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapListQueryError {
    /// Nenhum de `folder`, `tag` ou `q`.
    MissingScope,
    /// Dois escopos (ou o mesmo duas vezes).
    ManyScopes {
        /// O primeiro parâmetro de escopo.
        first: String,
        /// O segundo.
        second: String,
    },
    /// `sort` duas vezes.
    RepeatedSort,
    /// `sort` com valor fora de `edited`, `name`, `created`.
    UnknownSort {
        /// O valor recebido.
        value: String,
    },
    /// Parâmetro que a lista não conhece.
    UnknownParam {
        /// O nome recebido.
        name: String,
    },
    /// `folder=` ou `tag=` sem id.
    EmptyId {
        /// O parâmetro vazio.
        param: String,
    },
    /// O texto do `q` fora da faixa.
    Search(SearchTextError),
}

impl fmt::Display for MapListQueryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingScope => write!(formatter, "{ONE_SCOPE}, got none"),
            Self::ManyScopes { first, second } => {
                write!(formatter, "{ONE_SCOPE}, got {first} and {second}")
            }
            Self::RepeatedSort => {
                formatter.write_str("sort must appear at most once, got it twice")
            }
            Self::UnknownSort { value } => write!(formatter, "{SORTS}, got {value}"),
            Self::UnknownParam { name } => write!(formatter, "{PARAMS}, got {name}"),
            Self::EmptyId { param } => {
                write!(formatter, "{param} must be an id or root, got nothing")
            }
            Self::Search(error) => write!(formatter, "q: {error}"),
        }
    }
}

impl std::error::Error for MapListQueryError {}

#[cfg(test)]
mod tests;
