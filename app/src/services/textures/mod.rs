//! Texturas das formas: o catálogo do pacote inicial embutido, o cache local
//! das texturas importadas (por hash) e o diálogo de arquivo, cada um atrás de
//! uma porta. `dirs`, `rfd` e `std::fs` vivem só aqui.

mod file_picker;
mod folder_picker;
mod pack;
mod store;

pub use file_picker::{
    FilePickError, NativeFilePicker, PickedTexture, ScriptedFilePicker, TextureFilePicker,
};
pub use folder_picker::{KitFolderPicker, NativeFolderPicker, ScriptedFolderPicker};
pub use pack::{PackTexture, TexturePack};
pub use store::{InMemoryTextureStore, LocalTextureStore, TextureStore, TextureStoreError};
