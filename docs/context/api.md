# api

`daidalos-api` (`crates/api`): a forma de cada request e response que atravessa a rede entre o app e o servidor. Depende só de `serde` e `daidalos-core`.

## Regras

- Um arquivo por área em `crates/api/src/<área>.rs`, registrado como `pub mod <área>;` no `lib.rs`.
- Todo struct de request/response leva `#[serde(deny_unknown_fields)]`; valor com regra própria entra por construtor que valida ou `TryFrom` (a recusa cita o valor e a forma esperada).
- Enums de estado serializam em minúsculas (`#[serde(rename_all = "lowercase")]`).
- Sem regra de negócio, SQL ou tipo do Axum aqui. `serde_json` só em `[dev-dependencies]`, para os testes da forma serializada.
- Unit só para o tipo com forma ou validação própria (o JSON exato e a recusa de campo desconhecido).

## Áreas

| Arquivo | Tipos | Rota |
| ------- | ----- | ---- |
| `health.rs` | `HealthResponse { status: HealthStatus, database: DatabaseStatus }`; `HealthStatus::{Ok, Degraded}`; `DatabaseStatus::{Ok, Unavailable}` | `GET /health` |

- `HealthResponse::from_database(DatabaseStatus)` deriva o `status`: `ok` só quando o banco responde. Forma: `{"status":"ok","database":"ok"}` ou `{"status":"degraded","database":"unavailable"}`.
