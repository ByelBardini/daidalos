//! Regras das pastas: o id da rota, a árvore viva do dono e as checagens do
//! `FolderTree` do core (ciclo e 16 níveis) traduzidas em [`FoldersError`].

use daidalos_api::folders::{FolderSummary, UpdateFolderRequest};
use daidalos_api::library::FolderId;
use daidalos_core::library::{FolderMoveError, FolderName, FolderTree};
use time::OffsetDateTime;
use uuid::Uuid;

use super::error::FoldersError;

/// Uma pasta como o banco a guarda, sem as marcas da lixeira.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::FolderName;
/// use daidalos_server::modules::folders::Folder;
///
/// let folder = Folder {
///     id: uuid::Uuid::from_u128(1),
///     owner_id: uuid::Uuid::from_u128(9),
///     parent_id: None,
///     name: FolderName::new("Ravenloft")?,
///     created_at: time::OffsetDateTime::UNIX_EPOCH,
/// };
/// assert_eq!(folder.name.as_str(), "Ravenloft");
/// # Ok::<(), daidalos_core::library::FolderNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    /// Id da pasta (UUID v7 em produção).
    pub id: Uuid,
    /// O dono da sessão que a criou.
    pub owner_id: Uuid,
    /// A pasta mãe; `None` é a raiz da biblioteca.
    pub parent_id: Option<Uuid>,
    /// Nome livre (irmãs podem repetir).
    pub name: FolderName,
    /// Quando foi criada, pelo `Clock`.
    pub created_at: OffsetDateTime,
}

/// Uma pasta viva com a contagem dos filhos diretos vivos.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::FolderName;
/// use daidalos_server::modules::folders::{Folder, FolderEntry};
///
/// let entry = FolderEntry {
///     folder: Folder {
///         id: uuid::Uuid::from_u128(1),
///         owner_id: uuid::Uuid::from_u128(9),
///         parent_id: None,
///         name: FolderName::new("Ravenloft")?,
///         created_at: time::OffsetDateTime::UNIX_EPOCH,
///     },
///     map_count: 2,
///     folder_count: 0,
/// };
/// assert_eq!(entry.summary().map_count, 2);
/// # Ok::<(), daidalos_core::library::FolderNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    /// A pasta.
    pub folder: Folder,
    /// Mapas vivos dentro dela (só os diretos).
    pub map_count: u32,
    /// Pastas vivas dentro dela (só as diretas).
    pub folder_count: u32,
}

impl FolderEntry {
    /// A pasta como a API devolve.
    #[must_use]
    pub fn summary(&self) -> FolderSummary {
        FolderSummary {
            id: FolderId::new(self.folder.id.to_string()),
            parent_id: self
                .folder
                .parent_id
                .map(|id| FolderId::new(id.to_string())),
            name: self.folder.name.clone(),
            map_count: self.map_count,
            folder_count: self.folder_count,
        }
    }
}

/// Tudo o que está vivo na biblioteca do dono, do ponto de vista das pastas.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::folders::LiveFolders;
///
/// let empty = LiveFolders { entries: Vec::new(), root_map_count: 0 };
/// assert!(empty.find(uuid::Uuid::nil()).is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LiveFolders {
    /// As pastas vivas do dono.
    pub entries: Vec<FolderEntry>,
    /// Mapas vivos sem pasta.
    pub root_map_count: u32,
}

impl LiveFolders {
    /// A pasta viva com esse id, se o dono a tem.
    #[must_use]
    pub fn find(&self, id: Uuid) -> Option<&FolderEntry> {
        self.entries.iter().find(|entry| entry.folder.id == id)
    }

    /// A árvore das pastas vivas.
    ///
    /// # Errors
    ///
    /// [`FoldersError::CorruptTree`] quando o banco devolveu pai fora da lista ou ciclo.
    pub fn tree(&self) -> Result<FolderTree<Uuid>, FoldersError> {
        let links = self
            .entries
            .iter()
            .map(|entry| (entry.folder.id, entry.folder.parent_id));
        FolderTree::new(links).map_err(FoldersError::CorruptTree)
    }
}

/// O id da rota ou do corpo como UUID; texto que não é UUID não é pasta de ninguém.
pub(super) fn folder_uuid(id: &FolderId) -> Result<Uuid, FoldersError> {
    Uuid::parse_str(id.as_str()).map_err(|_| FoldersError::NotFound {
        folder: id.as_str().to_owned(),
    })
}

/// Pasta nova dentro de `parent` (`None` é a raiz).
pub(super) fn check_create(
    tree: &FolderTree<Uuid>,
    parent: Option<Uuid>,
) -> Result<(), FoldersError> {
    tree.check_create(parent)
        .map_err(|error| refused(error, parent))
}

/// `folder` indo para dentro de `target` (`None` é a raiz).
fn check_move(
    tree: &FolderTree<Uuid>,
    folder: Uuid,
    target: Option<Uuid>,
) -> Result<(), FoldersError> {
    tree.check_move(folder, target)
        .map_err(|error| refused(error, target))
}

