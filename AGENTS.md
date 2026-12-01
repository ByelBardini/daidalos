# AGENTS.md — daidalos

Leia este arquivo **antes** de explorar ou alterar o código. O produto está descrito em [`docs/spec.md`](docs/spec.md) (editor de grids e mapas de batalha para RPG: app desktop em Dioxus, servidor em Axum, Postgres e S3, exportação em PNG/JPG/WebP). O detalhe por área do que já existe fica em [`docs/context/`](docs/context/) — abra só o arquivo relevante para a tarefa. Estilo e comportamento do agente: `CLAUDE.md`.

> **Estado do repositório:** só a spec e a configuração de agentes. O workspace Cargo nasce na fase 0 da spec (§10). Até lá, stack, layout e comandos abaixo são o **alvo**: quem cria a pasta segue esta forma, e o `/atualizar-contexto` corrige o que mudar.

## Stack

| Crate                          | Tecnologias                                                                                                                                                                  |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/core` (`daidalos-core`) | Rust puro: modelo do documento (`MapDocument`, camadas, paredes, aberturas, objetos), geometria, comandos de undo/redo, migração do esquema, renderizador `tiny-skia`, exportação (`image`, `webp`), pacote `.daidalos` (zip); `serde` |
| `crates/api` (`daidalos-api`)   | Tipos da API (request/response) com `serde`, `#[serde(deny_unknown_fields)]` e construtor que valida; depende só de `serde` e `daidalos-core`                                |
| `app/` (`daidalos-app`)         | Dioxus (desktop, webview), CSS com variáveis de tema (só escuro), viewport do editor em SVG, cliente HTTP, `keyring` (token no cofre do sistema), Fluent (i18n, pt-BR padrão) |
| `server/` (`daidalos-server`)   | Axum, Tokio, SQLx + PostgreSQL, `aws-sdk-s3` (MinIO no dev), `argon2`, `tracing` (JSON), migrações em `server/migrations/`, CLI de admin (`user create`)                       |
| `xtask/`                        | `cargo xtask`: ferramentas do repositório (mockup das telas por `dioxus-ssr`; depois, os drivers das skills)                                                                 |
| Ferramentas                     | Cargo workspace, `rustfmt`, Clippy (limites em `clippy.toml` e `[workspace.lints]`), `cargo-machete`, Docker Compose (Postgres + MinIO), GitHub Actions                      |

## Layout do repositório

