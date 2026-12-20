//! Diálogo "Salvar como" da exportação.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};

use daidalos_core::export::ImageFormat;
use dioxus::desktop::DesktopContext;
use dioxus::prelude::try_consume_context;

/// O que o Windows não aceita num nome de arquivo, além dos controles.
const FORBIDDEN: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const FALLBACK_STEM: &str = "mapa";

/// O nome sugerido ao exportar, sem extensão: o do mapa sem o que o Windows
/// recusa, e `mapa` quando não sobra nada.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::suggested_file_stem;
///
/// assert_eq!(suggested_file_stem("Cripta: A/B?"), "Cripta AB");
/// assert_eq!(suggested_file_stem("..."), "mapa");
/// ```
#[must_use]
pub fn suggested_file_stem(map_name: &str) -> String {
    let kept: String = map_name
        .chars()
        .filter(|letter| !letter.is_control() && !FORBIDDEN.contains(letter))
        .collect();
    let stem = kept.trim_start().trim_end_matches(['.', ' ']);
    if stem.is_empty() {
        return FALLBACK_STEM.to_owned();
    }
    stem.to_owned()
}

/// Que arquivo o "Salvar como" grava.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::SaveKind;
/// use daidalos_core::export::ImageFormat;
///
/// assert_ne!(SaveKind::Lorkarium, SaveKind::Image(ImageFormat::Png));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveKind {
    /// Uma imagem do mapa.
    Image(ImageFormat),
    /// O arquivo `.lkmap`, que o Lorkarium importa.
    Lorkarium,
}

/// A resposta do "Salvar como", que chega quando o usuário decide.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::SaveAnswer;
///
/// let gave_up: SaveAnswer = Box::pin(async { None });
/// ```
pub type SaveAnswer = Pin<Box<dyn Future<Output = Option<PathBuf>>>>;

/// Porta do diálogo "Salvar como".
pub trait SavePicker {
    /// Pergunta onde salvar, sugerindo `suggested` com a extensão de `kind`;
    /// `None` quando o usuário desiste. Não pode prender a thread da
    /// interface: o segundo clique reentraria no evento que abriu o diálogo.
    fn pick(&self, suggested: &str, kind: SaveKind) -> SaveAnswer;
}

/// Diálogo nativo do sistema.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::{NativeSavePicker, SaveKind, SavePicker};
///
/// let chosen = NativeSavePicker.pick("Cripta", SaveKind::Lorkarium);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeSavePicker;

impl SavePicker for NativeSavePicker {
    fn pick(&self, suggested: &str, kind: SaveKind) -> SaveAnswer {
        let (label, extension) = file_type(kind);
        let dialog = rfd::AsyncFileDialog::new()
            .add_filter(label, &[extension])
            .set_file_name(format!("{suggested}.{extension}"));
        let answer = owned_by_the_window(dialog).save_file();
        Box::pin(async move { answer.await.map(|file| file.path().to_path_buf()) })
    }
}

/// Com a janela do app como dona, ela não aceita clique com o diálogo aberto.
fn owned_by_the_window(dialog: rfd::AsyncFileDialog) -> rfd::AsyncFileDialog {
    match try_consume_context::<DesktopContext>() {
        Some(desktop) => dialog.set_parent(&*desktop.window),
        None => dialog,
    }
}

/// O nome do filtro no diálogo e a extensão do arquivo.
fn file_type(kind: SaveKind) -> (&'static str, &'static str) {
    let format = match kind {
        SaveKind::Image(format) => format,
        SaveKind::Lorkarium => return ("Lorkarium", "lkmap"),
    };
    match format {
        ImageFormat::Png => ("PNG", "png"),
        ImageFormat::Jpeg { .. } => ("JPG", "jpg"),
        ImageFormat::Webp { .. } | ImageFormat::WebpLossless => ("WebP", "webp"),
    }
}

