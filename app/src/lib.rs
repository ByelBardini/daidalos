//! App desktop do Daidalos (Dioxus): a biblioteca de mapas e o editor.
//!
//! A raiz de composição fica no binário (`main.rs`); esta biblioteca expõe as
//! telas e os componentes para o binário e para o `cargo xtask mockup`.

pub mod components;
pub mod editor;
pub mod i18n;
pub mod launch_options;
pub mod mcp;
pub mod routes;
pub mod services;
pub mod state;

#[cfg(test)]
mod test_support;
