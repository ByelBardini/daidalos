use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;

use thiserror::Error;

use super::names::MAX_FOLDER_DEPTH;

/// A árvore de pastas de um dono, só com a forma (id e pai; `None` é a raiz).
/// Responde a pergunta que o app e o server fazem igual: este destino aceita
/// esta pasta sem criar ciclo nem passar de [`MAX_FOLDER_DEPTH`] níveis?
///
/// # Examples
///
/// ```
/// use daidalos_core::library::{FolderMoveError, FolderTree};
///
/// let tree = FolderTree::new([(1, None), (2, Some(1)), (3, Some(2))])?;
/// assert_eq!(tree.depth(3), 3);
/// assert_eq!(tree.check_move(1, Some(3)), Err(FolderMoveError::IntoItself { folder: 1, target: 3 }));
/// assert_eq!(tree.check_move(3, None), Ok(()));
/// # Ok::<(), daidalos_core::library::FolderTreeError<i32>>(())
/// ```
#[derive(Debug, Clone)]
pub struct FolderTree<Id> {
    parents: HashMap<Id, Option<Id>>,
    children: HashMap<Id, Vec<Id>>,
}

/// Lista de pastas que não forma uma árvore, citando a pasta.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::{FolderTree, FolderTreeError};
///
/// let missing = FolderTree::new([(1, Some(9))]).unwrap_err();
/// assert_eq!(missing, FolderTreeError::MissingParent { folder: 1, parent: 9 });
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FolderTreeError<Id: Debug> {
    /// O pai citado não está na lista.
    #[error(
        "folder {folder:?} must have a parent in the tree or none, got missing parent {parent:?}"
    )]
    MissingParent {
        /// A pasta que cita o pai.
        folder: Id,
        /// O pai que não está na lista.
        parent: Id,
    },
    /// Subindo pelos pais a partir desta pasta, nunca se chega à raiz.
    #[error("folder {folder:?} must reach the root through its parents, got a cycle")]
    Cycle {
        /// Uma pasta do ciclo (ou abaixo dele).
        folder: Id,
    },
}

/// Destino recusado para mover ou criar uma pasta.
///
/// # Examples
///
/// ```
/// use daidalos_core::library::{FolderMoveError, FolderTree};
///
/// let tree = FolderTree::new([(1, None)])?;
/// assert_eq!(tree.check_move(1, Some(1)), Err(FolderMoveError::IntoItself { folder: 1, target: 1 }));
/// # Ok::<(), daidalos_core::library::FolderTreeError<i32>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FolderMoveError<Id: Debug> {
    /// O destino é a própria pasta ou uma descendente dela.
    #[error("folder {folder:?} must move outside itself, got target {target:?}")]
    IntoItself {
        /// A pasta movida.
        folder: Id,
        /// O destino, dentro dela.
        target: Id,
    },
    /// A pasta mais funda da subárvore ficaria abaixo do limite.
    #[error("folder depth must be <= {MAX_FOLDER_DEPTH}, got {depth}")]
    TooDeep {
        /// O nível em que a pasta mais funda ficaria.
        depth: u8,
    },
    /// A pasta (movida ou destino) não está na árvore.
    #[error("folder {folder:?} must be in the tree, got an unknown id")]
    UnknownFolder {
        /// O id que não está na árvore.
        folder: Id,
    },
}

impl<Id: Copy + Eq + Hash + Debug> FolderTree<Id> {
    /// Monta a árvore a partir de `(id, pai)`, com a raiz como `None`.
    ///
    /// # Errors
    ///
    /// [`FolderTreeError::MissingParent`] quando um pai não está na lista;
    /// [`FolderTreeError::Cycle`] quando subir pelos pais não chega à raiz.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::{FolderTree, FolderTreeError};
    ///
    /// let cycle = FolderTree::new([(1, Some(2)), (2, Some(1))]).unwrap_err();
    /// assert!(matches!(cycle, FolderTreeError::Cycle { .. }));
    /// ```
    pub fn new(
        entries: impl IntoIterator<Item = (Id, Option<Id>)>,
    ) -> Result<Self, FolderTreeError<Id>> {
        let ordered: Vec<(Id, Option<Id>)> = entries.into_iter().collect();
        let tree = Self {
            parents: ordered.iter().copied().collect(),
            children: children_of(&ordered),
        };
        for (folder, parent) in &ordered {
            tree.check_entry(*folder, *parent)?;
        }
        Ok(tree)
    }

    fn check_entry(&self, folder: Id, parent: Option<Id>) -> Result<(), FolderTreeError<Id>> {
        if let Some(parent) = parent.filter(|parent| !self.parents.contains_key(parent)) {
            return Err(FolderTreeError::MissingParent { folder, parent });
        }
        let mut current = parent;
        for _ in 0..self.parents.len() {
            let Some(id) = current else { return Ok(()) };
            current = self.parents.get(&id).copied().flatten();
        }
        current.map_or(Ok(()), |_| Err(FolderTreeError::Cycle { folder }))
    }

