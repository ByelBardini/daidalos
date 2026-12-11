//! Servidor do Daidalos: a API HTTP (Axum) sobre Postgres com as contas e o
//! login, base de uma futura biblioteca compartilhada.

pub mod app;
pub mod auth;
pub mod cli;
pub mod config;
pub mod database;
pub mod infrastructure;
pub mod modules;
pub mod ports;
#[cfg(test)]
mod test_support;
