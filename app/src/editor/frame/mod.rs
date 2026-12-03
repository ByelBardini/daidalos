//! A moldura do editor (design system, "Moldura do editor"): barra de título,
//! barra de ferramentas, painéis da direita e rodapé. A grade que junta as
//! partes com o viewport mora na tela (`routes::editor`).

mod side_panels;
mod status_bar;
mod title_bar;
mod tool_bar;

pub use side_panels::{SidePanels, SidePanelsProps};
pub use status_bar::{StatusBar, StatusBarProps};
pub use title_bar::{TitleBar, TitleBarAccount, TitleCrumb};
pub use tool_bar::{ToolBar, ToolBarProps};
