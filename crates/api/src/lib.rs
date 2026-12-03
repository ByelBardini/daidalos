//! Tipos da API do Daidalos: a forma de cada request e response que atravessa a
//! rede entre o app e o servidor.
//!
//! Cada tipo recusa campo desconhecido e valida na construção, então um valor
//! inválido não chega ao serviço.

pub mod auth;
pub mod folders;
pub mod health;
pub mod library;
pub mod maps;
pub mod tags;
pub mod trash;
