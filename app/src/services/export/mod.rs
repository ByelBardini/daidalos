//! O I/O da exportação, cada um atrás de uma porta: perguntar onde salvar
//! ([`SavePicker`]), gravar sem estragar o que existe ([`ExportSink`]),
//! entregar as imagens ao renderizador ([`PackRenderAssets`]) e mostrar o
//! arquivo na pasta ([`FileRevealer`]).

mod assets;
mod reveal;
mod save_picker;
mod sink;

pub use assets::PackRenderAssets;
pub use reveal::{ExplorerFileRevealer, FileRevealer, RecordingFileRevealer, RevealError};
pub use save_picker::{
    NativeSavePicker, SaveAnswer, SaveKind, SavePicker, ScriptedSavePicker, suggested_file_stem,
};
pub use sink::{ExportFile, ExportSink, InMemoryExportSink, LocalExportSink, SinkError};
