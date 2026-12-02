//! As ferramentas do editor (spec §5): ícone, atalho de teclado e as chaves
//! Fluent do nome e da dica do rodapé. Nesta base a ferramenta só muda o
//! destaque; a ação no viewport chega com o documento do mapa.

use dioxus::prelude::{Key, Modifiers};

use crate::components::IconName;

/// Ferramenta ativa do editor, na ordem da barra de ferramentas.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::tool::EditorTool;
///
/// assert_eq!(EditorTool::default(), EditorTool::Select);
/// assert_eq!(EditorTool::from_shortcut('w'), Some(EditorTool::Wall));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EditorTool {
    /// Selecionar (`V`).
    #[default]
    Select,
    /// Pintar célula (sem atalho).
    PaintCell,
    /// Pincel de textura (`B`).
    TextureBrush,
    /// Preenchimento (`G`).
    Fill,
    /// Borracha (`E`).
    Eraser,
    /// Parede (`W`).
    Wall,
    /// Porta ou janela (`D`).
    Door,
    /// Objeto (`O`).
    Object,
    /// Dispersão (sem atalho).
    Scatter,
    /// Nota do mestre (sem atalho).
    Note,
}

impl EditorTool {
    /// Todas as ferramentas, na ordem da barra.
    pub const ALL: [Self; 10] = [
        Self::Select,
        Self::PaintCell,
        Self::TextureBrush,
        Self::Fill,
        Self::Eraser,
        Self::Wall,
        Self::Door,
        Self::Object,
        Self::Scatter,
        Self::Note,
    ];

    /// A tecla que escolhe a ferramenta, em maiúscula como aparece no tooltip.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::Wall.shortcut(), Some('W'));
    /// assert_eq!(EditorTool::Scatter.shortcut(), None);
    /// ```
    #[must_use]
    pub const fn shortcut(self) -> Option<char> {
        match self {
            Self::Select => Some('V'),
            Self::TextureBrush => Some('B'),
            Self::Fill => Some('G'),
            Self::Eraser => Some('E'),
            Self::Wall => Some('W'),
            Self::Door => Some('D'),
            Self::Object => Some('O'),
            Self::PaintCell | Self::Scatter | Self::Note => None,
        }
    }

