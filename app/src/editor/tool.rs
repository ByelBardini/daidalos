//! As ferramentas do editor (spec §5): ícone, atalho de teclado e as chaves
//! Fluent do nome e da dica do rodapé. A barra só mostra o que funciona: as
//! outras ferramentas da spec voltam com os planos delas.

use dioxus::prelude::{Key, Modifiers};

use crate::components::IconName;
use crate::editor::paint_settings::PaintTool;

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
    /// Pincel (`B`): pinta o chão à mão livre.
    Brush,
    /// Pintar célula (`C`): pinta quadrados do grid.
    PaintCell,
    /// Borracha (`E`): apaga a pintura e as formas do chão.
    Eraser,
    /// Retângulo (`R`).
    Rectangle,
    /// Elipse (`L`; o `E` é da borracha).
    Ellipse,
    /// Polígono (`P`).
    Polygon,
    /// Parede (`W`): só na camada de Paredes.
    Wall,
    /// Porta/Janela (`D`): encaixa uma abertura numa parede da camada de Paredes.
    OpeningTool,
    /// Objeto (`O`): coloca o escolhido no painel, na camada de Objetos.
    ObjectTool,
    /// Dispersão (`S`): espalha os marcados no painel, na camada de Objetos.
    Scatter,
    /// Luz (`I`): põe pontos de luz na camada de Iluminação.
    Light,
    /// Área de luz (`A`): desenha áreas claras ou escuras na camada de
    /// Iluminação.
    AreaLight,
}

