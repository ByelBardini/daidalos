//! Regras da lixeira: o prazo de 30 dias, o item listado, para onde o
//! restaurado volta e a ordem em que as pastas saem do banco.

use daidalos_api::library::UnixMillis;
use daidalos_api::maps::MapPreview;
use daidalos_api::trash::{RestoredTo, TrashContents, TrashItem, TrashKind};
use daidalos_core::library::{FolderTree, FolderTreeError};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::error::TrashError;
use crate::modules::maps::unix_millis;

/// Quanto um item fica na lixeira antes do expurgo automático.
pub const TRASH_RETENTION: Duration = Duration::days(30);

/// Quando o item apagado em `deleted_at` some de vez.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::trash::purge_at;
/// use time::macros::datetime;
///
/// assert_eq!(purge_at(datetime!(2026-12-02 00:00 UTC)), datetime!(2027-01-01 00:00 UTC));
/// ```
#[must_use]
pub fn purge_at(deleted_at: OffsetDateTime) -> OffsetDateTime {
    deleted_at.saturating_add(TRASH_RETENTION)
}

/// Um item apagado direto (`trash_root_id` nulo), como a lista o mostra.
///
/// # Examples
///
/// ```
/// use daidalos_api::trash::{TrashContents, TrashKind};
/// use daidalos_server::modules::trash::TrashEntry;
///
/// let entry = TrashEntry {
///     kind: TrashKind::Folder,
///     id: uuid::Uuid::from_u128(1),
///     name: "Ravenloft".into(),
///     origin: None,
///     deleted_at: time::OffsetDateTime::UNIX_EPOCH,
///     preview: None,
///     contents: Some(TrashContents { maps: 2, folders: 1 }),
/// };
/// assert_eq!(entry.item().contents.map(|c| c.maps), Some(2));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct TrashEntry {
    /// Mapa ou pasta.
    pub kind: TrashKind,
    /// Id do item.
    pub id: Uuid,
    /// Nome do item.
    pub name: String,
    /// Nome da pasta de onde saiu (viva ou não); `None` = raiz.
    pub origin: Option<String>,
    /// Quando foi para a lixeira.
    pub deleted_at: OffsetDateTime,
    /// Fundo e grid, só do mapa.
    pub preview: Option<MapPreview>,
    /// O que a pasta levou junto, só da pasta.
    pub contents: Option<TrashContents>,
}

impl TrashEntry {
    /// O item como a API manda, com o `purge_at`.
    #[must_use]
    pub fn item(&self) -> TrashItem {
        TrashItem {
            kind: self.kind,
            id: self.id.to_string(),
            name: self.name.clone(),
            origin: self.origin.clone(),
            deleted_at: unix_millis(self.deleted_at),
            purge_at: purge_millis(self.deleted_at),
            preview: self.preview,
            contents: self.contents,
        }
    }
}

fn purge_millis(deleted_at: OffsetDateTime) -> UnixMillis {
    unix_millis(purge_at(deleted_at))
}

/// Para onde o item restaurado vai.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::trash::{RestoreTarget, restore_target};
///
/// let origin = Some(uuid::Uuid::from_u128(4));
/// assert_eq!(restore_target(origin, false), RestoreTarget::Root);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreTarget {
    /// Volta para a pasta de onde saiu (ou para a raiz, se saiu dela).
    Original,
    /// A pasta de origem não está viva: volta para a raiz.
    Root,
}

impl RestoreTarget {
    /// A resposta da API.
    #[must_use]
    pub const fn restored_to(self) -> RestoredTo {
        match self {
            Self::Original => RestoredTo::Original,
            Self::Root => RestoredTo::Root,
        }
    }
}