    /// O nível da pasta: a filha da raiz é 1. Um id fora da árvore conta como
    /// a raiz (0).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::FolderTree;
    ///
    /// let tree = FolderTree::new([(1, None), (2, Some(1))])?;
    /// assert_eq!((tree.depth(1), tree.depth(2)), (1, 2));
    /// # Ok::<(), daidalos_core::library::FolderTreeError<i32>>(())
    /// ```
    #[must_use]
    pub fn depth(&self, folder: Id) -> u8 {
        let mut depth: u8 = 0;
        let mut current = self.parents.get(&folder).map(|_| folder);
        while let Some(id) = current {
            depth = depth.saturating_add(1);
            current = self.parents.get(&id).copied().flatten();
        }
        depth
    }

    /// Quantos níveis a pasta ocupa com o que tem dentro: sozinha, 1. Um id
    /// fora da árvore ocupa 0.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::FolderTree;
    ///
    /// let tree = FolderTree::new([(1, None), (2, Some(1))])?;
    /// assert_eq!((tree.subtree_height(1), tree.subtree_height(2)), (2, 1));
    /// # Ok::<(), daidalos_core::library::FolderTreeError<i32>>(())
    /// ```
    #[must_use]
    pub fn subtree_height(&self, folder: Id) -> u8 {
        if !self.parents.contains_key(&folder) {
            return 0;
        }
        let deepest_child = self
            .children
            .get(&folder)
            .into_iter()
            .flatten()
            .map(|child| self.subtree_height(*child))
            .max()
            .unwrap_or(0);
        deepest_child.saturating_add(1)
    }

    /// Todas as pastas abaixo desta, em qualquer ordem, sem ela mesma.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::FolderTree;
    ///
    /// let tree = FolderTree::new([(1, None), (2, Some(1)), (3, Some(2))])?;
    /// assert_eq!(tree.descendants(2), vec![3]);
    /// # Ok::<(), daidalos_core::library::FolderTreeError<i32>>(())
    /// ```
    #[must_use]
    pub fn descendants(&self, folder: Id) -> Vec<Id> {
        let mut found = Vec::new();
        let mut pending = vec![folder];
        while let Some(id) = pending.pop() {
            let below = self.children.get(&id).into_iter().flatten().copied();
            for child in below {
                found.push(child);
                pending.push(child);
            }
        }
        found
    }

    /// Confere se `folder` pode ir para dentro de `target` (`None` é a raiz).
    ///
    /// # Errors
    ///
    /// [`FolderMoveError::UnknownFolder`] para id fora da árvore,
    /// [`FolderMoveError::IntoItself`] para destino na própria subárvore e
    /// [`FolderMoveError::TooDeep`] quando a pasta mais funda passaria de 16.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::FolderTree;
    ///
    /// let tree = FolderTree::new([(1, None), (2, None)])?;
    /// assert_eq!(tree.check_move(2, Some(1)), Ok(()));
    /// # Ok::<(), daidalos_core::library::FolderTreeError<i32>>(())
    /// ```
    pub fn check_move(&self, folder: Id, target: Option<Id>) -> Result<(), FolderMoveError<Id>> {
        self.check_known(folder)?;
        let target_depth = self.depth_of_target(target)?;
        if let Some(target) = target.filter(|target| self.is_within(*target, folder)) {
            return Err(FolderMoveError::IntoItself { folder, target });
        }
        check_depth(target_depth.saturating_add(self.subtree_height(folder)))
    }

    /// Confere se uma pasta nova cabe dentro de `parent` (`None` é a raiz).
    ///
    /// # Errors
    ///
    /// [`FolderMoveError::UnknownFolder`] para pai fora da árvore e
    /// [`FolderMoveError::TooDeep`] quando a pasta nova passaria de 16.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::library::FolderTree;
    ///
    /// let tree = FolderTree::new([(1, None)])?;
    /// assert_eq!(tree.check_create(Some(1)), Ok(()));
    /// # Ok::<(), daidalos_core::library::FolderTreeError<i32>>(())
    /// ```
    pub fn check_create(&self, parent: Option<Id>) -> Result<(), FolderMoveError<Id>> {
        let parent_depth = self.depth_of_target(parent)?;
        check_depth(parent_depth.saturating_add(1))
    }

    fn check_known(&self, folder: Id) -> Result<(), FolderMoveError<Id>> {
        if self.parents.contains_key(&folder) {
            return Ok(());
        }
        Err(FolderMoveError::UnknownFolder { folder })
    }

