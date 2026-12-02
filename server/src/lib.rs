//! Servidor do Daidalos: a API HTTP (Axum) sobre Postgres e S3 que guarda os
//! usuários, os mapas e os assets de cada um.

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
