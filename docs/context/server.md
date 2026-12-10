# server

`daidalos-server`: a API HTTP (Axum) sobre Postgres e S3. Hoje existe o encanamento — configuração, pool, migrações, boot, router com log por requisição —, o módulo `health`, o auth (`POST /auth/login`, `POST /auth/logout`, `GET /me`, o extrator `AuthUser`) e, da biblioteca, `/folders`, `/maps`, `/tags` e `/trash`. Camadas de um módulo de área: tabela "Camadas do server" do `AGENTS.md`; fatia nova pela skill `/desenvolver-server`.

## Índice

| Arquivo | O que cobre |
| ------- | ----------- |
| [`server/esquema.md`](server/esquema.md) | Tabelas do Postgres (`users`, `sessions`; da biblioteca `folders`, `maps`, `tags`, `map_tags`), restrições e o porquê de cada uma |
| [`server/auth.md`](server/auth.md) | Contas: regra do nome e da senha, `UserRepository`, `UsersService`; sessões: prazo, renovação, `SessionRepository`, `SessionsService`; as três rotas do auth, o extrator `AuthUser` (rota autenticada nova começa aqui), o limite de tentativas e o hash falso |
| [`server/biblioteca.md`](server/biblioteca.md) | Biblioteca: regras comuns (dono, 404, `LibraryErrorBody`); `/folders` (listar com contagens, criar, renomear/mover com a árvore do core, `DELETE` que leva a subárvore e os mapas à lixeira com o mesmo `trash_root_id`); `/tags` (listar com contagem de mapas vivos, criar/renomear únicas sem caixa com 409 pelo índice, apagar sem apagar mapa, `PUT /maps/{id}/tags`); `/trash` (lista do apagado direto com contagem e prazo, restaurar com o órfão na raiz, apagar de vez e esvaziar na ordem das FKs); repositórios, serviços e o apoio dos testes (`two_owners`, `create_folder`, `create_tag`) |
| [`server/maps.md`](server/maps.md) | `/maps` (lista por pasta, tag ou busca nas três ordens, criar, abrir, renomear e salvar o documento (`PUT /maps/{id}/document`, teto de 8 MiB → 413) com `doc_version` e a regra 404 × 409, mover, duplicar, lixeira); documento no schema 8 e o que o PUT recusa, peças e testes (`create_map`) |

## Crate

- `server/src/lib.rs` expõe `app`, `auth`, `cli`, `config`, `database`, `modules`, `ports` e `infrastructure`; em `modules`, só o que a integração usa por fora ou o `AppState` carrega é `pub` (`users`, `sessions`, `folders`, `maps`, `tags`, `trash`), o resto (`health`) é `pub(crate)` e cada `router()` é `pub(crate)`; `test_support` só existe em `#[cfg(test)]`. `server/src/main.rs` é o binário (`anyhow` só ali).
- `missing_docs` vale: item público precisa de `///` com um `# Examples` que compila.
- Dependências: `axum`, `sqlx` (runtime tokio, rustls, postgres, uuid, time, migrate, macros), `tokio`, `thiserror`, `tracing`, `tracing-subscriber` (json, env-filter), `uuid` (v7), `time`, `argon2`, `sha2`, `rand`, `rpassword` (só em `cli/password_prompt.rs`), `dotenvy` (só em `config/dotenv_file.rs`), `serde_json` (o documento jsonb lido e escrito como texto, `modules/maps/repository/rows.rs`), `daidalos-api`; em `[dev-dependencies]` `tower` (`oneshot`) e `http-body-util` para os testes do router.

## Portas (`server/src/ports/`) e adaptadores (`server/src/infrastructure/`)

I/O que não é banco entra por trait (`Send + Sync`), um adaptador real por pasta de `infrastructure/`, e os fakes nomeados em `server/src/test_support.rs` (`#[cfg(test)]`, itens `pub(crate)`). `argon2`, `sha2` e `rand` só são importados no adaptador deles.

| Porta | Adaptador | Fake |
| ----- | --------- | ---- |
| `Clock::now() -> OffsetDateTime` | `SystemClock` (`clock/`, UTC) | `FakeClock::new(at)`, `advance(time::Duration)` por `&self` |
| `IdGenerator::new_id() -> Uuid` | `UuidV7Generator` (`id/`, `Uuid::now_v7()`) | `SequentialIds` (`Uuid::from_u128(1)`, `2`…) |
| `PasswordHasher::hash(&str) -> Result<PasswordHash, _>`, `verify(&str, &PasswordHash) -> Result<bool, _>` | `Argon2PasswordHasher` (`password/`, Argon2id com os parâmetros padrão do crate, sal do `getrandom`) | `PlainPasswordHasher` (`"plain$" + senha`) |
| `SessionTokens::issue() -> SessionToken`, `digest(&SessionToken) -> TokenDigest` | `RandomSessionTokens` (`session_tokens/`, 32 bytes do `rand::rng()` em hex, SHA-256 do texto) | `SequentialSessionTokens` (`"000…01"`, `"000…02"`…, digest real) |

