//! `GET /trash`, `POST /trash/{kind}/{id}/restore`, `DELETE /trash/{kind}/{id}`
//! e `DELETE /trash`: o que está na lixeira e para onde volta.

use serde::{Deserialize, Serialize};

use crate::library::UnixMillis;
use crate::maps::MapPreview;

/// O que um item da lixeira é; minúsculo no JSON e no segmento da rota
/// `/trash/{kind}/{id}`.
///
/// # Examples
///
/// ```
/// use daidalos_api::trash::TrashKind;
///
/// assert_eq!(TrashKind::Folder.as_str(), "folder");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrashKind {
    /// Um mapa apagado sozinho.
    Map,
    /// Uma pasta apagada, com tudo o que estava dentro.
    Folder,
}

impl TrashKind {
    /// O texto do JSON e da rota.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::trash::TrashKind;
    ///
    /// assert_eq!(TrashKind::Map.as_str(), "map");
    /// ```
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Map => "map",
            Self::Folder => "folder",
        }
    }
}

/// Quanto uma pasta apagada leva junto (todos os níveis).
///
/// # Examples
///
/// ```
/// use daidalos_api::trash::TrashContents;
///
/// let contents = TrashContents { maps: 5, folders: 2 };
/// assert_eq!(contents.maps, 5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrashContents {
    /// Mapas dentro da pasta e das subpastas.
    pub maps: u32,
    /// Subpastas, em qualquer nível.
    pub folders: u32,
}

/// Um item da lixeira. `preview` só para mapa; `contents` só para pasta.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_api::trash::{TrashContents, TrashItem, TrashKind};
///
/// let item = TrashItem {
///     kind: TrashKind::Folder,
///     id: "f-1".into(),
///     name: "Campanha".into(),
///     origin: None,
///     deleted_at: UnixMillis::new(0),
///     purge_at: UnixMillis::new(1),
///     preview: None,
///     contents: Some(TrashContents { maps: 2, folders: 0 }),
/// };
/// assert!(item.origin.is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrashItem {
    /// Mapa ou pasta.
    pub kind: TrashKind,
    /// Id do mapa ou da pasta, como texto.
    pub id: String,
    /// Nome do item.
    pub name: String,
    /// Nome da pasta de onde saiu; `None` = raiz.
    pub origin: Option<String>,
    /// Quando foi para a lixeira.
    pub deleted_at: UnixMillis,
    /// Quando o expurgo automático apaga de vez.
    pub purge_at: UnixMillis,
    /// Fundo e grid do mapa, para a miniatura.
    pub preview: Option<MapPreview>,
    /// O que a pasta leva junto.
    pub contents: Option<TrashContents>,
}

/// Resposta do `GET /trash`.
///
/// # Examples
///
/// ```
/// use daidalos_api::trash::TrashListResponse;
///
/// assert!(TrashListResponse { items: Vec::new() }.items.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrashListResponse {
    /// Os itens, do apagado mais recente ao mais antigo.
    pub items: Vec<TrashItem>,
}

/// Para onde o item restaurado voltou.
///
/// # Examples
///
/// ```
/// use daidalos_api::trash::RestoredTo;
///
/// assert_ne!(RestoredTo::Original, RestoredTo::Root);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RestoredTo {
    /// À pasta de onde saiu.
    Original,
    /// À raiz, porque a pasta de origem não existe mais (o aviso do órfão).
    Root,
}

/// Resposta do `POST /trash/{kind}/{id}/restore`.
///
/// # Examples
///
/// ```
/// use daidalos_api::trash::{RestoreResponse, RestoredTo};
///
/// let response = RestoreResponse { restored_to: RestoredTo::Root };
/// assert_eq!(response.restored_to, RestoredTo::Root);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreResponse {
    /// Para onde voltou.
    pub restored_to: RestoredTo,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_kind_is_lowercase_and_matches_as_str() {
        for kind in [TrashKind::Map, TrashKind::Folder] {
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!(r#""{}""#, kind.as_str()));
        }
        assert_eq!(
            serde_json::to_string(&TrashKind::Folder).unwrap(),
            r#""folder""#
        );
    }

    #[test]
    fn restore_response_is_lowercase() {
        let response = RestoreResponse {
            restored_to: RestoredTo::Root,
        };
        let json = serde_json::to_string(&response).unwrap();
        assert_eq!(json, r#"{"restored_to":"root"}"#);
    }

    #[test]
    fn trash_contents_refuses_unknown_field() {
        let refused = serde_json::from_str::<TrashContents>(r#"{"maps":1,"folders":0,"tags":3}"#);
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("unknown field `tags`"), "{message}");
    }
}
