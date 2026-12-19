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
    /// Ferramenta Luz (Lucide `lightbulb`).
    Light,
    /// Ferramenta Área de luz (traço da marca).
    AreaLight,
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
    /// Aviso de erro (Lucide `circle-alert`).
    CircleAlert,
    /// Aviso neutro (Lucide `info`).
    Info,
    /// Pasta da biblioteca (Lucide `folder`).
    Folder,
    /// A biblioteca inteira (Lucide `map`).
    Library,
    /// Buscar (Lucide `search`).
    Search,
    /// Menu de ações de um item (Lucide `ellipsis`).
    MoreHorizontal,
    /// Lixeira (Lucide `trash`).
    Trash,
    /// Tag (Lucide `tag`).
    Tag,
    /// Pasta fechada na árvore (Lucide `chevron-right`).
    ChevronRight,
    /// Pasta aberta na árvore (Lucide `chevron-down`).
    ChevronDown,
    /// Restaurar da lixeira (Lucide `rotate-ccw`).
    Restore,
    /// Marcado (Lucide `check`).
    Check,
    /// Fechar ou limpar (Lucide `x`).
    Close,
    /// Ferramenta Mão (Lucide `hand`).
    Hand,
    /// Ferramenta Retângulo (Lucide `rectangle-horizontal`).
    Rectangle,
    /// Ferramenta Elipse (Lucide `circle` achatado em arcos).
    Ellipse,
    /// Ferramenta Polígono (Lucide `pentagon`).
    Polygon,
    /// Camada travada (Lucide `lock`).
    Lock,
    /// Camada destravada (Lucide `lock-open`).
    Unlock,
    /// Alça para arrastar uma linha (Lucide `grip-vertical`).
    Grip,
    /// Afastar o zoom (Lucide `minus`).
    Minus,
    /// Enquadrar tudo (Lucide `scan`).
    Fit,
    /// Ir para a origem (Lucide `locate`).
    Origin,
    /// Espelhar na horizontal (Lucide `flip-horizontal`).
    FlipHorizontal,
    /// Espelhar na vertical (Lucide `flip-vertical`).
    FlipVertical,
    /// Duplicar (Lucide `copy`).
    Copy,
    /// Trazer para frente (Lucide `bring-to-front`).
    ToFront,
    /// Enviar para trás (Lucide `send-to-back`).
    ToBack,
    /// O grid do mapa, no rodapé (Lucide `grid-3x3`).
    GridLines,
}