impl EditorTool {
    /// Todas as ferramentas, na ordem da barra.
    pub const ALL: [Self; 14] = [
        Self::Select,
        Self::Hand,
        Self::Brush,
        Self::PaintCell,
        Self::Eraser,
        Self::Rectangle,
        Self::Ellipse,
        Self::Polygon,
        Self::Wall,
        Self::OpeningTool,
        Self::ObjectTool,
        Self::Scatter,
        Self::Light,
        Self::AreaLight,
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
            Self::Brush => Some('B'),
            Self::PaintCell => Some('C'),
            Self::Eraser => Some('E'),
            Self::Rectangle => Some('R'),
            Self::Ellipse => Some('L'),
            Self::Polygon => Some('P'),
            Self::Wall => Some('W'),
            Self::OpeningTool => Some('D'),
            Self::ObjectTool => Some('O'),
            Self::Scatter => Some('S'),
            Self::Light => Some('I'),
            Self::AreaLight => Some('A'),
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
            Self::Brush => IconName::TextureBrush,
            Self::PaintCell => IconName::PaintCell,
            Self::Eraser => IconName::Eraser,
            Self::Rectangle => IconName::Rectangle,
            Self::Ellipse => IconName::Ellipse,
            Self::Polygon => IconName::Polygon,
            Self::Wall => IconName::Wall,
            Self::OpeningTool => IconName::Door,
            Self::ObjectTool => IconName::Object,
            Self::Scatter => IconName::Scatter,
            Self::Light => IconName::Light,
            Self::AreaLight => IconName::AreaLight,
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
            Self::Brush => "editor-tool-brush",
            Self::PaintCell => "editor-tool-cell",
            Self::Eraser => "editor-tool-eraser",
            Self::Rectangle => "editor-tool-rectangle",
            Self::Ellipse => "editor-tool-ellipse",
            Self::Polygon => "editor-tool-polygon",
            Self::Wall => "editor-tool-wall",
            Self::OpeningTool => "editor-tool-opening",
            Self::ObjectTool => "editor-tool-object",
            Self::Scatter => "editor-tool-scatter",
            Self::Light => "editor-tool-light",
            Self::AreaLight => "editor-tool-area-light",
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
            Self::Brush => "editor-tool-brush-hint",
            Self::PaintCell => "editor-tool-cell-hint",
            Self::Eraser => "editor-tool-eraser-hint",
            Self::Rectangle => "editor-tool-rectangle-hint",
            Self::Ellipse => "editor-tool-ellipse-hint",
            Self::Polygon => "editor-tool-polygon-hint",
            Self::Wall => "editor-tool-wall-hint",
            Self::OpeningTool => "editor-tool-opening-hint",
            Self::ObjectTool => "editor-tool-object-hint",
            Self::Scatter => "editor-tool-scatter-hint",
            Self::Light => "editor-tool-light-hint",
            Self::AreaLight => "editor-tool-area-light-hint",
        }
    }

    /// Se a ferramenta abre um grupo novo na barra (separador antes dela):
    /// navegação | pintura | formas | paredes | objetos | iluminação.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert!(EditorTool::Rectangle.starts_group());
    /// assert!(EditorTool::Wall.starts_group());
    /// assert!(!EditorTool::Ellipse.starts_group());
    /// ```
    #[must_use]
    pub const fn starts_group(self) -> bool {
        matches!(
            self,
            Self::Brush | Self::Rectangle | Self::Wall | Self::ObjectTool | Self::Light
        )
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

    /// Se a ferramenta age na camada de Paredes (a barra as desabilita nas
    /// outras camadas).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert!(EditorTool::Wall.is_wall_tool() && EditorTool::OpeningTool.is_wall_tool());
    /// assert!(!EditorTool::Polygon.is_wall_tool());
    /// ```
    #[must_use]
    pub const fn is_wall_tool(self) -> bool {
        matches!(self, Self::Wall | Self::OpeningTool)
    }

    /// Os valores de pintura que a ferramenta usa; `None` fora do Pincel, da
    /// Célula e da Borracha.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::paint_settings::PaintTool;
    /// use daidalos_app::editor::tool::EditorTool;
    ///
    /// assert_eq!(EditorTool::PaintCell.paint_tool(), Some(PaintTool::Cell));
    /// assert_eq!(EditorTool::Polygon.paint_tool(), None);
    /// ```
    #[must_use]
    pub const fn paint_tool(self) -> Option<PaintTool> {
        match self {
            Self::Brush => Some(PaintTool::Brush),
            Self::PaintCell => Some(PaintTool::Cell),
            Self::Eraser => Some(PaintTool::Eraser),
            _ => None,
        }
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
    fn bar_has_the_fourteen_working_tools_in_order() {
        let expected = [
            EditorTool::Select,
            EditorTool::Hand,
            EditorTool::Brush,
            EditorTool::PaintCell,
            EditorTool::Eraser,
            EditorTool::Rectangle,
            EditorTool::Ellipse,
            EditorTool::Polygon,
            EditorTool::Wall,
            EditorTool::OpeningTool,
            EditorTool::ObjectTool,
            EditorTool::Scatter,
            EditorTool::Light,
            EditorTool::AreaLight,
        ];
        assert_eq!(EditorTool::ALL.as_slice(), expected);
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
            ('b', EditorTool::Brush),
            ('c', EditorTool::PaintCell),
            ('e', EditorTool::Eraser),
            ('r', EditorTool::Rectangle),
            ('l', EditorTool::Ellipse),
            ('p', EditorTool::Polygon),
            ('w', EditorTool::Wall),
            ('d', EditorTool::OpeningTool),
            ('o', EditorTool::ObjectTool),
            ('s', EditorTool::Scatter),
            ('i', EditorTool::Light),
            ('a', EditorTool::AreaLight),
        ];
        for (key, tool) in expected {
            assert_eq!(EditorTool::from_shortcut(key), Some(tool), "key {key}");
        }
    }

    #[test]
    fn shortcuts_of_tools_that_left_pick_nothing() {
        for key in ['g', 'f', 'n', 'x', ' '] {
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
    fn painting_shapes_walls_objects_and_light_start_a_group() {
        let starters: Vec<EditorTool> = EditorTool::ALL
            .into_iter()
            .filter(|tool| tool.starts_group())
            .collect();
        let expected = [
            EditorTool::Brush,
            EditorTool::Rectangle,
            EditorTool::Wall,
            EditorTool::ObjectTool,
            EditorTool::Light,
        ];
        assert_eq!(starters, expected);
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
    fn the_wall_tools_are_not_shapes_and_have_their_icons() {
        let walls: Vec<EditorTool> = EditorTool::ALL
            .into_iter()
            .filter(|tool| tool.is_wall_tool())
            .collect();
        assert_eq!(walls, [EditorTool::Wall, EditorTool::OpeningTool]);
        assert!(walls.iter().all(|tool| !tool.is_shape()));
        assert_eq!(EditorTool::Wall.icon(), IconName::Wall);
        assert_eq!(EditorTool::OpeningTool.icon(), IconName::Door);
        assert_eq!(EditorTool::Wall.name_key(), "editor-tool-wall");
        assert_eq!(EditorTool::OpeningTool.name_key(), "editor-tool-opening");
    }

    #[test]
    fn only_brush_cell_and_eraser_have_paint_values() {
        let painting: Vec<(EditorTool, PaintTool)> = EditorTool::ALL
            .into_iter()
            .filter_map(|tool| tool.paint_tool().map(|paint| (tool, paint)))
            .collect();
        let expected = [
            (EditorTool::Brush, PaintTool::Brush),
            (EditorTool::PaintCell, PaintTool::Cell),
            (EditorTool::Eraser, PaintTool::Eraser),
        ];
        assert_eq!(painting, expected);
        assert_eq!(EditorTool::Brush.icon(), IconName::TextureBrush);
        assert_eq!(EditorTool::PaintCell.icon(), IconName::PaintCell);
        assert_eq!(EditorTool::Eraser.icon(), IconName::Eraser);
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
