//! As ferramentas do editor (spec §5): ícone, atalho de teclado e as chaves
//! Fluent do nome e da dica do rodapé. A barra só mostra o que funciona: as
//! outras ferramentas da spec voltam com os planos delas.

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
/// assert_eq!(EditorTool::from_shortcut('l'), Some(EditorTool::Ellipse));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EditorTool {
    /// Selecionar (`V`).
    #[default]
    Select,
    /// Mão (`H`): arrasta a vista com o botão esquerdo.
    Hand,
    /// Retângulo (`R`).
    Rectangle,
    /// Elipse (`L`; o `E` fica para a borracha da spec).
    Ellipse,
    /// Polígono (`P`).
    Polygon,
}

impl EditorTool {
    /// Todas as ferramentas, na ordem da barra.
    pub const ALL: [Self; 5] = [
        Self::Select,
        Self::Hand,
        Self::Rectangle,
        Self::Ellipse,
        Self::Polygon,
    ];

    /// A tecla que escolhe a ferramenta, em maiúscula como aparece no tooltip.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::Polygon.shortcut(), Some('P'));
    /// ```
    #[must_use]
    pub const fn shortcut(self) -> Option<char> {
        match self {
            Self::Select => Some('V'),
            Self::Hand => Some('H'),
            Self::Rectangle => Some('R'),
            Self::Ellipse => Some('L'),
            Self::Polygon => Some('P'),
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
    /// assert_eq!(EditorTool::Hand.icon(), IconName::Hand);
    /// ```
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::Select => IconName::Select,
            Self::Hand => IconName::Hand,
            Self::Rectangle => IconName::Rectangle,
            Self::Ellipse => IconName::Ellipse,
            Self::Polygon => IconName::Polygon,
        }
    }

    /// A chave Fluent do nome (`editor-tool-ellipse` → "Elipse").
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::Rectangle.name_key(), "editor-tool-rectangle");
    /// ```
    #[must_use]
    pub const fn name_key(self) -> &'static str {
        match self {
            Self::Select => "editor-tool-select",
            Self::Hand => "editor-tool-hand",
            Self::Rectangle => "editor-tool-rectangle",
            Self::Ellipse => "editor-tool-ellipse",
            Self::Polygon => "editor-tool-polygon",
        }
    }

    /// A chave Fluent da dica do rodapé (`editor-tool-polygon-hint`).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::Polygon.hint_key(), "editor-tool-polygon-hint");
    /// ```
    #[must_use]
    pub const fn hint_key(self) -> &'static str {
        match self {
            Self::Select => "editor-tool-select-hint",
            Self::Hand => "editor-tool-hand-hint",
            Self::Rectangle => "editor-tool-rectangle-hint",
            Self::Ellipse => "editor-tool-ellipse-hint",
            Self::Polygon => "editor-tool-polygon-hint",
        }
    }

    /// Se a ferramenta abre um grupo novo na barra (separador antes dela):
    /// navegação | formas.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert!(EditorTool::Rectangle.starts_group());
    /// assert!(!EditorTool::Ellipse.starts_group());
    /// ```
    #[must_use]
    pub const fn starts_group(self) -> bool {
        matches!(self, Self::Rectangle)
    }

    /// Se a ferramenta desenha uma forma na camada ativa (a barra as desabilita
    /// quando não há camada onde desenhar).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert!(EditorTool::Polygon.is_shape());
    /// assert!(!EditorTool::Hand.is_shape());
    /// ```
    #[must_use]
    pub const fn is_shape(self) -> bool {
        matches!(self, Self::Rectangle | Self::Ellipse | Self::Polygon)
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
    /// let rectangle = Key::Character("r".to_owned());
    /// assert_eq!(EditorTool::from_key_press(&rectangle, Modifiers::empty()), Some(EditorTool::Rectangle));
    /// assert_eq!(EditorTool::from_key_press(&rectangle, Modifiers::CONTROL), None);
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
    fn bar_has_the_five_working_tools_in_order() {
        let expected = [
            EditorTool::Select,
            EditorTool::Hand,
            EditorTool::Rectangle,
            EditorTool::Ellipse,
            EditorTool::Polygon,
        ];
        assert_eq!(EditorTool::ALL, expected);
    }

    #[test]
    fn shortcut_is_case_insensitive() {
        assert_eq!(EditorTool::from_shortcut('l'), Some(EditorTool::Ellipse));
        assert_eq!(EditorTool::from_shortcut('L'), Some(EditorTool::Ellipse));
        assert_eq!(EditorTool::from_shortcut('v'), Some(EditorTool::Select));
    }

    #[test]
    fn every_shortcut_picks_its_tool() {
        let expected = [
            ('v', EditorTool::Select),
            ('h', EditorTool::Hand),
            ('r', EditorTool::Rectangle),
            ('l', EditorTool::Ellipse),
            ('p', EditorTool::Polygon),
        ];
        for (key, tool) in expected {
            assert_eq!(EditorTool::from_shortcut(key), Some(tool), "key {key}");
        }
    }

    #[test]
    fn shortcuts_of_tools_that_left_pick_nothing() {
        for key in ['b', 'g', 'e', 'w', 'd', 'o', 'x', ' '] {
            assert_eq!(EditorTool::from_shortcut(key), None, "key {key:?}");
        }
    }

    #[test]
    fn select_is_the_default() {
        assert_eq!(EditorTool::default(), EditorTool::Select);
    }

    #[test]
    fn ctrl_alt_or_meta_keep_the_tool() {
        for modifier in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::META] {
            assert_eq!(
                EditorTool::from_key_press(&character("r"), modifier),
                None,
                "{modifier:?}"
            );
        }
    }

    #[test]
    fn shift_still_picks_the_tool() {
        let picked = EditorTool::from_key_press(&character("R"), Modifiers::SHIFT);
        assert_eq!(picked, Some(EditorTool::Rectangle));
    }

    #[test]
    fn named_keys_and_long_text_pick_nothing() {
        assert_eq!(
            EditorTool::from_key_press(&Key::Escape, Modifiers::empty()),
            None
        );
        assert_eq!(
            EditorTool::from_key_press(&character("rv"), Modifiers::empty()),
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
    fn only_the_rectangle_starts_a_group() {
        let starters: Vec<EditorTool> = EditorTool::ALL
            .into_iter()
            .filter(|tool| tool.starts_group())
            .collect();
        assert_eq!(starters, [EditorTool::Rectangle]);
    }

    #[test]
    fn the_three_shapes_are_shapes() {
        let shapes: Vec<EditorTool> = EditorTool::ALL
            .into_iter()
            .filter(|tool| tool.is_shape())
            .collect();
        let expected = [
            EditorTool::Rectangle,
            EditorTool::Ellipse,
            EditorTool::Polygon,
        ];
        assert_eq!(shapes, expected);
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
