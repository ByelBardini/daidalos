# infra

Infraestrutura: `infra/compose/compose.yaml` (projeto `daidalos`), `infra/compose/garage.toml`, `server/Dockerfile`, `.dockerignore` e o `.env.example` da raiz, com os mesmos valores.

- Dev: `docker compose -f infra/compose/compose.yaml up -d` (Postgres e Garage; o server roda com `cargo run -p daidalos-server`).
- Com a imagem do server: `docker compose -f infra/compose/compose.yaml --profile prod up -d --build`.

## Serviços

| Serviço | Imagem | Portas | Volume | Healthcheck |
| ------- | ------ | ------ | ------ | ----------- |
| `postgres` | `postgres:17-alpine` | `5433` no host (`5432` no container; a 5432 costuma ser do Postgres de outro projeto da família) | `postgres-data` | `pg_isready -U daidalos -d daidalos` |
| `garage` | `dxflrs/garage:v2.6.0` | `3900` (S3), `3903` (admin) | `garage-data` (`/var/lib/garage`) | `/garage bucket info daidalos` (saudável só com o bucket criado) |
| `server` (profile `prod`) | build de `server/Dockerfile` | `8790` | — | `curl -fsS http://127.0.0.1:8790/health`; `depends_on` do `postgres` saudável; `restart: unless-stopped` |

- Credenciais de dev: Postgres `daidalos`/`daidalos`, banco `daidalos`. Garage: bucket `daidalos`, região `garage`, chave `GKda1da105da1da105da1da105` com o segredo do `.env.example`; admin token `daidalos-dev-admin-token`.
- O `server` do compose recebe `DATABASE_URL` apontando para o host `postgres` e `RUST_LOG=info`; o `DAIDALOS_BIND_ADDR=0.0.0.0:8790` vem da imagem.

## Garage (storage S3)

- É o S3 de desenvolvimento no lugar do MinIO, cujas imagens deixaram de ser publicadas (ver Armadilhas). O `docs/spec.md` ainda diz MinIO: vale o Garage.
- `garage.toml` montado em `/etc/garage.toml` (o caminho padrão do binário): nó único (`replication_factor = 1`), `db_engine = "sqlite"`, S3 em `0.0.0.0:3900`, admin em `0.0.0.0:3903`; `rpc_secret` e `admin_token` fixos de dev.
- **Init no próprio servidor:** `garage server --single-node --default-bucket` (Garage ≥ 2.3) aplica o layout de nó único e cria o bucket `GARAGE_DEFAULT_BUCKET` e a chave `GARAGE_DEFAULT_ACCESS_KEY`/`GARAGE_DEFAULT_SECRET_KEY` com leitura e escrita nele, em todo boot (repetível). Não há serviço de init separado.
- Formato da chave do Garage: id `GK` + 24 hex, segredo de 64 hex.
- Inspecionar: `docker compose -f infra/compose/compose.yaml exec garage /garage status` (ou `bucket info daidalos`, `key list`).

## Imagem do server (`server/Dockerfile`)

- Multi-stage: `rust:1.99-bookworm` compila `cargo build --release --locked -p daidalos-server` (cache do registro e do `target` por `--mount=type=cache`); `debian:bookworm-slim` com `ca-certificates` e `curl` (do healthcheck), usuário `daidalos` (uid 10001) sem root, `EXPOSE 8790`, `DAIDALOS_BIND_ADDR=0.0.0.0:8790`.
- Contexto do build é a raiz (o workspace inteiro precisa dos manifestos de todos os crates); o `.dockerignore` tira `target/`, `.git/`, `docs/`, `app/assets/`, `.claude/`, `.github/` e os `.env`.
- As migrações vão embutidas no binário (`sqlx::migrate!`) e rodam no boot do container.

## `.env.example`

`DATABASE_URL`, `DAIDALOS_BIND_ADDR`, `RUST_LOG`, `DAIDALOS_ADMIN_USERNAME` e `DAIDALOS_ADMIN_PASSWORD` (a conta admin criada no boot se o nome não existe) — lidas pelo server, ver [`server.md`](server.md) — e `DAIDALOS_S3_ENDPOINT`, `DAIDALOS_S3_REGION`, `DAIDALOS_S3_BUCKET`, `DAIDALOS_S3_ACCESS_KEY`, `DAIDALOS_S3_SECRET_KEY` (lidas quando o storage nascer). O `.env` real é ignorado pelo git. O server carrega o `.env` da pasta de onde roda (a raiz no `cargo run`); variável já exportada no shell vence a do arquivo. No serviço `server` do compose (profile `prod`) não há `.env` na imagem: a conta admin entra por `DAIDALOS_ADMIN_USERNAME: ${DAIDALOS_ADMIN_USERNAME:-}` (e a senha igual), que o compose interpola do `.env` da pasta do projeto (`infra/compose/`) ou do `--env-file`; vazias, nenhuma conta é criada.

## Armadilhas

- **Imagem do Garage é `FROM scratch`:** sem shell nem `curl`. Healthcheck e comandos de admin chamam o binário direto (`["CMD", "/garage", …]`); um `CMD-SHELL` falha sempre.
- **Bind em `0.0.0.0`, não `[::]`:** o exemplo da documentação usa `[::]`, que falha em container sem IPv6.
- **MinIO:** o Docker Hub e o quay.io recusam o pull de `minio/minio` e `minio/mc` desde que a MinIO parou de publicar imagens da edição comunitária (conferido em 2026-12-01); por isso o Garage.
- **Porta ocupada:** se a `5432` (ou `3900`, `8790`) já é de outro serviço na máquina, sobrescreva as portas num arquivo de override (`ports: !override`, passado com um segundo `-f`) em vez de mudar o compose.
- **A 8080 é do `dx serve`:** o dev server do Dioxus escuta em `127.0.0.1:8080`. Com a API ali, o login do app caía no `dx` e mostrava "Algo deu errado do nosso lado"; por isso a API usa a `8790` (server, `ServerUrl` do app, Dockerfile, compose). Nunca volte a API para a 8080.
- Testes nunca usam o Postgres do compose: o `#[sqlx::test]` cria bancos num Postgres descartável (receita no `/testar`).
- **Git Bash e `docker run --tmpfs /var/…`:** o MSYS converte o caminho em `C:/…` e o container não sobe. Prefixe o comando com `MSYS_NO_PATHCONV=1` (ou rode pelo PowerShell).
