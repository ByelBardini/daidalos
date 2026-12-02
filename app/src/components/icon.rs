//! Ícones de interface em SVG inline. Lucide (ISC/MIT, ver `app/assets/CREDITS.md`)
//! onde ele tem o desenho; parede, porta/janela, dispersão, pintar célula e
//! pincel de textura no traço da marca (retas e facetas, junção redonda, viewBox 24).

use dioxus::prelude::*;

/// Um traço do ícone: o `d` do `<path>` e se ele é preenchido em vez de contornado.
struct IconStroke {
    path: &'static str,
    filled: bool,
}

const fn outline(path: &'static str) -> IconStroke {
    IconStroke {
        path,
        filled: false,
    }
}

const fn solid(path: &'static str) -> IconStroke {
    IconStroke { path, filled: true }
}

/// Os ícones que existem. O desenho de cada um mora em [`IconName::strokes`].
///
/// # Examples
///
/// ```
/// use daidalos_app::components::IconName;
///
/// assert!(IconName::ALL.contains(&IconName::Wall));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconName {
    /// Ferramenta Selecionar (Lucide `mouse-pointer-2`).
    Select,
    /// Ferramenta Pintar célula (traço da marca).
    PaintCell,
    /// Ferramenta Pincel de textura (traço da marca).
    TextureBrush,
    /// Ferramenta Preenchimento (Lucide `paint-bucket`).
    Fill,
    /// Ferramenta Borracha (Lucide `eraser`).
    Eraser,
    /// Ferramenta Parede (traço da marca).
    Wall,
    /// Ferramenta Porta ou janela (traço da marca).
    Door,
    /// Ferramenta Objeto (Lucide `box`).
    Object,
    /// Ferramenta Dispersão (traço da marca).
    Scatter,
    /// Ferramenta Nota do mestre (Lucide `sticky-note`).
    Note,
    /// Desfazer (Lucide `undo-2`).
    Undo,
    /// Refazer (Lucide `redo-2`).
    Redo,
    /// Acrescentar (Lucide `plus`, herdado do Feather).
    Plus,
    /// Mostrar senha (Lucide `eye`).
    Eye,
    /// Ocultar senha (Lucide `eye-off`).
    EyeOff,
    /// Sair da sessão (Lucide `log-out`).
    LogOut,
    /// Aviso de erro (Lucide `circle-alert`).
    CircleAlert,
    /// Aviso neutro (Lucide `info`).
    Info,
}

impl IconName {
    /// Todos os ícones, na ordem da barra de ferramentas e depois os de ação.
    pub const ALL: [Self; 18] = [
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
        Self::Undo,
        Self::Redo,
        Self::Plus,
        Self::Eye,
        Self::EyeOff,
        Self::LogOut,
        Self::CircleAlert,
        Self::Info,
    ];

    fn strokes(self) -> &'static [IconStroke] {
        match self {
            Self::Select => SELECT,
            Self::PaintCell => PAINT_CELL,
            Self::TextureBrush => TEXTURE_BRUSH,
            Self::Fill => FILL,
            Self::Eraser => ERASER,
            Self::Wall => WALL,
            Self::Door => DOOR,
            Self::Object => OBJECT,
            Self::Scatter => SCATTER,
            Self::Note => NOTE,
            Self::Undo => UNDO,
            Self::Redo => REDO,
            Self::Plus => PLUS,
            Self::Eye => EYE,
            Self::EyeOff => EYE_OFF,
            Self::LogOut => LOG_OUT,
            Self::CircleAlert => CIRCLE_ALERT,
            Self::Info => INFO,
        }
    }
}

