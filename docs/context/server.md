# server

`daidalos-server`: a API HTTP (Axum) sobre Postgres e S3. Hoje existe o encanamento — configuração, pool, migrações, boot, router com log por requisição — e o primeiro módulo, `health`. Camadas de um módulo de área: tabela "Camadas do server" do `AGENTS.md`; fatia nova pela skill `/desenvolver-server`.

## Índice

| Arquivo | O que cobre |
| ------- | ----------- |
| [`server/esquema.md`](server/esquema.md) | Tabelas do Postgres (`users`, `sessions`), restrições e o porquê de cada uma |

## Crate

- `server/src/lib.rs` expõe `app`, `config` e `database`; `modules` é privado (cada `router()` é `pub(crate)`). `server/src/main.rs` é o binário (`anyhow` só ali).
- `missing_docs` vale: item público precisa de `///` com um `# Examples` que compila.
- Dependências: `axum`, `sqlx` (runtime tokio, rustls, postgres, uuid, time, migrate, macros), `tokio`, `thiserror`, `tracing`, `tracing-subscriber` (json, env-filter), `daidalos-api`; em `[dev-dependencies]` `tower` (`oneshot`), `http-body-util` e `serde_json` para os testes do router, e `uuid` e `time` enquanto só os testes os usam — quem os usar no código passa para `[dependencies]`.

## Boot (`server/src/main.rs`)

1. `ServerConfig::from_env(&ProcessEnv)?` — erro de config sai pelo `anyhow` antes do log existir.
2. `tracing-subscriber` em **JSON** (`fmt().json()`) com `EnvFilter::try_new(config.log_filter.as_str())`.
3. `database::connect` → `database::migrate` → `TcpListener::bind(config.bind_addr)`.
4. `axum::serve(listener, build_router(AppState { pool }))` com desligamento gracioso em Ctrl+C e SIGTERM (Unix); sem conseguir ouvir o sinal, espera para sempre em vez de desligar.

## Router (`server/src/app/mod.rs`)

- `AppState { pub pool: PgPool }` (`Clone`), entregue por `State` a todo handler.
- `build_router(AppState) -> Router`: um `.merge(modules::<m>::router())` por módulo, mais o middleware `axum::middleware::from_fn(log_request)` — um `tracing::info!` por requisição com `method`, `path`, `status` e `latency` (sem `tower-http`).
- Módulo novo: pasta em `server/src/modules/<m>/`, `pub(crate) mod <m>;` em `modules/mod.rs` e o `merge` aqui.

## `/health` (`server/src/modules/health/`)

- `GET /health`, **sem autenticação** (saúde não é dado de usuário; o compose e a VPS precisam dele). Sem `domain.rs` nem `repository.rs`: `service.rs` chama `database::ping(pool, 2 s)` e monta `HealthResponse::from_database` (`crates/api`, ver [`api.md`](api.md)); `routes.rs` devolve `200` com `ok` ou `503` com `degraded`/`unavailable`. A falha do ping vira `tracing::warn!`.
- Método errado é `405` e rota desconhecida `404`, pelo próprio Axum.

## Configuração (`server/src/config/mod.rs`)

O único lugar do server que lê `std::env` (`struct ProcessEnv`). A leitura passa por `trait EnvSource`, e os testes usam o fake `FakeEnv`.

| Env var | Obrigatória | Padrão | Validação |
| ------- | ----------- | ------ | --------- |
| `DATABASE_URL` | sim | — | começa com `postgres://` ou `postgresql://` (`DatabaseUrl::try_from`) |
| `DAIDALOS_BIND_ADDR` | não | `127.0.0.1:8080` | `ip:porta` (`SocketAddr`); `localhost` é recusado |
| `RUST_LOG` | não | `info` | nenhuma aqui; o subscriber do `tracing` valida ao subir (`LogFilter`) |