    /// O ícone do botão da ferramenta.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::components::IconName;
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::Door.icon(), IconName::Door);
    /// ```
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::Select => IconName::Select,
            Self::PaintCell => IconName::PaintCell,
            Self::TextureBrush => IconName::TextureBrush,
            Self::Fill => IconName::Fill,
            Self::Eraser => IconName::Eraser,
            Self::Wall => IconName::Wall,
            Self::Door => IconName::Door,
            Self::Object => IconName::Object,
            Self::Scatter => IconName::Scatter,
            Self::Note => IconName::Note,
        }
    }

    /// A chave Fluent do nome (`editor-tool-wall` → "Parede").
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::PaintCell.name_key(), "editor-tool-paint-cell");
    /// ```
    #[must_use]
    pub const fn name_key(self) -> &'static str {
        match self {
            Self::Select => "editor-tool-select",
            Self::PaintCell => "editor-tool-paint-cell",
            Self::TextureBrush => "editor-tool-texture-brush",
            Self::Fill => "editor-tool-fill",
            Self::Eraser => "editor-tool-eraser",
            Self::Wall => "editor-tool-wall",
            Self::Door => "editor-tool-door",
            Self::Object => "editor-tool-object",
            Self::Scatter => "editor-tool-scatter",
            Self::Note => "editor-tool-note",
        }
    }

    /// A chave Fluent da dica do rodapé (`editor-tool-wall-hint`).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::Wall.hint_key(), "editor-tool-wall-hint");
    /// ```
    #[must_use]
    pub const fn hint_key(self) -> &'static str {
        match self {
            Self::Select => "editor-tool-select-hint",
            Self::PaintCell => "editor-tool-paint-cell-hint",
            Self::TextureBrush => "editor-tool-texture-brush-hint",
            Self::Fill => "editor-tool-fill-hint",
            Self::Eraser => "editor-tool-eraser-hint",
            Self::Wall => "editor-tool-wall-hint",
            Self::Door => "editor-tool-door-hint",
            Self::Object => "editor-tool-object-hint",
            Self::Scatter => "editor-tool-scatter-hint",
            Self::Note => "editor-tool-note-hint",
        }
    }

    /// Se a ferramenta abre um grupo novo na barra (separador antes dela):
    /// pintura | paredes e aberturas | objetos e notas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert!(EditorTool::Wall.starts_group());
    /// assert!(!EditorTool::Select.starts_group());
    /// ```
    #[must_use]
    pub const fn starts_group(self) -> bool {
        matches!(self, Self::Wall | Self::Object)
    }

    /// A ferramenta de uma tecla, sem diferença de maiúscula.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::from_shortcut('V'), Some(EditorTool::Select));
    /// assert_eq!(EditorTool::from_shortcut('x'), None);
    /// ```
    #[must_use]
    pub fn from_shortcut(key: char) -> Option<Self> {
        let pressed = key.to_ascii_uppercase();
        Self::ALL
            .into_iter()
            .find(|tool| tool.shortcut() == Some(pressed))
    }

    /// A ferramenta de um `keydown`. Com Ctrl, Alt ou Meta a tecla é de outro
    /// atalho (Ctrl+Z desfaz), então não troca a ferramenta; Shift não conta.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    /// use dioxus::prelude::{Key, Modifiers};
    ///
    /// let wall = Key::Character("w".to_owned());
    /// assert_eq!(EditorTool::from_key_press(&wall, Modifiers::empty()), Some(EditorTool::Wall));
    /// assert_eq!(EditorTool::from_key_press(&wall, Modifiers::CONTROL), None);
    /// ```
    #[must_use]
    pub fn from_key_press(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let command = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
        if modifiers.intersects(command) {
            return None;
        }
        let Key::Character(text) = key else {
            return None;
        };
        let mut chars = text.chars();
        let (Some(single), None) = (chars.next(), chars.next()) else {
            return None;
        };
        Self::from_shortcut(single)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    fn character(text: &str) -> Key {
        Key::Character(text.to_owned())
    }

    #[test]
    fn shortcut_is_case_insensitive() {
        assert_eq!(EditorTool::from_shortcut('w'), Some(EditorTool::Wall));
        assert_eq!(EditorTool::from_shortcut('W'), Some(EditorTool::Wall));
        assert_eq!(EditorTool::from_shortcut('v'), Some(EditorTool::Select));
    }

    #[test]
    fn every_shortcut_of_the_spec_picks_its_tool() {
        let expected = [
            ('b', EditorTool::TextureBrush),
            ('g', EditorTool::Fill),
            ('e', EditorTool::Eraser),
            ('d', EditorTool::Door),
            ('o', EditorTool::Object),
        ];
        for (key, tool) in expected {
            assert_eq!(EditorTool::from_shortcut(key), Some(tool), "key {key}");
        }
    }

    #[test]
    fn unknown_key_picks_nothing() {
        assert_eq!(EditorTool::from_shortcut('x'), None);
        assert_eq!(EditorTool::from_shortcut(' '), None);
    }

    #[test]
    fn select_is_the_default() {
        assert_eq!(EditorTool::default(), EditorTool::Select);
    }

    #[test]
    fn ctrl_alt_or_meta_keep_the_tool() {
        for modifier in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::META] {
            assert_eq!(
                EditorTool::from_key_press(&character("w"), modifier),
                None,
                "{modifier:?}"
            );
        }
    }

    #[test]
    fn shift_still_picks_the_tool() {
        let picked = EditorTool::from_key_press(&character("W"), Modifiers::SHIFT);
        assert_eq!(picked, Some(EditorTool::Wall));
    }

    #[test]
    fn named_keys_and_long_text_pick_nothing() {
        assert_eq!(
            EditorTool::from_key_press(&Key::Escape, Modifiers::empty()),
            None
        );
        assert_eq!(
            EditorTool::from_key_press(&character("wv"), Modifiers::empty()),
            None
        );
    }

    #[test]
    fn shortcuts_are_unique() {
        for tool in EditorTool::ALL {
            let Some(key) = tool.shortcut() else { continue };
            assert_eq!(EditorTool::from_shortcut(key), Some(tool), "key {key}");
        }
    }

    #[test]
    fn every_tool_has_name_and_hint_in_fluent() {
        let translator = Translator::pt_br().expect("the embedded pt-BR files load");
        for tool in EditorTool::ALL {
            for key in [tool.name_key(), tool.hint_key()] {
                assert_ne!(translator.tr(key), key, "missing Fluent key {key}");
            }
        }
    }
}
