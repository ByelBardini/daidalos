//! Servidor do Daidalos: a API HTTP (Axum) sobre Postgres e S3 que guarda os
//! usuários, os mapas e os assets de cada um.

pub mod app;
pub mod config;
pub mod database;
mod modules;
