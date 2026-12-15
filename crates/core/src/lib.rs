//! Núcleo do Daidalos: o modelo do documento do mapa, a geometria do grid, os
//! comandos de edição, o render e a exportação.
//!
//! Rust puro e determinístico: sem runtime assíncrono, sem sistema de arquivos,
//! sem rede, sem relógio e sem sorteio global. Tempo, ids e sementes chegam por
//! parâmetro, então a mesma entrada dá sempre a mesma saída no app e no servidor.

pub mod commands;
pub mod document;
pub mod export;
pub mod geometry;
pub mod library;
pub mod lighting;
pub mod render;
pub mod texture;