/// A decisão do restaurar: a origem `None` é a raiz, que está sempre viva;
/// uma pasta de origem morta (na lixeira ou apagada) manda o item para a raiz.
#[must_use]
pub const fn restore_target(origin: Option<Uuid>, origin_is_live: bool) -> RestoreTarget {
    match origin {
        Some(_) if !origin_is_live => RestoreTarget::Root,
        _ => RestoreTarget::Original,
    }
}

/// As pastas `(id, pai)` de uma subárvore na ordem de apagar: a mais funda
/// primeiro, porque `parent_id` é `RESTRICT`. O pai fora da lista conta como raiz.
///
/// # Errors
///
/// [`FolderTreeError::Cycle`] quando os pais dados formam um ciclo.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::trash::deletion_order;
/// use uuid::Uuid;
///
/// let (top, child, grandchild) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
/// let order = deletion_order(&[(top, None), (child, Some(top)), (grandchild, Some(child))])?;
/// assert_eq!(order, vec![grandchild, child, top]);
/// # Ok::<(), daidalos_core::library::FolderTreeError<Uuid>>(())
/// ```
pub fn deletion_order(
    folders: &[(Uuid, Option<Uuid>)],
) -> Result<Vec<Uuid>, FolderTreeError<Uuid>> {
    let inside = |parent: &Uuid| folders.iter().any(|(id, _)| id == parent);
    let links = folders
        .iter()
        .map(|(id, parent)| (*id, parent.filter(|parent| inside(parent))));
    let tree = FolderTree::new(links)?;
    let mut order: Vec<Uuid> = folders.iter().map(|(id, _)| *id).collect();
    order.sort_by_key(|id| std::cmp::Reverse(tree.depth(*id)));
    Ok(order)
}

/// O id da rota como UUID; texto que não é UUID não é item de ninguém.
pub(super) fn item_uuid(kind: TrashKind, id: &str) -> Result<Uuid, TrashError> {
    Uuid::parse_str(id).map_err(|_| TrashError::not_found(kind, id))
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn purge_is_thirty_days_after_deletion() {
        let deleted = datetime!(2026-12-02 00:00 UTC);

        assert_eq!(purge_at(deleted), datetime!(2027-01-01 00:00 UTC));
    }

    #[test]
    fn live_origin_restores_to_original() {
        let origin = Some(Uuid::from_u128(4));

        assert_eq!(restore_target(origin, true), RestoreTarget::Original);
        assert_eq!(restore_target(None, false), RestoreTarget::Original);
    }

    #[test]
    fn dead_origin_restores_to_root() {
        let target = restore_target(Some(Uuid::from_u128(4)), false);

        assert_eq!(target, RestoreTarget::Root);
        assert_eq!(target.restored_to(), RestoredTo::Root);
    }

    #[test]
    fn deletion_puts_grandchild_before_child_before_top() {
        let (outside, top) = (Uuid::from_u128(9), Uuid::from_u128(1));
        let (child, grandchild) = (Uuid::from_u128(2), Uuid::from_u128(3));

        let order = deletion_order(&[
            (top, Some(outside)),
            (grandchild, Some(child)),
            (child, Some(top)),
        ])
        .unwrap();

        assert_eq!(order, vec![grandchild, child, top]);
    }

    #[test]
    fn entry_item_carries_purge_thirty_days_later() {
        let entry = TrashEntry {
            kind: TrashKind::Map,
            id: Uuid::from_u128(7),
            name: "Taverna".into(),
            origin: Some("Barovia".into()),
            deleted_at: datetime!(2026-12-02 00:00 UTC),
            preview: None,
            contents: None,
        };

        let item = entry.item();

        assert_eq!(item.purge_at, unix_millis(datetime!(2027-01-01 00:00 UTC)));
        assert_eq!(item.id, Uuid::from_u128(7).to_string());
    }

    #[test]
    fn non_uuid_id_is_not_found_citing_it() {
        let error = item_uuid(TrashKind::Folder, "abc").unwrap_err();

        assert!(error.to_string().contains("\"abc\""), "{error}");
    }
}
