//! Componentes de interface compartilhados por 2+ telas. Cada um desenha só
//! com as classes do `app/assets/theme.css`; o texto chega pronto do i18n.

mod icon;
mod icon_button;
mod panel_section;

pub use icon::{Icon, IconName, IconProps};
pub use icon_button::{IconButton, IconButtonProps, IconButtonSize};
pub use panel_section::{PanelSection, PanelSectionProps};