```
crates/core/src/document/     # MapDocument, Layer, conteúdo por tipo de camada, schema_version e migrações
crates/core/src/geometry/     # Pontos, retângulos, polígonos, snap no grid (unidade do mundo = 1 célula)
crates/core/src/commands/     # Comandos de edição e a pilha de undo/redo
crates/core/src/render/       # Rasterização tiny-skia (o único lugar que importa tiny-skia)
crates/core/src/export/       # PNG/JPG/WebP (o único lugar que importa image/webp)
crates/core/src/package/      # Pacote .daidalos (zip com manifest, map.json, thumbnail, assets)
crates/core/tests/golden/     # Imagens de referência da exportação
crates/api/src/<área>.rs      # Tipos da API por área (auth, maps, folders, assets, tags)
app/src/main.rs               # Raiz de composição: monta serviços e o contexto
app/src/routes/               # Telas: login, biblioteca, editor, configurações
app/src/editor/               # Viewport SVG, câmera (mundo ↔ tela), ferramentas, seleção, painéis do editor
app/src/components/           # Componentes de interface compartilhados por 2+ telas
app/src/state/                # Estado da aplicação (signals/contexto)
app/src/services/             # Repository (trait) com LocalRepository e RemoteRepository, cliente HTTP, credenciais
app/src/i18n/                 # Fluent e os arquivos .ftl
app/assets/                   # CSS (tokens do tema escuro), fontes, ícones, pacote inicial de assets (CC0)
app/assets/brand/             # Marca: daidalos-icon.svg (fonte), variação de ouro, daidalos.ico, png/ (ícones e assinatura)
server/src/main.rs            # Sobe o app: config, banco, storage, router
server/src/app/               # Monta o Router e o AppState, registra os módulos
server/src/config/            # Leitura e validação das env vars (o único lugar que lê std::env)
server/src/database/          # Pool do SQLx e transações
server/src/auth/              # Extrator AuthUser (sessão por token), rate limit do login
server/src/ports/             # Traits de I/O que não é banco (Clock, ObjectStorage, PasswordHasher, IdGenerator)
server/src/infrastructure/    # Um adaptador por porta (storage S3, argon2, relógio do sistema)
server/src/modules/<m>/       # Um módulo por área (users, sessions, maps, folders, tags, assets)
server/migrations/            # SQL das migrações (sqlx migrate)
server/tests/                 # Integração: Router real + Postgres descartável (#[sqlx::test])
xtask/                        # cargo xtask <tarefa>
infra/compose/compose.yaml    # Postgres e MinIO de desenvolvimento; serviço do server para a VPS
docs/spec.md                  # Especificação do produto (escopo, modelo, arquitetura, fases)
docs/context/                 # Memória do projeto para agentes de IA: <area>.md é o índice, <area>/ o detalhe
docs/plans/                   # Planos (fora do git): pasta do /planejamento e do /construir-tela, arquivo único do /refatorar
.claude/commands/             # /commit, /executar-plano, /atualizar-contexto, /melhorar-skills, /refatorar-server, /refatorar-app, /testar; /planejamento e /construir-tela são portas da skill planejar
.claude/skills/refatorar/          # /refatorar <alvo>: Clippy + lentes por leitura, plano em fases
.claude/skills/testar/             # /testar <alvo>: cenários do contrato → vermelho → verde → prova de que morde
.claude/skills/desenvolver-server/ # /desenvolver-server <pedido>: fatia nova do server camada por camada
.claude/skills/planejar/           # /planejamento e /construir-tela: grill, telas por dioxus-ssr, plano em pasta (README + fases)
.claude/skills/executar-plano/     # /executar-plano <plano>: ondas de sessões paralelas, portão por onda, contexto e commit no fim
.github/                      # CI (workflows/ci.yml), dependabot.yml, ISSUE_TEMPLATE/, pull_request_template.md
```

Comandos da raiz (a partir da fase 0):

- `cargo build --workspace` · `cargo check --workspace`
- `cargo test --workspace` — unit, `tests/` e doctests de todos os crates · `cargo test -p daidalos-<crate>` — um crate · `cargo test -p daidalos-<crate> <nome>` — um teste
- `cargo clippy --workspace --all-targets -- -D warnings` · `cargo fmt --all` · `cargo fmt --all --check` · `cargo machete` (dependência sem uso)
- `dx serve -p daidalos-app` — o app desktop em desenvolvimento (CLI do Dioxus)
- `docker compose -f infra/compose/compose.yaml up -d` — Postgres e MinIO de desenvolvimento · `cargo run -p daidalos-server` — a API · `sqlx migrate run --source server/migrations` — aplica as migrações no `DATABASE_URL` · `cargo run -p daidalos-server -- user create <usuário>` — cria conta
- `cargo xtask mockup <pasta das telas> [saída]` — as telas de um plano num `index.html` só, renderizadas com os componentes reais

## Grafo de crates

As setas são as dependências do `Cargo.toml`; o compilador recusa qualquer outra, então a arquitetura não depende de disciplina:

```
daidalos-core  ◄──  daidalos-api  ◄──  daidalos-app
      ▲                  ▲
      └──────────────────┴──────────  daidalos-server
```

- Regra que o app **e** o servidor precisam (geometria, validação do documento, migração do esquema, render da miniatura) → `crates/core`.
- Forma do que atravessa a rede → `crates/api`.
- App e servidor nunca dependem um do outro.

## Camadas do server

Um módulo por área em `server/src/modules/<m>/`. O papel de cada arquivo está no nome; detalhe, ordem de escrita e o que é pergunta em `.claude/skills/desenvolver-server/SKILL.md`.

