//! Diálogo "Salvar como" da exportação.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use daidalos_core::export::ImageFormat;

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

/// Porta do diálogo "Salvar como".
pub trait SavePicker {
    /// Pergunta onde salvar, sugerindo `suggested` com a extensão de `format`;
    /// `None` quando o usuário desiste.
    fn pick(&self, suggested: &str, format: ImageFormat) -> Option<PathBuf>;
}

/// Diálogo nativo do sistema.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::{NativeSavePicker, SavePicker};
/// use daidalos_core::export::ImageFormat;
///
/// let chosen = NativeSavePicker.pick("Cripta", ImageFormat::Png);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeSavePicker;

impl SavePicker for NativeSavePicker {
    fn pick(&self, suggested: &str, format: ImageFormat) -> Option<PathBuf> {
        let (label, extension) = file_type(format);
        rfd::FileDialog::new()
            .add_filter(label, &[extension])
            .set_file_name(format!("{suggested}.{extension}"))
            .save_file()
    }
}

/// O nome do filtro no diálogo e a extensão do formato.
fn file_type(format: ImageFormat) -> (&'static str, &'static str) {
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
/// use daidalos_app::services::{SavePicker, ScriptedSavePicker};
/// use daidalos_core::export::ImageFormat;
///
/// let picker = ScriptedSavePicker::new(vec![Some("a.png".into())]);
/// assert_eq!(picker.pick("a", ImageFormat::Png), Some("a.png".into()));
/// assert_eq!(picker.pick("a", ImageFormat::Png), None);
/// ```
#[derive(Debug, Default)]
pub struct ScriptedSavePicker {
    script: Mutex<Script>,
}

#[derive(Debug, Default)]
struct Script {
    answers: Vec<Option<PathBuf>>,
    asked: Vec<(String, ImageFormat)>,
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

    /// Os pedidos feitos: o nome sugerido e o formato, em ordem.
    #[must_use]
    pub fn asked(&self) -> Vec<(String, ImageFormat)> {
        self.script().asked.clone()
    }

    fn script(&self) -> MutexGuard<'_, Script> {
        self.script.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SavePicker for ScriptedSavePicker {
    fn pick(&self, suggested: &str, format: ImageFormat) -> Option<PathBuf> {
        let mut script = self.script();
        script.asked.push((suggested.to_owned(), format));
        script.answers.pop().flatten()
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::export::Quality;

    use super::*;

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
            assert_eq!(file_type(format).1, extension, "format {format:?}");
        }
    }

    #[test]
    fn scripted_picker_answers_in_order_and_records_what_was_asked() {
        let picker = ScriptedSavePicker::new(vec![Some("um.png".into()), None]);
        assert_eq!(
            picker.pick("um", ImageFormat::Png),
            Some(PathBuf::from("um.png"))
        );
        assert_eq!(picker.pick("dois", ImageFormat::WebpLossless), None);
        assert_eq!(picker.pick("três", ImageFormat::Png), None);
        let asked = [
            ("um".to_owned(), ImageFormat::Png),
            ("dois".to_owned(), ImageFormat::WebpLossless),
            ("três".to_owned(), ImageFormat::Png),
        ];
        assert_eq!(picker.asked(), asked);
    }
}
