//! Um módulo por área da API; cada um com rota expõe `router()` e é registrado em `crate::app`.
//! Os que o binário e os testes de integração usam por fora (`sessions` e `users`) são públicos.

pub(crate) mod health;
pub mod sessions;
pub mod users;