const SELECT: &[IconStroke] = &[outline("M4.04 4.95 10.5 21l2.6-7.4L20.5 11Z")];
const PAINT_CELL: &[IconStroke] = &[
    outline("M3 3h18v18H3Z"),
    outline("M3 9h18M3 15h18M9 3v18M15 3v18"),
    solid("M9 9h6v6H9Z"),
];
const TEXTURE_BRUSH: &[IconStroke] = &[
    outline("m14.6 2.6 6.8 6.8-8.5 8.5-6.8-6.8Z"),
    outline("M6.1 11.1 3 21l9.9-3.1"),
];
const FILL: &[IconStroke] = &[
    outline("m19 11-8-8-8.6 8.6a2 2 0 0 0 0 2.8l5.2 5.2a2 2 0 0 0 2.8 0Z"),
    outline("m5 2 5 5M2 13h15M22 20a2 2 0 1 1-4 0c0-1.6 1.7-2.4 2-4 .3 1.6 2 2.4 2 4Z"),
];
const ERASER: &[IconStroke] = &[
    outline("m7 21-4.3-4.3a1 1 0 0 1 0-1.4l10-10a1 1 0 0 1 1.4 0l5.6 5.6a1 1 0 0 1 0 1.4L11 21"),
    outline("M22 21H7M5 11l9 9"),
];
const WALL: &[IconStroke] = &[
    outline("M4 19V7l8-3 8 3v12"),
    outline("M4 19h16"),
    solid("M2.8 7a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0Z"),
    solid("M10.8 4a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0Z"),
    solid("M18.8 7a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0Z"),
];
const DOOR: &[IconStroke] = &[
    outline("M2 18h6M16 18h6"),
    outline("M8 18V7l8 3v8"),
    outline("M8 18h8"),
];
const OBJECT: &[IconStroke] = &[
    outline("M21 8 12 3 3 8v8l9 5 9-5Z"),
    outline("M3 8l9 5 9-5M12 13v8"),
];
const SCATTER: &[IconStroke] = &[
    outline("M5 6l2 2-2 2-2-2Z"),
    outline("M15 4l2 2-2 2-2-2Z"),
    outline("M11 12l2 2-2 2-2-2Z"),
    outline("M18 14l2 2-2 2-2-2Z"),
    outline("M6 17l2 2-2 2-2-2Z"),
];
const NOTE: &[IconStroke] = &[
    outline("M15.5 3H5a2 2 0 0 0-2 2v14c0 1.1.9 2 2 2h14a2 2 0 0 0 2-2V8.5Z"),
    outline("M15 3v6h6"),
];
const UNDO: &[IconStroke] = &[
    outline("M9 14 4 9l5-5"),
    outline("M4 9h10.5a5.5 5.5 0 0 1 0 11H11"),
];
const REDO: &[IconStroke] = &[
    outline("m15 14 5-5-5-5"),
    outline("M20 9H9.5a5.5 5.5 0 0 0 0 11H13"),
];
const PLUS: &[IconStroke] = &[outline("M5 12h14M12 5v14")];
// Os círculos do Lucide viram `path` (dois arcos): o `Icon` só desenha `path`.
const EYE: &[IconStroke] = &[
    outline(
        "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0",
    ),
    outline("M9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0Z"),
];
const EYE_OFF: &[IconStroke] = &[
    outline(
        "M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49",
    ),
    outline("M14.084 14.158a3 3 0 0 1-4.242-4.242"),
    outline(
        "M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143",
    ),
    outline("m2 2 20 20"),
];
const LOG_OUT: &[IconStroke] = &[
    outline("m16 17 5-5-5-5"),
    outline("M21 12H9"),
    outline("M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"),
];
const CIRCLE_ALERT: &[IconStroke] = &[
    outline("M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0Z"),
    outline("M12 8v4M12 16h.01"),
];
const INFO: &[IconStroke] = &[
    outline("M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0Z"),
    outline("M12 16v-4M12 8h.01"),
];

/// Ícone de interface: traço em `currentColor`, escondido do leitor de tela
/// (quem dá o nome é o botão em volta). O tamanho vem do CSS de quem o usa
/// (16 px em painel, 20 px na barra de ferramentas).
///
/// # Examples
///
/// ```
/// use daidalos_app::components::{Icon, IconName};
/// use dioxus::prelude::*;
///
/// fn undo_icon() -> Element {
///     rsx! { Icon { name: IconName::Undo } }
/// }
/// # let mut dom = VirtualDom::new(undo_icon);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("aria-hidden=\"true\""));
/// ```
#[component]
pub fn Icon(name: IconName) -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.75",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            "focusable": "false",
            for stroke in name.strokes() {
                path {
                    d: stroke.path,
                    fill: if stroke.filled { "currentColor" } else { "none" },
                    stroke: if stroke.filled { "none" } else { "currentColor" },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_icon(name: IconName) -> String {
        let mut dom = VirtualDom::new_with_props(Icon, IconProps { name });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn svg_uses_current_color_and_is_hidden_from_screen_readers() {
        let html = render_icon(IconName::Undo);
        assert!(html.starts_with("<svg"), "{html}");
        assert!(html.contains("stroke=\"currentColor\""), "{html}");
        assert!(html.contains("aria-hidden=\"true\""), "{html}");
        assert!(html.contains("viewBox=\"0 0 24 24\""), "{html}");
    }

    #[test]
    fn every_icon_draws_its_paths() {
        for name in IconName::ALL {
            let html = render_icon(name);
            let paths = html.matches("<path").count();
            assert_eq!(paths, name.strokes().len(), "{name:?}: {html}");
        }
    }

    #[test]
    fn auth_icons_are_listed_and_hidden_from_screen_readers() {
        let auth_icons = [
            IconName::Eye,
            IconName::EyeOff,
            IconName::LogOut,
            IconName::CircleAlert,
            IconName::Info,
        ];
        for name in auth_icons {
            assert!(IconName::ALL.contains(&name), "{name:?} missing from ALL");
            let html = render_icon(name);
            assert!(html.starts_with("<svg"), "{name:?}: {html}");
            assert!(html.contains("aria-hidden=\"true\""), "{name:?}: {html}");
        }
    }

    #[test]
    fn filled_stroke_is_painted_not_outlined() {
        let html = render_icon(IconName::PaintCell);
        assert!(
            html.contains("d=\"M9 9h6v6H9Z\" fill=\"currentColor\" stroke=\"none\""),
            "{html}"
        );
    }
}