- `PasswordHash`: newtype do texto PHC (`new`, `as_str`, `algorithm_prefix`); o `Debug` mostra só `$<algoritmo>$***`. `verify` com senha errada é `Ok(false)`; PHC ilegível ou algoritmo desconhecido é `PasswordHashError::Malformed { algorithm }`, que cita só o prefixo do algoritmo (até 16 caracteres), nunca o hash.
- `SessionToken`: 64 caracteres `[0-9a-f]`. `parse` recusa outro tamanho (`Length { len }`) ou caractere fora da faixa, maiúscula inclusive (`InvalidCharacter { position }`), sem citar o texto; `Debug` é `SessionToken(***)`. `TokenDigest(pub [u8; 32])` é o que o banco guarda.

## Linha de comando (`server/src/cli/`)

O `main.rs` lê `CliCommand::parse(args)` antes de tudo:

| Argumentos | O que faz | Saída |
| ---------- | --------- | ----- |
| nenhum | sobe a API (Boot, abaixo) | — |
| `user create <usuário> [--admin]` | lê o `ServerConfig`, conecta, migra, pede `senha: ` e `confirme a senha: ` sem eco e cria a conta (`admin` com `--admin`, senão `user`) | `0` e `usuário "mestre" criado (admin)` no stdout; erro (senhas diferentes: "as senhas não conferem", nome ou senha fora da regra, nome repetido) sai pelo `anyhow` com código `1`, nada gravado |
| qualquer outra coisa | nada | `2` e `comando desconhecido "<args>"; uso: daidalos-server [user create <usuário> [--admin]]` no stderr |

- A senha entra pela porta `PasswordPrompt::ask(label) -> io::Result<String>` (`TerminalPasswordPrompt` com `rpassword`; fake `ScriptedPasswordPrompt` em `test_support.rs`). `create_user_with(service, account, prompt, out)` é o fluxo testável; `run_create_user(database_url, …)` monta os adaptadores reais (`PgUserRepository`, `Argon2PasswordHasher`, `UuidV7Generator`).
- O CLI escreve por `writeln!` num `&mut dyn Write` (o stdout em produção, um `Vec<u8>` no teste): `print_stdout` do Clippy fica de pé.
- O `rpassword` lê do console, não do stdin: `printf … | daidalos-server user create` fica parado esperando o teclado.

## Boot (`server/src/main.rs`)