    fn depth_of_target(&self, target: Option<Id>) -> Result<u8, FolderMoveError<Id>> {
        let Some(target) = target else { return Ok(0) };
        self.check_known(target)?;
        Ok(self.depth(target))
    }

    fn is_within(&self, candidate: Id, folder: Id) -> bool {
        let mut current = Some(candidate);
        while let Some(id) = current {
            if id == folder {
                return true;
            }
            current = self.parents.get(&id).copied().flatten();
        }
        false
    }
}

fn children_of<Id: Copy + Eq + Hash>(entries: &[(Id, Option<Id>)]) -> HashMap<Id, Vec<Id>> {
    let mut children: HashMap<Id, Vec<Id>> = HashMap::new();
    for (folder, parent) in entries {
        if let Some(parent) = parent {
            children.entry(*parent).or_default().push(*folder);
        }
    }
    children
}

fn check_depth<Id: Debug>(depth: u8) -> Result<(), FolderMoveError<Id>> {
    if depth > MAX_FOLDER_DEPTH {
        return Err(FolderMoveError::TooDeep { depth });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Biblioteca → A(1) → B(2) → C(3).
    fn chain_a_b_c() -> FolderTree<u32> {
        FolderTree::new([(1, None), (2, Some(1)), (3, Some(2))]).unwrap()
    }

    /// Pastas 1..=levels, cada uma filha da anterior; a 1 é filha da raiz.
    fn chain(levels: u32) -> Vec<(u32, Option<u32>)> {
        (1..=levels)
            .map(|id| (id, (id > 1).then(|| id - 1)))
            .collect()
    }

    #[test]
    fn moving_a_folder_into_its_descendant_is_refused() {
        assert_eq!(
            chain_a_b_c().check_move(1, Some(3)),
            Err(FolderMoveError::IntoItself {
                folder: 1,
                target: 3
            })
        );
    }

    #[test]
    fn moving_a_folder_into_itself_is_refused() {
        assert_eq!(
            chain_a_b_c().check_move(1, Some(1)),
            Err(FolderMoveError::IntoItself {
                folder: 1,
                target: 1
            })
        );
    }

    #[test]
    fn moving_a_deep_folder_to_the_root_is_allowed() {
        assert_eq!(chain_a_b_c().check_move(3, None), Ok(()));
    }

    #[test]
    fn moving_a_two_level_folder_to_level_15_is_too_deep() {
        let mut entries = chain(15);
        entries.extend([(100, None), (101, Some(100))]);
        let tree = FolderTree::new(entries).unwrap();
        let refused = tree.check_move(100, Some(15)).unwrap_err();
        assert_eq!(refused, FolderMoveError::TooDeep { depth: 17 });
        assert_eq!(refused.to_string(), "folder depth must be <= 16, got 17");
        assert_eq!(tree.check_move(100, Some(14)), Ok(()));
    }

    #[test]
    fn creating_below_level_16_is_too_deep_and_below_15_is_allowed() {
        let tree = FolderTree::new(chain(16)).unwrap();
        assert_eq!(
            tree.check_create(Some(16)),
            Err(FolderMoveError::TooDeep { depth: 17 })
        );
        assert_eq!(tree.check_create(Some(15)), Ok(()));
    }

    #[test]
    fn tree_with_a_missing_parent_is_refused() {
        assert_eq!(
            FolderTree::new([(1, None), (2, Some(7))]).unwrap_err(),
            FolderTreeError::MissingParent {
                folder: 2,
                parent: 7
            }
        );
    }

    #[test]
    fn tree_with_a_cycle_is_refused() {
        let refused = FolderTree::new([(1, Some(2)), (2, Some(1))]).unwrap_err();
        assert_eq!(refused, FolderTreeError::Cycle { folder: 1 });
    }

    #[test]
    fn descendants_lists_every_folder_below() {
        let mut found = chain_a_b_c().descendants(1);
        found.sort_unstable();
        assert_eq!(found, vec![2, 3]);
    }

    #[test]
    fn depth_counts_from_the_root_and_height_from_the_folder() {
        let tree = chain_a_b_c();
        assert_eq!((tree.depth(1), tree.depth(3)), (1, 3));
        assert_eq!((tree.subtree_height(1), tree.subtree_height(3)), (3, 1));
    }

    #[test]
    fn unknown_folder_or_target_is_refused() {
        let tree = chain_a_b_c();
        assert_eq!(
            tree.check_move(9, None),
            Err(FolderMoveError::UnknownFolder { folder: 9 })
        );
        assert_eq!(
            tree.check_move(1, Some(9)),
            Err(FolderMoveError::UnknownFolder { folder: 9 })
        );
        assert_eq!(
            tree.check_create(Some(9)),
            Err(FolderMoveError::UnknownFolder { folder: 9 })
        );
    }
}
