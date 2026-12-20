# infra

Infraestrutura: o instalador do app (`app/installer/`, abaixo), o workflow de release, `infra/compose/compose.yaml` (projeto `daidalos`), `infra/compose/garage.toml`, `server/Dockerfile`, `.dockerignore` e o `.env.example` da raiz, com os mesmos valores.

O Compose, o Dockerfile e o `.env` são só do server; o app não precisa deles (`cargo xtask dev` roda só o `dx serve`).

- Server em dev: `docker compose -f infra/compose/compose.yaml up -d` (Postgres e Garage; o server roda com `cargo run -p daidalos-server`).
- Com a imagem do server: `docker compose -f infra/compose/compose.yaml --profile prod up -d --build`.

## Instalador do app (Windows)

- Gerar: `dx bundle -p daidalos-app --release --package-types nsis`. A última linha cita o `.exe`: `DaidalosApp_<versão>_x64-setup.exe` (o `dx` tira o nome do binário, não do `[application] name`). Na primeira vez o `dx` baixa o NSIS e o bootstrapper do WebView2.
- Configuração em `app/Dioxus.toml` (`[bundle.windows]` e `[bundle.windows.nsis]`): `installer/installer.nsi` é o template Handlebars (seções, registro, contrato) e `installer/hooks.nsh` inclui as telas (`ui.nsh`, `page-*.nsh`, `app-closed.nsh`) por `${__FILEDIR__}`. Arquivo NSIS com acento precisa de BOM UTF-8. Marca em `installer/art/` (`cargo xtask installer-art`, ver [`xtask.md`](xtask.md)).
- Por usuário, sem admin: `%LOCALAPPDATA%\Programs\Daidalos`, atalho no menu Iniciar (e na área de trabalho, se marcado), desinstalação em "Aplicativos instalados". O WebView2 só é baixado se faltar.
- **Dados** (`%USERPROFILE%\.daidalos`, e a reserva em `%APPDATA%\daidalos`): instalar e atualizar nunca tocam; desinstalar só apaga com a caixa marcada (desinstalação silenciosa mantém).
- **Contrato com o atualizador** (`cargo-packager-updater` 0.2.3): ele roda `setup.exe /P /R` pelo `Start-Process` e encerra o app em seguida. `/P` = só o progresso; `/R` = reabrir o app ao terminar (com `/P` ou `/S`); `/S` = silencioso. O instalador espera o `.exe` liberar (5 s) e depois pergunta (Repetir/Cancelar).
- **MCP aberto** (`daidalos-app --mcp`, o mesmo `.exe`, sem janela): com o arquivo preso, `DD_WAIT_APP_CLOSED` (instalador e desinstalador) grava `%USERPROFILE%\.daidalos\mcp.stop` (e o de `%APPDATA%\daidalos`, que os MCPs até a 0.1 esperam) a cada volta da espera e o apaga ao sair dela, também no cancelamento. O MCP sai ao vê-lo ([`mcp.md`](mcp.md)); quem só tem a janela aberta continua recebendo a pergunta.

## Release (`.github/workflows/release.yml`)

Todo push na `main` roda o workflow; um de cada vez (`concurrency: release`, sem cancelar). Ele não espera o `ci.yml`.

1. **`version`** (ubuntu): `cargo xtask release-version`. Vazio (nenhum `feat`, `fix`, `perf` ou breaking desde a última tag) → para aqui, verde. Há versão e `app/src` ainda tem `SUBSTITUA_PELA_CHAVE_PUBLICA` → falha.
2. **`publish`** (windows, o único com `contents: write`): instala `dioxus-cli` 0.7.11 e `cargo-packager` 0.11.8 → `stamp-version` (sem commit) → `dx bundle` → `cargo packager signer sign` → confere a assinatura → `latest-json` → cria a release em **rascunho** com `DaidalosApp_<versão>_x64-setup.exe`, o `.sig` e o `latest.json` → confere os três → publica como `latest`. A tag `v<versão>` nasce na publicação, no commit compilado.

- **Versão:** a primeira é `0.1.0`; em 0.x `feat` e breaking sobem o minor, então o workflow nunca chega a `1.0.0` sozinho (ver [`xtask.md`](xtask.md)).
- **Conferência da assinatura:** o id da chave do `.sig` precisa ser o de `UPDATE_PUBLIC_KEY`, e o comentário assinado precisa terminar em `file:<nome do instalador>`. O assinador 0.11.8 não grava `version:` (o updater 0.2.3 também não pede); a versão vai no nome do arquivo.

