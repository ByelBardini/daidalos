# Autenticação no server

Contas, sessões e o login (spec §8). Contas nascem pela CLI (`user create`, ver [`../server.md`](../server.md)) ou, a primeira admin, pelo `.env` no boot (`DAIDALOS_ADMIN_USERNAME` + `DAIDALOS_ADMIN_PASSWORD`); não há cadastro pela API. Tabelas em [`esquema.md`](esquema.md).

## Usuários (`server/src/modules/users/`)

Módulo sem `routes.rs`: o login mora no módulo de sessões. Tudo é `pub` (re-exportado em `modules::users`) porque a integração e os outros módulos usam por fora.

### Domínio (`domain.rs`)

| Valor | Regra | Erro (`UsersError`) |
| ----- | ----- | ------------------- |
| `Username::try_from(&str)` | 3..=32 caracteres `[a-z0-9._-]` sem diferença de maiúscula, começando por letra ou dígito; guardado em **minúsculas** (`Mestre` → `mestre`); acento recusado | `InvalidUsername { username, length }` — cita o nome como veio e o tamanho |
| `NewPassword::try_from(String)` | 8..=256 caracteres; `Debug` é `NewPassword(***)`; `expose()` dá o texto ao hash | `InvalidPassword { length }` — nunca cita a senha |

- `User { id: Uuid, username: Username, password_hash: PasswordHash, role: UserRole }` (`UserRole` do `daidalos-api`).
- `role_label(UserRole) -> &'static str` e `parse_role(&str) -> Option<UserRole>`: o texto do banco (`'admin'`, `'user'`), o mesmo do serde da API.

### Repositório (`repository.rs`)

- `trait UserRepository: Send + Sync`, **dyn-compatível** (os métodos devolvem `UserRepositoryFuture<'a, T>` = `Pin<Box<dyn Future<…> + Send + 'a>>`, sem `async-trait`), para caber em `Arc<dyn UserRepository>`:
  - `insert(&User)` — o índice `users_username_lower_key` violado vira `UserRepositoryError::UsernameTaken { username }`.
  - `find_by_username(&str) -> Option<User>` — `WHERE lower(username) = lower($1)` (usa o índice; `MESTRE` acha `mestre`).
- `PgUserRepository::new(PgPool)`. A linha (`UserRow`, `FromRow`) vira `User` por `TryFrom` aqui; papel ou nome fora da regra é `UserRepositoryError::CorruptRow { id, reason }`. Falha do banco é `Database(sqlx::Error)`.
- `UserRepositoryError` mora no `repository.rs` (não no `error.rs`) porque embrulha o `sqlx::Error` e o SQLx só entra nos `repository.rs`.

### Serviço (`service.rs`)

- `UsersService::new(Arc<dyn UserRepository>, Arc<dyn PasswordHasher>, Arc<dyn IdGenerator>)`.
- `create(username: &str, password: String, role) -> Result<User, UsersError>`: valida nome e senha **antes** de qualquer I/O, hash pela porta, id pelo `IdGenerator`, grava e devolve o `User` gravado. Nome repetido em qualquer caixa → `UsersError::Repository(UsernameTaken)`.
- `ensure_admin(username, password) -> Result<InitialAdminOutcome, UsersError>`: a conta admin do `.env`. Se `find_by_username` acha o nome (em qualquer caixa), devolve `AlreadyExists(Username)` **sem mexer** — nem senha, nem papel: a senha do banco vale mesmo que o `.env` mude. Senão `create(…, Admin)` e `Created(Username)`. Chamada no boot por `app::seed_initial_admin(&pool, &AppPorts, &InitialAdmin)`, que monta o serviço com o `PgUserRepository` e o hash e os ids das `AppPorts`.

### Fakes (`server/src/test_support.rs`, `#[cfg(test)]`)

- `InMemoryUserRepository::default()` — `Vec<User>` num `Mutex`, com a mesma regra do índice (nome já em minúsculas) e a busca sem diferença de maiúscula.
- `ScriptedPasswordPrompt::new(&["senha", "confirmação"])` — responde em ordem; sem resposta sobrando, `UnexpectedEof`.
- Como os outros fakes, não aparecem em `server/tests/`: a integração usa o `PgUserRepository` real.

### Provas

- Unit: domínio (`domain.rs`), serviço com `InMemoryUserRepository` + `PlainPasswordHasher` + `SequentialIds` (`service.rs`), CLI com `ScriptedPasswordPrompt` (`cli/create_user.rs`, `cli/command.rs`).
- Integração `server/tests/users.rs` (`#[sqlx::test(migrations = "./migrations")]`): grava e acha por `MESTRE`; `Mestre` depois de `mestre` é `UsernameTaken`; nome desconhecido é `None`; papel `owner` (com o CHECK removido) é `CorruptRow` citando o valor.
- Integração `server/tests/initial_admin.rs`: o primeiro boot cria `Mestre` como admin `mestre` com a senha conferível pelo argon2; o boot seguinte com `MESTRE` e outra senha devolve `AlreadyExists` e a linha fica idêntica.

