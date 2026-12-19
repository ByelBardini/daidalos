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

/// Porta do diálogo "Salvar como".
pub trait SavePicker {
    /// Pergunta onde salvar, sugerindo `suggested` com a extensão de `kind`;
    /// `None` quando o usuário desiste.
    fn pick(&self, suggested: &str, kind: SaveKind) -> Option<PathBuf>;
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
    fn pick(&self, suggested: &str, kind: SaveKind) -> Option<PathBuf> {
        let (label, extension) = file_type(kind);
        rfd::FileDialog::new()
            .add_filter(label, &[extension])
            .set_file_name(format!("{suggested}.{extension}"))
            .save_file()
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
/// assert_eq!(picker.pick("a", SaveKind::Lorkarium), Some("a.lkmap".into()));
/// assert_eq!(picker.pick("a", SaveKind::Lorkarium), None);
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
    fn pick(&self, suggested: &str, kind: SaveKind) -> Option<PathBuf> {
        let mut script = self.script();
        script.asked.push((suggested.to_owned(), kind));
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
        assert_eq!(
            picker.pick("um", SaveKind::Image(ImageFormat::Png)),
            Some(PathBuf::from("um.png"))
        );
        assert_eq!(picker.pick("dois", SaveKind::Lorkarium), None);
        assert_eq!(picker.pick("três", SaveKind::Image(ImageFormat::Png)), None);
        let asked = [
            ("um".to_owned(), SaveKind::Image(ImageFormat::Png)),
            ("dois".to_owned(), SaveKind::Lorkarium),
            ("três".to_owned(), SaveKind::Image(ImageFormat::Png)),
        ];
        assert_eq!(picker.asked(), asked);
    }
}