- `ServerConfig::from_env(&impl EnvSource) -> Result<ServerConfig, ConfigError>`; campos públicos `database_url`, `bind_addr`, `log_filter`.
- `ConfigError` (`Missing { name }`, `InvalidDatabaseUrl { value }`, `InvalidBindAddr { value }`) cita a variável, o valor e a forma esperada.
- A senha da URL nunca sai: `DatabaseUrl::redacted()` troca por `***`, o `Debug` da `DatabaseUrl` usa a versão redigida e o erro de URL inválida também. `as_str()` (com senha) é só para abrir a conexão.
- As `DAIDALOS_S3_*` estão no `.env.example` mas o server ainda não as lê: entram aqui com o primeiro upload.

## Banco (`server/src/database/mod.rs`)

- `connect(&DatabaseUrl) -> Result<PgPool, DatabaseError>`; o erro cita a URL redigida. Conexão recusada é tentada de novo pelo SQLx até o `acquire_timeout` (30 s), então um Postgres subindo junto não derruba o boot.
- `ping(&PgPool, Duration) -> Result<(), DatabaseError>`: `SELECT 1` com `tokio::time::timeout`; `DatabaseError::Ping(sqlx::Error)` ou `PingTimeout { timeout }`. Mora aqui porque o SQLx só pode ser importado em `database/` e nos `repository.rs`.
- `migrate(&PgPool) -> Result<(), DatabaseError>` aplica as migrações embutidas por `sqlx::migrate!("./migrations")` — no boot, porque a VPS tem uma instância só (não há corrida entre réplicas).
- Migração nova: `server/migrations/<AAAAMMDDhhmmss>_<nome>.sql`, só `up`, nunca editar uma já aplicada. Aplicar à mão: `sqlx migrate run --source server/migrations`.

## Testes

- Config e pool em unit (`#[cfg(test)]` do próprio arquivo); o erro de conexão usa um host `.invalid` (falha rápida, sem rede).
- Router em integração, `server/tests/health.rs`: `build_router` real por `tower::ServiceExt::oneshot`, `#[sqlx::test]`; o banco fora do ar é simulado com `pool.close().await` depois de montar o router (o ping devolve `PoolClosed` na hora) e, sem Postgres nenhum, por um pool `connect_lazy` para um host `.invalid` (`#[tokio::test]`).
- Esquema em integração, `server/tests/schema.rs`, com `#[sqlx::test(migrations = "./migrations")]`: banco novo por teste a partir do `DATABASE_URL` de um Postgres descartável (receita no `/testar`), nunca o do compose. Cada violação confere o `ErrorKind` e o nome da restrição.

## Armadilhas

- **`cognitive_complexity` e `tracing`:** a expansão de `tracing::info!`/`error!` conta como ramos; numa função que também tem `select!`, `match` ou `if let`, o Clippy passa de 10. Ponha o log numa função própria sem outro fluxo (ver `log_shutdown` e `log_signal_error` no `main.rs`).
- O `#[cfg(unix)]` do SIGTERM não passa pelo Clippy no Windows; quem compila esse ramo é o build da imagem Docker (e o CI em Linux).
- Função auxiliar de teste fora de `#[test]` não ganha o `allow-unwrap-in-tests`: devolva `Result` ou use `assert!`, senão o Clippy (`unwrap_used = deny`) reprova.
- Teste de conexão contra `127.0.0.1:<porta fechada>` demora 30 s: o SQLx trata conexão recusada como "banco subindo" e tenta de novo até o `acquire_timeout`. Use um host `.invalid`.
- **Prova por mutação e data do arquivo:** restaurar o fonte com `Copy-Item`/`cp -p` mantém a data antiga; o cargo vê o artefato mais novo que o fonte, não recompila, e o binário mutado continua rodando (o teste "passa" na sessão e falha depois). Restaure regravando o conteúdo ou toque o arquivo depois. Vale para qualquer crate.