/// Fake de teste: devolve as respostas na ordem (`None` quando acabam, como
/// quem cancela) e guarda o que foi pedido.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{SaveKind, SavePicker, ScriptedSavePicker};
///
/// let picker = ScriptedSavePicker::new(vec![Some("a.lkmap".into())]);
/// let _answer = picker.pick("a", SaveKind::Lorkarium);
/// assert_eq!(picker.asked().len(), 1);
/// ```
#[derive(Debug, Default)]
pub struct ScriptedSavePicker {
    script: Mutex<Script>,
}

#[derive(Debug, Default)]
struct Script {
    answers: Vec<Option<PathBuf>>,
    asked: Vec<(String, SaveKind)>,
}

impl ScriptedSavePicker {
    /// Monta o fake com as respostas, da primeira para a última.
    #[must_use]
    pub fn new(mut answers: Vec<Option<PathBuf>>) -> Self {
        answers.reverse();
        let script = Script {
            answers,
            asked: Vec::new(),
        };
        Self {
            script: Mutex::new(script),
        }
    }

    /// Os pedidos feitos: o nome sugerido e o tipo, em ordem.
    #[must_use]
    pub fn asked(&self) -> Vec<(String, SaveKind)> {
        self.script().asked.clone()
    }

    fn script(&self) -> MutexGuard<'_, Script> {
        self.script.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SavePicker for ScriptedSavePicker {
    fn pick(&self, suggested: &str, kind: SaveKind) -> SaveAnswer {
        let mut script = self.script();
        script.asked.push((suggested.to_owned(), kind));
        let answer = script.answers.pop().flatten();
        Box::pin(std::future::ready(answer))
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use daidalos_core::export::Quality;

    use super::*;

    /// O fake responde na hora: uma consulta basta.
    fn answered(picker: &ScriptedSavePicker, name: &str, kind: SaveKind) -> Option<PathBuf> {
        let answer = pin!(picker.pick(name, kind));
        match answer.poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(chosen) => chosen,
            Poll::Pending => None,
        }
    }

    #[test]
    fn characters_windows_refuses_are_removed_from_the_map_name() {
        assert_eq!(suggested_file_stem("Cripta: A/B?"), "Cripta AB");
        assert_eq!(suggested_file_stem("a\\b*c\"d<e>f|g\u{7}h\ni"), "abcdefghi");
    }

    #[test]
    fn trailing_dots_and_spaces_are_trimmed() {
        assert_eq!(suggested_file_stem("  Salão 2.1 . . "), "Salão 2.1");
    }

    #[test]
    fn a_name_with_nothing_usable_becomes_mapa() {
        for name in ["...", " . ", "???", ""] {
            assert_eq!(suggested_file_stem(name), "mapa", "name {name:?}");
        }
    }

    #[test]
    fn each_format_has_its_extension() {
        let quality = Quality::DEFAULT;
        let cases = [
            (ImageFormat::Png, "png"),
            (ImageFormat::Jpeg { quality }, "jpg"),
            (ImageFormat::Webp { quality }, "webp"),
            (ImageFormat::WebpLossless, "webp"),
        ];
        for (format, extension) in cases {
            let kind = SaveKind::Image(format);
            assert_eq!(file_type(kind).1, extension, "format {format:?}");
        }
    }

    #[test]
    fn the_lorkarium_file_has_its_own_extension() {
        assert_eq!(file_type(SaveKind::Lorkarium), ("Lorkarium", "lkmap"));
    }

    #[test]
    fn scripted_picker_answers_in_order_and_records_what_was_asked() {
        let picker = ScriptedSavePicker::new(vec![Some("um.png".into()), None]);
        let png = SaveKind::Image(ImageFormat::Png);
        assert_eq!(answered(&picker, "um", png), Some(PathBuf::from("um.png")));
        assert_eq!(answered(&picker, "dois", SaveKind::Lorkarium), None);
        assert_eq!(answered(&picker, "três", png), None);
        let asked = [
            ("um".to_owned(), SaveKind::Image(ImageFormat::Png)),
            ("dois".to_owned(), SaveKind::Lorkarium),
            ("três".to_owned(), SaveKind::Image(ImageFormat::Png)),
        ];
        assert_eq!(picker.asked(), asked);
    }
}
