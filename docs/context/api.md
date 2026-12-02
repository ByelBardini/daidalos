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
| `auth.rs` | `LoginRequest { username, password, remember }` (campos privados, leitura por `username()`, `password()`, `remember()`); `LoginRequestError::{EmptyUsername, UsernameTooLong { length }, EmptyPassword, PasswordTooLong { length }}`; `UserRole::{Admin, User}`; `SessionUser { id: String, username, role }`; `LoginResponse { token, user }`; `MeResponse { user }`; `AuthErrorCode::{InvalidBody, InvalidCredentials, Unauthenticated, RateLimited, Unexpected}`; `AuthErrorBody { code }` | `POST /auth/login`, `POST /auth/logout`, `GET /me` |

- `HealthResponse::from_database(DatabaseStatus)` deriva o `status`: `ok` só quando o banco responde. Forma: `{"status":"ok","database":"ok"}` ou `{"status":"degraded","database":"unavailable"}`.

- `LoginRequest::new(username, password, remember)` é o único caminho: o JSON entra por `#[serde(try_from = "RawLoginRequest")]` e passa pela mesma validação. `username` perde o espaço das pontas e fica com 1..=64 caracteres; `password` tem 1..=256 caracteres, sem trim (espaço é parte da senha). Tamanho conta `char`, não byte.
- `LoginRequestError` cita o tamanho recebido e a faixa (`"password must have 1..=256 characters, got 257"`), nunca a senha. `Display`/`Error` à mão: o crate não tem `thiserror`.
- Segredo fora do `Debug`: `LoginRequest` mostra `password: "***"` e `LoginResponse` mostra `token: "***"`. O `Serialize` manda os dois normalmente (o app envia a senha; o server devolve o token).
- `SessionUser.id` é texto (o crate não depende de `uuid`). `UserRole` serializa em minúsculas (`"admin"`); `AuthErrorCode` em `SCREAMING_SNAKE_CASE` (`{"code":"RATE_LIMITED"}`). Todo erro do auth tem esse corpo só: sem mensagem livre nem tempo de espera.
