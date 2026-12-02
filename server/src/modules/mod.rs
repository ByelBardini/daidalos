//! Um módulo por área da API; cada um com rota expõe `router()` e é registrado em `crate::app`.
//! Os que os testes de integração usam por fora (os repositórios de `users` e `sessions`) são públicos.

pub(crate) mod health;
pub mod sessions;
pub mod users;