impl IconName {
    /// Todos os ícones, na ordem da barra de ferramentas e depois os de ação.
    pub const ALL: [Self; 46] = [
        Self::Select,
        Self::PaintCell,
        Self::TextureBrush,
        Self::Fill,
        Self::Eraser,
        Self::Wall,
        Self::Door,
        Self::Object,
        Self::Scatter,
        Self::Light,
        Self::AreaLight,
        Self::Note,
        Self::Undo,
        Self::Redo,
        Self::Plus,
        Self::Eye,
        Self::EyeOff,
        Self::CircleAlert,
        Self::Info,
        Self::Folder,
        Self::Library,
        Self::Search,
        Self::MoreHorizontal,
        Self::Trash,
        Self::Tag,
        Self::ChevronRight,
        Self::ChevronDown,
        Self::Restore,
        Self::Check,
        Self::Close,
        Self::Hand,
        Self::Rectangle,
        Self::Ellipse,
        Self::Polygon,
        Self::Lock,
        Self::Unlock,
        Self::Grip,
        Self::Minus,
        Self::Fit,
        Self::Origin,
        Self::FlipHorizontal,
        Self::FlipVertical,
        Self::Copy,
        Self::ToFront,
        Self::ToBack,
        Self::GridLines,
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
            Self::Light => LIGHT,
            Self::AreaLight => AREA_LIGHT,
            Self::Note => NOTE,
            Self::Undo => UNDO,
            Self::Redo => REDO,
            Self::Plus => PLUS,
            Self::Eye => EYE,
            Self::EyeOff => EYE_OFF,
            Self::CircleAlert => CIRCLE_ALERT,
            Self::Info => INFO,
            Self::Folder => FOLDER,
            Self::Library => LIBRARY,
            Self::Search => SEARCH,
            Self::MoreHorizontal => MORE_HORIZONTAL,
            Self::Trash => TRASH,
            Self::Tag => TAG,
            Self::ChevronRight => CHEVRON_RIGHT,
            Self::ChevronDown => CHEVRON_DOWN,
            Self::Restore => RESTORE,
            Self::Check => CHECK,
            Self::Close => CLOSE,
            Self::Hand => HAND,
            Self::Rectangle => RECTANGLE,
            Self::Ellipse => ELLIPSE,
            Self::Polygon => POLYGON,
            Self::Lock => LOCK,
            Self::Unlock => UNLOCK,
            Self::Grip => GRIP,
            Self::Minus => MINUS,
            Self::Fit => FIT,
            Self::Origin => ORIGIN,
            Self::FlipHorizontal => FLIP_HORIZONTAL,
            Self::FlipVertical => FLIP_VERTICAL,
            Self::Copy => COPY,
            Self::ToFront => TO_FRONT,
            Self::ToBack => TO_BACK,
            Self::GridLines => GRID_LINES,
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
const LIGHT: &[IconStroke] = &[
    outline(
        "M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5",
    ),
    outline("M9 18h6M10 22h4"),
];
const AREA_LIGHT: &[IconStroke] = &[
    outline("M5 3a2 2 0 0 0-2 2M19 3a2 2 0 0 1 2 2M21 19a2 2 0 0 1-2 2M5 21a2 2 0 0 1-2-2"),
    outline("M10 3h4M10 21h4M3 10v4M21 10v4"),
    outline("M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8Z"),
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
const CIRCLE_ALERT: &[IconStroke] = &[
    outline("M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0Z"),
    outline("M12 8v4M12 16h.01"),
];
const INFO: &[IconStroke] = &[
    outline("M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0Z"),
    outline("M12 16v-4M12 8h.01"),
];
const FOLDER: &[IconStroke] = &[outline(
    "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
)];
const LIBRARY: &[IconStroke] = &[
    outline(
        "M14.1 5.55a2 2 0 0 0 1.8 0l3.66-1.83A1 1 0 0 1 21 4.62v12.76a1 1 0 0 1-.55.9l-4.56 2.27a2 2 0 0 1-1.78 0l-4.22-2.1a2 2 0 0 0-1.78 0l-3.66 1.82A1 1 0 0 1 3 19.38V6.62a1 1 0 0 1 .55-.9l4.56-2.27a2 2 0 0 1 1.78 0z",
    ),
    outline("M15 5.76v15"),
    outline("M9 3.24v15"),
];
const SEARCH: &[IconStroke] = &[
    outline("M11 3a8 8 0 1 0 0 16a8 8 0 1 0 0-16"),
    outline("m21 21-4.3-4.3"),
];
const MORE_HORIZONTAL: &[IconStroke] = &[
    outline("M5 11.2a.8.8 0 1 0 0 1.6a.8.8 0 1 0 0-1.6"),
    outline("M12 11.2a.8.8 0 1 0 0 1.6a.8.8 0 1 0 0-1.6"),
    outline("M19 11.2a.8.8 0 1 0 0 1.6a.8.8 0 1 0 0-1.6"),
];
const TRASH: &[IconStroke] = &[
    outline("M3 6h18"),
    outline("M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"),
    outline("M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"),
];
const TAG: &[IconStroke] = &[
    outline(
        "M12.59 2.59A2 2 0 0 0 11.17 2H4a2 2 0 0 0-2 2v7.17a2 2 0 0 0 .59 1.42l8.7 8.7a2.43 2.43 0 0 0 3.42 0l6.58-6.58a2.43 2.43 0 0 0 0-3.42z",
    ),
    outline("M7.5 7a.5.5 0 1 0 0 1a.5.5 0 1 0 0-1"),
];
const CHEVRON_RIGHT: &[IconStroke] = &[outline("m9 18 6-6-6-6")];
const CHEVRON_DOWN: &[IconStroke] = &[outline("m6 9 6 6 6-6")];
const RESTORE: &[IconStroke] = &[
    outline("M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"),
    outline("M3 3v5h5"),
];
const CHECK: &[IconStroke] = &[outline("M20 6 9 17l-5-5")];
const CLOSE: &[IconStroke] = &[outline("M18 6 6 18"), outline("m6 6 12 12")];
const HAND: &[IconStroke] = &[
    outline("M18 11V6a2 2 0 0 0-4 0v5"),
    outline("M14 10V4a2 2 0 0 0-4 0v6"),
    outline("M10 10.5V6a2 2 0 0 0-4 0v8"),
    outline(
        "M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
    ),
];
const RECTANGLE: &[IconStroke] = &[outline("M4 6h16v12H4z")];
const ELLIPSE: &[IconStroke] = &[outline(
    "M12 5c4.97 0 9 3.13 9 7s-4.03 7-9 7-9-3.13-9-7 4.03-7 9-7",
)];
const POLYGON: &[IconStroke] = &[outline("M12 3l9 6.5-3.5 11h-11L3 9.5z")];
const LOCK: &[IconStroke] = &[
    outline("M5 11h14v10H5z"),
    outline("M7 11V7a5 5 0 0 1 10 0v4"),
];
const UNLOCK: &[IconStroke] = &[
    outline("M5 11h14v10H5z"),
    outline("M7 11V7a5 5 0 0 1 9.9-1"),
];
// Os pontos do Lucide (`circle` de raio 1) viram traços de 0,01 com ponta redonda.
const GRIP: &[IconStroke] = &[
    outline("M9 5h.01"),
    outline("M9 12h.01"),
    outline("M9 19h.01"),
    outline("M15 5h.01"),
    outline("M15 12h.01"),
    outline("M15 19h.01"),
];
const MINUS: &[IconStroke] = &[outline("M5 12h14")];
const FIT: &[IconStroke] = &[
    outline("M8 3H5a2 2 0 0 0-2 2v3"),
    outline("M21 8V5a2 2 0 0 0-2-2h-3"),
    outline("M3 16v3a2 2 0 0 0 2 2h3"),
    outline("M16 21h3a2 2 0 0 0 2-2v-3"),
];
const ORIGIN: &[IconStroke] = &[
    outline("M12 2v4"),
    outline("M12 18v4"),
    outline("M2 12h4"),
    outline("M18 12h4"),
    outline("M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8"),
];

const FLIP_HORIZONTAL: &[IconStroke] = &[
    outline("M8 3H5a2 2 0 0 0-2 2v14c0 1.1.9 2 2 2h3"),
    outline("M16 3h3a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-3"),
    outline("M12 20v2M12 14v2M12 8v2M12 2v2"),
];
const FLIP_VERTICAL: &[IconStroke] = &[
    outline("M21 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v3"),
    outline("M21 16v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-3"),
    outline("M4 12H2M10 12H8M16 12h-2M22 12h-2"),
];
const COPY: &[IconStroke] = &[
    outline("M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2Z"),
    outline("M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"),
];
// O quadrado cheio é o escolhido: por cima (frente) ou vazado por baixo (trás).
const TO_FRONT: &[IconStroke] = &[
    solid("M8 8h8v8H8Z"),
    outline("M4 10a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2"),
    outline("M14 20a2 2 0 0 0 2 2h4a2 2 0 0 0 2-2v-4a2 2 0 0 0-2-2"),
];
const TO_BACK: &[IconStroke] = &[
    outline("M3 3h8v8H3Z"),
    outline("M13 13h8v8h-8Z"),
    outline("M7 14v1a2 2 0 0 0 2 2h1M14 7h1a2 2 0 0 1 2 2v1"),
];
const GRID_LINES: &[IconStroke] = &[
    outline("M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z"),
    outline("M3 9h18M3 15h18M9 3v18M15 3v18"),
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
mod tests;
