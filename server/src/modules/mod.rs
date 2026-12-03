//! Um módulo por área da API; cada um com rota expõe `router()` e é registrado em `crate::app`.
//! Os que os testes de integração usam por fora (os repositórios de `users` e `sessions`) são públicos,
//! e os que o `AppState` carrega (`folders`, `maps`, `tags`, `trash`) também.

pub mod folders;
pub(crate) mod health;
pub mod maps;
pub mod sessions;
pub mod tags;
pub mod trash;
pub mod users;