| Arquivo                     | Camada                                                                                                      | Não contém                          |
| --------------------------- | ----------------------------------------------------------------------------------------------------------- | ----------------------------------- |
| `crates/api/src/<área>.rs`  | **Tipos da API**: request/response com `serde` e validação na construção                                     | regra de negócio, SQL               |
| `crates/core/src/…`         | **Valores do domínio** compartilhados (newtypes, geometria, documento): imutáveis, construtor que recusa citando o valor | I/O, relógio                        |
| `<m>/domain.rs`             | **Domínio** do módulo: tipos e regra do caso de uso (permissão, versão, limites); funções puras             | `async`, SQL, relógio, HTTP         |
| `<m>/repository.rs`         | **Repositório**: `trait <M>Repository` + `Pg<M>Repository` (SQLx); as structs `FromRow` e a conversão linha → domínio | regra de negócio, tipos da API      |
| `<m>/service.rs`            | **Serviço**: orquestra repositório + domínio + portas; persiste antes de confirmar; devolve tipo da API     | SQL, extrator do Axum               |
| `<m>/routes.rs`             | **Borda HTTP** (Axum): extrai o tipo da API e o `AuthUser`, uma chamada ao serviço, devolve status          | regra, SQL                          |
| `<m>/error.rs`              | **Erro** do módulo (`thiserror`) citando o valor e a forma esperada; `IntoResponse` traduz em status        | —                                   |
| `<m>/mod.rs`                | **Fiação**: `pub fn router() -> Router<AppState>`, registrado em `server/src/app/`                          | lógica                              |
| `server/src/ports/<x>.rs`   | **Porta**: trait de I/O que não é banco; adaptador em `server/src/infrastructure/<x>/`                      | implementação                       |

## Contexto por área (`docs/context/`)

Uma linha por **hub**; o detalhe mora no arquivo, não nesta tabela. O hub de um crate tem o nome da pasta dele (`core.md`, `api.md`, `app.md`, `server.md`) e o de uma área, o nome da pasta ou do módulo dela no código (`maps.md`, `editor.md`, `render.md`).

| Área | O que cobre | Arquivo |
| ---- | ----------- | ------- |
| Design system | Marca (asa de Dédalo, família Lorkarium), tokens de cor e fonte, componentes, moldura do editor, regras anti-template e voz; arquivos da marca em `app/assets/brand/` | [`docs/context/design-system.md`](docs/context/design-system.md) |

Área sem linha aqui ainda não tem doc: o `/atualizar-contexto` cria o hub junto com o primeiro código da área. Até lá, a referência é o `docs/spec.md`.

## Testes

- `cargo test` em todo crate, rodado da raiz. Unit no `#[cfg(test)] mod tests` do próprio arquivo (ou no `tests.rs` irmão quando o arquivo passaria de 500 linhas); testes pela API pública em `<crate>/tests/`; integração do server em `server/tests/`; fábricas e fakes em `<crate>/src/test_support.rs` (`#[cfg(test)]`) ou `<crate>/tests/support/`.
- O que é provado onde: o core em unit puro, mais os testes de imagem de referência da exportação em `crates/core/tests/golden/`; a API em unit só para o tipo com validação própria; no server, domínio e serviço em unit (sem banco, sem Axum, portas e repositório por fake nomeado) e borda, repositório, autenticação e **isolamento por dono** em integração (`#[sqlx::test]` cria um banco novo por teste num Postgres descartável, nunca o do compose); no app, estado, câmera e ferramentas do editor sem UI, e componente renderizado por `dioxus-ssr` conferindo o texto visível. Detalhe por crate em `.claude/commands/testar.md`.
- Sem meta de cobertura: a régua é a tabela de cenários do `/testar`.

## Checklist rápido antes de editar

1. Achar o crate e a área do pedido; ler o `docs/context/<área>.md` (ou a seção do `docs/spec.md`) antes de qualquer fonte.
2. Regra que o app e o servidor usam → `crates/core`. Forma de dado que atravessa a rede → `crates/api`. Permissão e caso de uso → `domain.rs` do módulo no server.
3. Server: a camada está no nome do arquivo (tabela acima); área nova = pasta em `server/src/modules/` com `router()` registrado em `server/src/app/`.
4. App: desenho do mapa no viewport (`app/src/editor/`), sempre a partir do documento; conta mundo ↔ tela só na câmera; edição só por comando do core (undo/redo); dado só pelos `services/`; tela em `app/src/routes/`.
5. Env var nova: em `server/src/config/`, no `.env.example` e recebida por parâmetro — nunca `std::env` fora de lá.
6. Mexeu no documento do mapa: `schema_version` e migração no core; mexeu no render ou na exportação: os testes de imagem de referência.
7. Antes de finalizar: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