**Segredos** do repositório (Settings → Secrets and variables → Actions):

| Segredo | Conteúdo |
| ------- | -------- |
| `CARGO_PACKAGER_SIGN_PRIVATE_KEY` | a chave privada de `cargo packager signer generate` |
| `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD` | a senha dela |

A pública vai em `UPDATE_PUBLIC_KEY` (`app/src/services/updates/packager.rs`). Guarde a privada fora do GitHub: sem ela, quem já instalou não aceita mais atualização.

**Release parada em rascunho:** os apps instalados continuam vendo a anterior. Leia o log do passo que falhou, corrija e use "Re-run failed jobs" (o rascunho é substituído). Se a correção for um commit novo, o próximo push calcula a versão desde a última tag e também substitui o rascunho de mesma versão; um rascunho de versão menor que sobrar se apaga à mão. O workflow recusa publicar versão menor ou igual a uma já publicada.

**Checklist depois do primeiro merge** (manual): a release sai com os três arquivos; um PR só de docs não gera release; instalar a `0.1.0`, publicar uma segunda versão e atualizar pelo aviso, com os mapas intactos.

## Serviços

| Serviço | Imagem | Portas | Volume | Healthcheck |
| ------- | ------ | ------ | ------ | ----------- |
| `postgres` | `postgres:17-alpine` | `5433` no host (`5432` no container; a 5432 costuma ser do Postgres de outro projeto da família) | `postgres-data` | `pg_isready -U daidalos -d daidalos` |
| `garage` | `dxflrs/garage:v2.6.0` | `3900` (S3), `3903` (admin) | `garage-data` (`/var/lib/garage`) | `/garage bucket info daidalos` (saudável só com o bucket criado) |
| `server` (profile `prod`) | build de `server/Dockerfile` | `8790` | — | `curl -fsS http://127.0.0.1:8790/health`; `depends_on` do `postgres` saudável; `restart: unless-stopped` |

- Credenciais de dev: Postgres `daidalos`/`daidalos`, banco `daidalos`. Garage: bucket `daidalos`, região `garage`, chave `GKda1da105da1da105da1da105` com o segredo do `.env.example`; admin token `daidalos-dev-admin-token`.
- O `server` do compose recebe `DATABASE_URL` apontando para o host `postgres` e `RUST_LOG=info`; o `DAIDALOS_BIND_ADDR=0.0.0.0:8790` vem da imagem.

## Garage (storage S3)

- É o S3 de desenvolvimento no lugar do MinIO, cujas imagens deixaram de ser publicadas (ver Armadilhas). Nenhum código o usa ainda: fica para o storage da biblioteca compartilhada.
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

- **Faixa do `sed` na mesma linha:** em `sed -n '/inicio/,/;/p'` o fim só é procurado a partir da linha seguinte. Com `UPDATE_PUBLIC_KEY` numa linha só, a conferência da assinatura juntava a constante de baixo à chave (`base64: invalid input`). Use `'/inicio/{:a;/;/!{N;ba};p;q}'`.
- **Imagem do Garage é `FROM scratch`:** sem shell nem `curl`. Healthcheck e comandos de admin chamam o binário direto (`["CMD", "/garage", …]`); um `CMD-SHELL` falha sempre.
- **Bind em `0.0.0.0`, não `[::]`:** o exemplo da documentação usa `[::]`, que falha em container sem IPv6.
- **MinIO:** o Docker Hub e o quay.io recusam o pull de `minio/minio` e `minio/mc` desde que a MinIO parou de publicar imagens da edição comunitária (conferido em 2026-12-01); por isso o Garage.
- **Porta ocupada:** se a `5432` (ou `3900`, `8790`) já é de outro serviço na máquina, sobrescreva as portas num arquivo de override (`ports: !override`, passado com um segundo `-f`) em vez de mudar o compose.
- **A 8080 é do `dx serve`:** o dev server do Dioxus escuta em `127.0.0.1:8080`. Com a API ali, as chamadas caíam no `dx`; por isso a API usa a `8790` (server, Dockerfile, compose). Nunca volte a API para a 8080.
- Testes nunca usam o Postgres do compose: o `#[sqlx::test]` cria bancos num Postgres descartável (receita no `/testar`).
- **Git Bash e `docker run --tmpfs /var/…`:** o MSYS converte o caminho em `C:/…` e o container não sobe. Prefixe o comando com `MSYS_NO_PATHCONV=1` (ou rode pelo PowerShell).