/// A pasta viva `folder` com o nome e o pai do pedido aplicados; o que o pedido
/// não traz fica como está.
pub(super) fn updated(
    live: &LiveFolders,
    folder: Uuid,
    request: &UpdateFolderRequest,
) -> Result<FolderEntry, FoldersError> {
    let Some(entry) = live.find(folder) else {
        return Err(FoldersError::NotFound {
            folder: folder.to_string(),
        });
    };
    let mut changed = entry.clone();
    if let Some(target) = request.parent_id() {
        let target = target.map(folder_uuid).transpose()?;
        check_move(&live.tree()?, folder, target)?;
        changed.folder.parent_id = target;
    }
    if let Some(name) = request.name() {
        changed.folder.name = name.clone();
    }
    Ok(changed)
}

fn refused(error: FolderMoveError<Uuid>, target: Option<Uuid>) -> FoldersError {
    match error {
        FolderMoveError::UnknownFolder { folder } => FoldersError::NotFound {
            folder: folder.to_string(),
        },
        FolderMoveError::IntoItself { folder, target } => {
            FoldersError::IntoItself { folder, target }
        }
        FolderMoveError::TooDeep { depth } => FoldersError::TooDeep { target, depth },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u128, parent: Option<u128>) -> FolderEntry {
        FolderEntry {
            folder: Folder {
                id: Uuid::from_u128(id),
                owner_id: Uuid::from_u128(99),
                parent_id: parent.map(Uuid::from_u128),
                name: FolderName::new(&format!("Pasta {id}")).unwrap(),
                created_at: OffsetDateTime::UNIX_EPOCH,
            },
            map_count: 0,
            folder_count: 0,
        }
    }

    fn chain(levels: u128) -> LiveFolders {
        let entries = (1..=levels)
            .map(|id| entry(id, (id > 1).then(|| id - 1)))
            .collect();
        LiveFolders {
            entries,
            root_map_count: 0,
        }
    }

    #[test]
    fn text_that_is_not_a_uuid_is_not_found_citing_it() {
        let error = folder_uuid(&FolderId::new("ravenloft")).unwrap_err();

        assert!(matches!(&error, FoldersError::NotFound { folder } if folder == "ravenloft"));
    }

    #[test]
    fn creating_under_the_sixteenth_level_is_too_deep() {
        let tree = chain(16).tree().unwrap();

        let error = check_create(&tree, Some(Uuid::from_u128(16))).unwrap_err();

        assert!(matches!(error, FoldersError::TooDeep { depth: 17, .. }));
        assert!(check_create(&tree, Some(Uuid::from_u128(15))).is_ok());
    }

    #[test]
    fn creating_under_an_unknown_parent_is_not_found() {
        let tree = chain(1).tree().unwrap();

        let error = check_create(&tree, Some(Uuid::from_u128(7))).unwrap_err();

        assert!(matches!(error, FoldersError::NotFound { .. }));
    }

    #[test]
    fn moving_into_a_grandchild_is_into_itself() {
        let tree = chain(3).tree().unwrap();
        let (top, grandchild) = (Uuid::from_u128(1), Uuid::from_u128(3));

        let error = check_move(&tree, top, Some(grandchild)).unwrap_err();

        assert!(matches!(
            error,
            FoldersError::IntoItself { folder, target } if folder == top && target == grandchild
        ));
    }

    #[test]
    fn a_parent_missing_from_the_live_list_is_a_corrupt_tree() {
        let live = LiveFolders {
            entries: vec![entry(2, Some(1))],
            root_map_count: 0,
        };

        assert!(matches!(live.tree(), Err(FoldersError::CorruptTree(_))));
    }

    fn rename_to(name: &str) -> UpdateFolderRequest {
        UpdateFolderRequest::new(Some(FolderName::new(name).unwrap()), None).unwrap()
    }

    fn move_to_root() -> UpdateFolderRequest {
        UpdateFolderRequest::new(None, Some(None)).unwrap()
    }

    #[test]
    fn rename_keeps_the_parent() {
        let request = rename_to("Barovia");

        let changed = updated(&chain(2), Uuid::from_u128(2), &request).unwrap();

        assert_eq!(changed.folder.name.as_str(), "Barovia");
        assert_eq!(changed.folder.parent_id, Some(Uuid::from_u128(1)));
    }

    #[test]
    fn null_parent_moves_to_the_root() {
        let request = move_to_root();

        let changed = updated(&chain(2), Uuid::from_u128(2), &request).unwrap();

        assert_eq!(changed.folder.parent_id, None);
        assert_eq!(changed.folder.name.as_str(), "Pasta 2");
    }

    #[test]
    fn updating_a_folder_that_is_not_live_is_not_found() {
        let request = rename_to("Barovia");

        let error = updated(&chain(2), Uuid::from_u128(9), &request).unwrap_err();

        assert!(matches!(error, FoldersError::NotFound { .. }));
    }

    #[test]
    fn summary_carries_ids_as_text_and_the_counts() {
        let mut child = entry(2, Some(1));
        child.map_count = 3;

        let summary = child.summary();

        assert_eq!(
            summary.parent_id,
            Some(FolderId::new(Uuid::from_u128(1).to_string()))
        );
        assert_eq!((summary.map_count, summary.folder_count), (3, 0));
    }
}