1. `ServerConfig::from_env(&LayeredEnv::from_path(ProcessEnv, ".env")?)?` — erro de config sai pelo `anyhow` antes do log existir.
2. `tracing-subscriber` em **JSON** (`fmt().json()`) com `EnvFilter::try_new(config.log_filter.as_str())`.
3. `database::connect` → `database::migrate`.
4. Com `initial_admin`, `app::seed_initial_admin(&pool, &ports, admin)`: cria a conta admin se ninguém tem esse nome (em qualquer caixa), senão não mexe nela; loga `initial admin` com `username` e `result` (`created` ou `already exists, left untouched`). Nome ou senha fora da regra derrubam o boot citando o nome.
5. `AppState::new(pool, ports)` (gera o hash falso do login; falha sai pelo `anyhow`).
6. **Tarefa em segundo plano:** `modules::trash::spawn_trash_purge(state.trash.clone(), ports.clock, TRASH_PURGE_INTERVAL)` (1 h, constante no `main.rs`, sem env var) — o expurgo da lixeira roda já no boot e depois a cada hora (ver [`server/biblioteca.md`](server/biblioteca.md#expurgo-automático)). O `JoinHandle` é abortado quando o `axum::serve` termina.
7. `listen`: `TcpListener::bind(config.bind_addr)`.
8. `axum::serve(listener, build_router(state).into_make_service_with_connect_info::<SocketAddr>())` — o `ConnectInfo` dá o IP ao limite de tentativas do login — com desligamento gracioso em Ctrl+C e SIGTERM (Unix); sem conseguir ouvir o sinal, espera para sempre em vez de desligar.

## Router (`server/src/app/mod.rs`)

- `AppState { pool: PgPool, sessions: Arc<SessionsService>, login_limiter: Arc<LoginRateLimiter>, folders: Arc<FoldersService>, maps: Arc<MapsService>, tags: Arc<TagsService>, trash: Arc<TrashService> }` (`Clone`, sem `Debug`), entregue por `State` a todo handler. Monta-se por `AppState::new(pool, AppPorts) -> Result<_, PasswordHashError>`, que cria os `Pg*Repository` sobre o pool o `SessionsService` com hash falso novo e, por `LibraryServices::new`, o `FoldersService`, o `MapsService`, o `TagsService` e o `TrashService` (este só sobre o `PgTrashRepository`; os outros com as portas `ids` e `clock`; o `TagsService` recebe o `Arc<MapsService>` para o resumo do `PUT /maps/{id}/tags`).
- `AppPorts { clock, hasher, tokens, ids }` (`Arc<dyn …>`, campos `pub`): `AppPorts::production()` são os adaptadores reais; o teste troca um campo (`AppPorts { clock: fake, ..AppPorts::production() }`).
- O router servido sem `into_make_service_with_connect_info` responde 500 no login (falta o `ConnectInfo`); no `oneshot` dos testes, `.layer(MockConnectInfo(addr))`.
- `build_router(AppState) -> Router`: um `.merge(modules::<m>::router())` por módulo, mais o middleware `axum::middleware::from_fn(log_request)` — um `tracing::info!` por requisição com `method`, `path`, `status` e `latency` (sem `tower-http`).
- `build_router` faz `merge` de `modules::health::router()`, `modules::sessions::router()`, `modules::folders::router()`, `modules::maps::router()`, `modules::tags::router()` e `modules::trash::router()`.
- Módulo novo: pasta em `server/src/modules/<m>/`, `pub(crate) mod <m>;` em `modules/mod.rs` e o `merge` aqui.

## `/health` (`server/src/modules/health/`)

- `GET /health`, **sem autenticação** (saúde não é dado de usuário; o compose e a VPS precisam dele). Sem `domain.rs` nem `repository.rs`: `service.rs` chama `database::ping(pool, 2 s)` e monta `HealthResponse::from_database` (`crates/api`, ver [`api.md`](api.md)); `routes.rs` devolve `200` com `ok` ou `503` com `degraded`/`unavailable`. A falha do ping vira `tracing::warn!`.
- Método errado é `405` e rota desconhecida `404`, pelo próprio Axum.

## Configuração (`server/src/config/mod.rs`)

O único lugar do server que lê `std::env` (`struct ProcessEnv`) e o `.env` (`dotenvy`, só em `config/dotenv_file.rs`). A leitura passa por `trait EnvSource`, e os testes usam o fake `FakeEnv`.

- **`.env`:** o `main.rs` monta `LayeredEnv::from_path(ProcessEnv, ".env")` — o `.env` da pasta de onde o server roda (a raiz no `cargo run`). Variável do processo vence a do arquivo; sem arquivo, só o processo. O arquivo vai para um mapa, **nunca** para `std::env` (escrever no ambiente com o runtime do Tokio de pé é corrida). Linha fora de `NOME=valor` recusa o boot sem citar a linha (pode ser a da senha). Na imagem Docker não há `.env`: as variáveis vêm do `environment` do compose.

| Env var | Obrigatória | Padrão | Validação |
| ------- | ----------- | ------ | --------- |
| `DATABASE_URL` | sim | — | começa com `postgres://` ou `postgresql://` (`DatabaseUrl::try_from`) |
| `DAIDALOS_BIND_ADDR` | não | `127.0.0.1:8790` | `ip:porta` (`SocketAddr`); `localhost` é recusado |
| `RUST_LOG` | não | `info` | nenhuma aqui; o subscriber do `tracing` valida ao subir (`LogFilter`) |
| `DAIDALOS_ADMIN_USERNAME` + `DAIDALOS_ADMIN_PASSWORD` | não (as duas ou nenhuma) | — | só uma das duas recusa o boot; vazias valem como ausentes (`${VAR:-}` do compose); o formato do nome e da senha é o da criação de conta (ver [`server/auth.md`](server/auth.md)) |

- `ServerConfig::from_env(&impl EnvSource) -> Result<ServerConfig, ConfigError>`; campos públicos `database_url`, `bind_addr`, `log_filter`, `initial_admin: Option<InitialAdmin>` (o `Debug` do `InitialAdmin` esconde a senha).
- `ConfigError` (`Missing { name }`, `InvalidDatabaseUrl { value }`, `InvalidBindAddr { value }`, `IncompleteInitialAdmin { missing, present }`, `InvalidDotenv { path, reason }`) cita a variável, o valor e a forma esperada — nunca a senha.
- A senha da URL nunca sai: `DatabaseUrl::redacted()` troca por `***`, o `Debug` da `DatabaseUrl` usa a versão redigida e o erro de URL inválida também. `as_str()` (com senha) é só para abrir a conexão.
- As `DAIDALOS_S3_*` estão no `.env.example` mas o server ainda não as lê: entram aqui com o primeiro upload.

## Banco (`server/src/database/mod.rs`)

- `connect(&DatabaseUrl) -> Result<PgPool, DatabaseError>`; o erro cita a URL redigida. Conexão recusada é tentada de novo pelo SQLx até o `acquire_timeout` (30 s), então um Postgres subindo junto não derruba o boot.
- `ping(&PgPool, Duration) -> Result<(), DatabaseError>`: `SELECT 1` com `tokio::time::timeout`; `DatabaseError::Ping(sqlx::Error)` ou `PingTimeout { timeout }`. Mora aqui porque o SQLx só pode ser importado em `database/` e nos `repository.rs`.
- `migrate(&PgPool) -> Result<(), DatabaseError>` aplica as migrações embutidas por `sqlx::migrate!("./migrations")` — no boot, porque a VPS tem uma instância só (não há corrida entre réplicas).
- Migração nova: `server/migrations/<AAAAMMDDhhmmss>_<nome>.sql`, só `up`, nunca editar uma já aplicada. O `.gitattributes` fixa `eol=lf` nelas: o SQLx compara o checksum dos bytes, e o CRLF do checkout Windows (`core.autocrlf`) fazia o boot recusar com "previously applied but has been modified". Aplicar à mão: `sqlx migrate run --source server/migrations`.

## Testes

- Config e pool em unit (`#[cfg(test)]` do próprio arquivo); o erro de conexão usa um host `.invalid` (falha rápida, sem rede).
- Auth em integração, `server/tests/auth.rs` (ver [`server/auth.md`](server/auth.md)); fakes das portas **públicas** para a integração em `server/tests/support/mod.rs` (`mod support;` no teste que usa; hoje `FakeClock`), já que os de `src/test_support.rs` são `#[cfg(test)]`.
- Router em integração, `server/tests/health.rs` (monta `AppState::new(pool, AppPorts::production())`): `build_router` real por `tower::ServiceExt::oneshot`, `#[sqlx::test]`; o banco fora do ar é simulado com `pool.close().await` depois de montar o router (o ping devolve `PoolClosed` na hora) e, sem Postgres nenhum, por um pool `connect_lazy` para um host `.invalid` (`#[tokio::test]`).
- Esquema em integração, `server/tests/schema.rs`, com `#[sqlx::test(migrations = "./migrations")]`: banco novo por teste a partir do `DATABASE_URL` de um Postgres descartável (receita no `/testar`), nunca o do compose. Cada violação confere o `ErrorKind` e o nome da restrição.

## Armadilhas

- **`cognitive_complexity` e `tracing`:** a expansão de `tracing::info!`/`error!` conta como ramos; numa função que também tem `select!`, `match` ou `if let`, o Clippy passa de 10. Ponha o log numa função própria sem outro fluxo (ver `log_shutdown` e `log_signal_error` no `main.rs`).
- O `#[cfg(unix)]` do SIGTERM não passa pelo Clippy no Windows; quem compila esse ramo é o build da imagem Docker (e o CI em Linux).
- Função auxiliar de teste fora de `#[test]` não ganha o `allow-unwrap-in-tests`: devolva `Result` ou use `assert!`, senão o Clippy (`unwrap_used = deny`) reprova.
- Teste de conexão contra `127.0.0.1:<porta fechada>` demora 30 s: o SQLx trata conexão recusada como "banco subindo" e tenta de novo até o `acquire_timeout`. Use um host `.invalid`.
- **Fakes de `src/test_support.rs` não existem em `server/tests/`:** são `#[cfg(test)]`, compilados só no unit do próprio crate. Fake que a integração precisa vai para `server/tests/support/mod.rs` (como o `FakeClock` de lá), implementando a porta pública.
- O `datetime!` dos testes (e de um doctest de `Session`) usa a feature `macros` do `time`, que chega só pela unificação com o `sqlx`; se sumir, declare `time = { workspace = true, features = ["macros"] }` em `[dev-dependencies]`.
- **Prova por mutação e data do arquivo:** restaurar o fonte com `Copy-Item`/`cp -p` mantém a data antiga; o cargo vê o artefato mais novo que o fonte, não recompila, e o binário mutado continua rodando (o teste "passa" na sessão e falha depois). Restaure regravando o conteúdo ou toque o arquivo depois. Vale para qualquer crate.
