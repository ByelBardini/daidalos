//! Diálogo de arquivo para importar uma textura. O único lugar que importa `rfd`.

use std::path::Path;
use std::sync::Mutex;

/// O que o diálogo devolveu quando o usuário escolheu um arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickedTexture {
    /// Arquivo escolhido: os bytes e o nome (`chao-da-taverna.png`).
    Picked {
        /// Conteúdo do arquivo, ainda sem validar.
        bytes: Vec<u8>,
        /// Nome do arquivo, sem a pasta.
        name: String,
    },
    /// O usuário fechou o diálogo sem escolher: nada muda.
    Cancelled,
}

/// Não foi possível ler o arquivo escolhido.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("texture file {path} must be readable, failed: {reason}")]
pub struct FilePickError {
    /// Caminho do arquivo escolhido.
    pub path: String,
    /// Motivo devolvido pelo sistema.
    pub reason: String,
}

/// Porta do diálogo "Importar textura…".
pub trait TextureFilePicker {
    /// Abre o diálogo (png, webp, jpg, jpeg) e lê o arquivo escolhido.
    ///
    /// # Errors
    ///
    /// [`FilePickError`] citando o caminho quando a leitura falha.
    fn pick(&self) -> Result<PickedTexture, FilePickError>;
}

/// Diálogo nativo do sistema.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeFilePicker;

impl TextureFilePicker for NativeFilePicker {
    fn pick(&self) -> Result<PickedTexture, FilePickError> {
        let chosen = rfd::FileDialog::new()
            .add_filter("Imagem", &["png", "webp", "jpg", "jpeg"])
            .pick_file();
        match chosen {
            Some(path) => read_picked(&path),
            None => Ok(PickedTexture::Cancelled),
        }
    }
}

fn read_picked(path: &Path) -> Result<PickedTexture, FilePickError> {
    let bytes = std::fs::read(path).map_err(|error| FilePickError {
        path: path.display().to_string(),
        reason: error.to_string(),
    })?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(PickedTexture::Picked { bytes, name })
}

/// Fake de teste: devolve as respostas na ordem e `Cancelled` quando acabam.
#[derive(Debug, Default)]
pub struct ScriptedFilePicker {
    answers: Mutex<Vec<Result<PickedTexture, FilePickError>>>,
}

impl ScriptedFilePicker {
    /// Monta o fake com as respostas, da primeira para a última.
    #[must_use]
    pub fn new(mut answers: Vec<Result<PickedTexture, FilePickError>>) -> Self {
        answers.reverse();
        Self {
            answers: Mutex::new(answers),
        }
    }
}

impl TextureFilePicker for ScriptedFilePicker {
    fn pick(&self) -> Result<PickedTexture, FilePickError> {
        let mut answers = self
            .answers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        answers.pop().unwrap_or(Ok(PickedTexture::Cancelled))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picked(name: &str) -> PickedTexture {
        PickedTexture::Picked {
            bytes: vec![1, 2, 3],
            name: name.to_owned(),
        }
    }

    #[test]
    fn scripted_picker_returns_answers_in_order() {
        let picker = ScriptedFilePicker::new(vec![Ok(picked("a.png")), Ok(picked("b.png"))]);
        assert_eq!(picker.pick(), Ok(picked("a.png")));
        assert_eq!(picker.pick(), Ok(picked("b.png")));
    }

    #[test]
    fn scripted_picker_cancels_when_answers_run_out() {
        let picker = ScriptedFilePicker::new(vec![]);
        assert_eq!(picker.pick(), Ok(PickedTexture::Cancelled));
    }

    #[test]
    fn scripted_picker_reports_unreadable_file_with_its_path() {
        let failure = FilePickError {
            path: "C:/x/y.png".to_owned(),
            reason: "denied".to_owned(),
        };
        let picker = ScriptedFilePicker::new(vec![Err(failure.clone())]);
        assert_eq!(picker.pick(), Err(failure));
    }

    #[test]
    fn read_picked_returns_bytes_and_file_name() {
        let path = std::env::temp_dir().join("daidalos-picker-test-read.png");
        std::fs::write(&path, [9, 8, 7]).expect("temp dir is writable in tests");
        let result = read_picked(&path);
        std::fs::remove_file(&path).expect("file was just written");
        assert_eq!(
            result,
            Ok(picked_with("daidalos-picker-test-read.png", &[9, 8, 7]))
        );
    }

    fn picked_with(name: &str, bytes: &[u8]) -> PickedTexture {
        PickedTexture::Picked {
            bytes: bytes.to_vec(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn read_picked_of_missing_file_cites_the_path() {
        let path = std::env::temp_dir().join("daidalos-picker-test-missing.png");
        let error = read_picked(&path).expect_err("file does not exist");
        assert!(error.path.contains("daidalos-picker-test-missing.png"));
    }
}