## Sessões (`server/src/modules/sessions/`)

Domínio, repositório, serviço, erro e as rotas do login, do logout e do `/me`. Tudo `pub` (re-exportado em `modules::sessions`) menos o `router()` (`pub(crate)`).

### Domínio (`domain.rs`, puro: o "agora" vem por parâmetro)

- `SessionTerm::{Persistent, Transient}`: `from_remember(bool)` ("Manter conectado"), `duration()` = 30 dias / 12 h, `is_persistent()` (a coluna `persistent`).
- `Session { id, user_id, expires_at, term }`:
  - `started_at(id, user_id, now, term)` → `expires_at = now + duration`.
  - `is_expired_at(now)` → `now >= expires_at` (vence no instante exato).
  - `renewal_at(now) -> Option<OffsetDateTime>` → `Some(now + duration)` quando falta **menos** da metade do prazo; na metade exata ainda é `None`. Não olha vencimento: quem chama confere `is_expired_at` antes.

### Repositório (`repository.rs`)

- `trait SessionRepository: Send + Sync`, dyn-compatível como o de usuários (`SessionRepositoryFuture<'a, T>` em caixa), para `Arc<dyn SessionRepository>`:
  - `insert(&Session, &TokenDigest)` — grava `token_hash = digest.0` e `persistent = term.is_persistent()`.
  - `find_by_digest(&TokenDigest) -> Option<(Session, User)>` — um `JOIN users` só; a parte do usuário reaproveita `UserRow` + `TryFrom` de `users/repository.rs` (`pub(crate)`, via `#[sqlx(flatten)]`). Conta fora da regra é `SessionRepositoryError::CorruptUser(UserRepositoryError)`.
  - `extend(id, expires_at)` (renovação), `delete_by_digest(&TokenDigest) -> bool` (logout; `true` quando havia sessão), `delete(id)` (a vencida).
- `PgSessionRepository::new(PgPool)`. Falha do banco é `SessionRepositoryError::Database(sqlx::Error)`; digest repetido ou usuário inexistente também caem aí (sem variante própria: o token é sorteado).
- Fake: `InMemorySessionRepository::new(Arc<InMemoryUserRepository>)` em `test_support.rs` (o dono vem do repositório de contas dado; `stored()` lista as sessões).

### Provas

- Unit (`domain.rs`, datas escritas à mão): 30 dias e 12 h, vence no instante exato, persistente não renova em 2026-12-15T23:59Z nem na metade exata e renova em 2026-12-16T00:00:01Z para 2027-01-15T00:00:01Z, transitória renova às 06:00:01 para 18:00:01.
- Integração `server/tests/sessions.rs`: grava e acha com o dono e o `term`, digest desconhecido é `None`, `extend` muda o vencimento, `delete_by_digest` é `true` e depois `false`, `delete` apaga só a sessão do id, o digest de um usuário nunca devolve a sessão de outro, `persistent` nasce `false`.

## Rotas do auth (`sessions/routes.rs`)

| Rota | Autenticação | Respostas (corpo de erro `AuthErrorBody { code }`) |
| ---- | ------------ | -------------------------------------------------- |
| `POST /auth/login` com `LoginRequest` | não | `200 LoginResponse { token, user }` depois do `insert` · `400 INVALID_BODY` (JSON inválido, campo desconhecido, fora das faixas, sem `content-type`) · `429 RATE_LIMITED` · `401 INVALID_CREDENTIALS` (usuário inexistente **e** senha errada, mesmo corpo) |
| `GET /me` | `AuthUser` | `200 MeResponse { user }` · `401 UNAUTHENTICATED` |
| `POST /auth/logout` | `Authorization: Bearer` opcional | `204` sempre: apaga a sessão do token; sem cabeçalho, token malformado ou desconhecido não apaga nada |

- Ordem no login: corpo (400) → limitador (429; a tentativa conta **antes** de conferir a senha, certa ou errada) → serviço (401/200).
- Banco ou hash quebrado → `500 UNEXPECTED` com `tracing::error!`; recusa (4xx) → `tracing::info!` com o motivo. O log do login falho leva só o usuário digitado; senha e token nunca vão para log nem mensagem (`SessionsError` não os carrega).
- O 429 não tem `Retry-After` nem número no corpo (decisão do produto: nunca dizer quando libera).

## Serviço (`sessions/service.rs`)

