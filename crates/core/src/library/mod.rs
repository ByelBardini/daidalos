//! As regras da biblioteca de mapas que o app e o server respeitam igual:
//! nomes de mapa, pasta e tag, limites, a árvore de pastas (destino válido
//! para mover ou criar) e o nome da cópia.

mod folder_tree;
mod names;

pub use folder_tree::{FolderMoveError, FolderTree, FolderTreeError};
pub use names::{
    FolderName, FolderNameError, MAX_FOLDER_DEPTH, MAX_TAGS_PER_MAP, MapName, MapNameError,
    TagName, TagNameError, copy_name,
};