- `SessionsService::new(SessionsPorts, decoy_hash)` e `with_fresh_decoy(SessionsPorts) -> Result<_, PasswordHashError>`; `SessionsPorts { sessions, users, hasher, tokens, ids, clock }` (`Arc<dyn …>`, campos `pub`: o limite de 4 argumentos do Clippy).
- **Hash falso** (`decoy_hash`): `with_fresh_decoy` faz o hash de um token sorteado no boot (ninguém conhece a senha). Usuário inexistente confere a senha contra ele e descarta o resultado: os dois 401 custam um argon2 cada.
- `login(&LoginRequest) -> Result<LoginResponse, SessionsError>`: `find_by_username` (sem diferença de caixa) → `verify` → `Session::started_at(id do IdGenerator, dono, now, SessionTerm::from_remember(remember))` → `insert(&session, &digest)` → token em texto só na resposta.
- `resolve(&SessionToken) -> Result<(Session, User), _>`: digest → `find_by_digest`; sem linha → `Unauthenticated(UnknownSession)`; `is_expired_at(now)` → `delete(id)` e `Unauthenticated(ExpiredSession)`; `renewal_at(now)` com valor → `extend` e devolve a sessão já estendida. O token não muda.
- `logout(&SessionToken)` → `delete_by_digest`; `now()` é o relógio do serviço (o limitador usa o mesmo). `session_user(&User) -> SessionUser` é a forma da API (`id` em texto).
- `SessionsError` (`error.rs`): `InvalidBody { reason }`, `InvalidCredentials { username }`, `RateLimited { ip, username }`, `Unauthenticated(UnauthenticatedReason)`, `Sessions`, `Users`, `Hashing`; `IntoResponse` dá o status e o código. `UnauthenticatedReason::{MissingHeader, MalformedToken, UnknownSession, ExpiredSession}` só vai para o log.
- A `verify` do argon2 roda na thread do runtime (sem `spawn_blocking`): aceitável com um dono só; rever se o login virar gargalo.

## `AuthUser` e o limitador (`server/src/auth/`)

- **Rota autenticada nova pede `auth: AuthUser` no handler** e filtra todo dado por `auth.user_id` (o `owner_id`); a identidade nunca vem do corpo. `AuthUser { user_id: Uuid, user: SessionUser, session_id: Uuid }` implementa `FromRequestParts<AppState>` com `Rejection = SessionsError`: `bearer_token(&headers)` → `state.sessions.resolve(&token)`. Ausente, malformado, desconhecido ou vencido → 401 `UNAUTHENTICATED`; cada uso renova a sessão que passou da metade do prazo.
- `bearer_token(&HeaderMap) -> Result<SessionToken, UnauthenticatedReason>`: `Authorization: Bearer <64 [0-9a-f]>`; outro esquema ou formato é `MalformedToken`.
- `LoginRateLimiter` (`Default`): `Mutex<HashMap<(IpAddr, String), Vec<OffsetDateTime>>>` em memória (uma instância na VPS). `check_and_record(ip, username, now) -> Result<(), RateLimited>`: usuário em minúsculas na chave, descarta registros com 60 s ou mais (e baldes vazios) a cada chamada, recusa a 6ª dentro da janela; a recusada não é anotada. `RateLimited { ip, username }` vira `SessionsError::RateLimited` por `From`. O IP vem do `ConnectInfo<SocketAddr>`.

## Provas do auth

- Unit: serviço com `InMemorySessionRepository`, `InMemoryUserRepository`, `RecordingPasswordHasher` (anota o hash de cada `verify`), `SequentialSessionTokens`, `SequentialIds`, `FakeClock` — sessão de 30 dias e de 12 h, inexistente confere contra o hash falso, senha errada, renovação depois da metade, vencida apagada, logout só daquela sessão; limitador (5 passam, 6ª recusa, 59 s ainda cheio, 61 s libera, caixa divide o balde, outro IP/usuário não); `bearer_token`; status e código de cada `SessionsError`.
- Integração `server/tests/auth.rs` (`#[sqlx::test]`, router real por `oneshot` + `MockConnectInfo`, `FakeClock` de `tests/support/` no `AppPorts`, argon2 real, contas pelo `UsersService`): token de 64 hex, `MESTRE` entra, 401 idênticos, campo extra 400, 6ª tentativa 429 sem `Retry-After` nem dígito (e 61 s depois entra), `/me` de cada token devolve só o dono dele, token desconhecido/malformado 401, 31 dias → 401 e a linha some, 16 dias → `expires_at` estendido no banco, logout deixa a outra sessão valendo, logout sem cabeçalho 204, `/health` aberto.
- Manual: com o `rpassword` a CLI não aceita senha por pipe; para um teste por `curl` num banco descartável, gere o hash com `Argon2PasswordHasher` (crate de rascunho com `daidalos-server` por `path`) e faça o `INSERT` em `users`.
