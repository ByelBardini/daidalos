# AGENTS.md — daidalos

Leia este arquivo **antes** de explorar ou alterar o código. O produto está descrito em [`docs/spec.md`](docs/spec.md) (editor de grids e mapas de batalha para RPG: app desktop em Dioxus, servidor em Axum, Postgres e S3, exportação em PNG/JPG/WebP). O detalhe por área do que já existe fica em [`docs/context/`](docs/context/) — abra só o arquivo relevante para a tarefa. Estilo e comportamento do agente: `CLAUDE.md`.

> **Estado do repositório:** workspace criado; o layout abaixo vira real conforme as áreas nascem. Pasta que ainda não existe segue esta forma ao nascer, e o `/atualizar-contexto` corrige o que mudar. Versões: todas em `[workspace.dependencies]` do `Cargo.toml` da raiz; cada crate só declara `<crate>.workspace = true`.

## Stack

| Crate                          | Tecnologias                                                                                                                                                                  |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/core` (`daidalos-core`) | Rust puro: modelo do documento (`MapDocument`, camadas, paredes, aberturas, objetos, luzes e áreas), iluminação (sombras e cena de luz), regras da biblioteca (nomes, limites, árvore de pastas), geometria, comandos de undo/redo, migração do esquema, renderizador `tiny-skia`, exportação (`image`, `webp`), validação da imagem de textura importada (`texture/`: `image`, `sha2`), pacote `.daidalos` (zip); `serde`, `uuid` (só o tipo dos ids do documento; o core não sorteia) |
| `crates/api` (`daidalos-api`)   | Tipos da API (request/response) com `serde`, `#[serde(deny_unknown_fields)]` e construtor que valida; depende só de `serde` e `daidalos-core`                                |
| `app/` (`daidalos-app`)         | Dioxus 0.7 (desktop, webview), CSS com variáveis de tema (só escuro), viewport do editor em SVG, router do Dioxus (guarda da sessão), cliente HTTP `reqwest` (rustls), `keyring` (token no cofre do sistema), `rfd` (diálogo de arquivo, só em `services/textures/`) e `dirs` (pasta de dados, só em `services/textures/` e `services/objects/`), `serde_json` (índice dos objetos importados), `base64` (`data:` do padrão SVG e das miniaturas de textura), `time` com `local-offset` (fuso local do relógio de parede, só em `services/wall_clock.rs`), `uuid` v7 (ids do documento, só em `services/id_source.rs`), Fluent (i18n, pt-BR padrão) |
| `server/` (`daidalos-server`)   | Axum 0.8, Tokio, SQLx 0.9 + PostgreSQL 17, `aws-sdk-s3` (Garage no dev), `argon2`, `sha2` + `rand` (token da sessão), `serde_json` (documento jsonb como texto), `tracing` (JSON), migrações em `server/migrations/`, CLI de admin (`user create`, senha por `rpassword`)                       |
| `xtask/`                        | `cargo xtask`: ferramentas do repositório (mockup das telas por `dioxus-ssr`; depois, os drivers das skills)                                                                 |
| Ferramentas                     | Rust 1.99+ (edition 2024), Cargo workspace (resolver 3), `rustfmt`, Clippy (limites em `clippy.toml` e `[workspace.lints]`), `cargo-machete`, Docker Compose (Postgres + Garage), GitHub Actions                      |

## Layout do repositório

```
crates/core/src/document/     # MapDocument, Layer, conteúdo por tipo de camada, schema_version e migrações
crates/core/src/geometry/     # Pontos, retângulos, polígonos, caixa girada, sorteio da dispersão, snap no grid (unidade do mundo = 1 célula)
crates/core/src/lighting/     # Iluminação: o que barra a luz, polígono de visibilidade, encosto na parede e a cena de luz
crates/core/src/library/      # Regras da biblioteca: MapName/FolderName/TagName, limites, FolderTree, copy_name
crates/core/src/commands/     # Comandos de edição e a pilha de undo/redo
crates/core/src/render/       # Rasterização tiny-skia (o único lugar que importa tiny-skia)
crates/core/src/export/       # PNG/JPG/WebP (o único lugar que importa image/webp, além de texture/)
crates/core/src/texture/      # check_texture_image: valida e dá o hash da imagem de textura importada (image, sha2)
crates/core/src/package/      # Pacote .daidalos (zip com manifest, map.json, thumbnail, assets)
crates/core/tests/golden/     # Imagens de referência da exportação
crates/api/src/<área>.rs      # Tipos da API por área (auth, library, maps + maps/query.rs e maps/document.rs, folders, tags, trash; depois assets)
app/src/main.rs               # Raiz de composição: monta serviços e o contexto
app/src/routes/               # Telas: login, biblioteca, editor, configurações
app/src/routes/library/       # Biblioteca (rota /): barra, painel, grade, ações e diálogos, arrastar, lixeira
app/src/editor/               # Viewport SVG, câmera (mundo ↔ tela), ferramentas, estado de edição (MapEditing), desenho, seleção, painéis do editor
app/src/components/           # Componentes de interface compartilhados por 2+ telas
app/src/state/                # Estado da aplicação (signals/contexto): sessão, biblioteca e autosave do mapa, cada um com seu driver
app/src/services/             # Portas de I/O: transporte HTTP, AuthApi, LibraryRepository (RemoteLibraryRepository), WallClock, IdSource (ids do documento), textures/ (TexturePack, TextureStore, TextureFilePicker), objects/ (ObjectPack, ObjectStore), credenciais, a janela sem moldura
app/src/i18n/                 # Fluent e os arquivos .ftl
app/assets/                   # CSS (tokens do tema escuro), fontes, ícones, textures/ (10 PNGs do pacote inicial de texturas), objects/ (63 PNGs do set inicial de objetos), pacote inicial de assets (CC0)
app/assets/brand/             # Marca: daidalos-icon.svg (fonte), variação de ouro, daidalos.ico, png/ (ícones e assinatura)
server/src/main.rs            # Sobe o app: config, banco, storage, router
server/src/app/               # Monta o Router e o AppState, registra os módulos
server/src/config/            # Leitura e validação das env vars e do .env (o único lugar que lê std::env)
server/src/database/          # Pool do SQLx e transações
server/src/auth/              # Extrator AuthUser (sessão por token), rate limit do login
server/src/cli/               # Subcomandos do binário (user create) e a porta da senha sem eco
server/src/ports/             # Traits de I/O que não é banco (Clock, IdGenerator, PasswordHasher, SessionTokens; depois ObjectStorage)
server/src/infrastructure/    # Um adaptador por porta (relógio do sistema, UUID v7, argon2, token da sessão; depois storage S3)
server/src/modules/<m>/       # Um módulo por área (health, users, sessions, folders, maps, tags, trash; depois assets)
server/migrations/            # SQL das migrações (sqlx migrate)
server/tests/                 # Integração: Router real + Postgres descartável (#[sqlx::test]); fakes públicos em support/
server/Dockerfile             # Imagem do server (multi-stage); contexto do build na raiz, filtrado pelo .dockerignore
xtask/                        # cargo xtask <tarefa>
infra/compose/compose.yaml    # Postgres e Garage de desenvolvimento; serviço do server (profile prod); garage.toml ao lado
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

Comandos da raiz:

- `cargo build --workspace` · `cargo check --workspace`
- `cargo test --workspace` — unit, `tests/` e doctests de todos os crates · `cargo test -p daidalos-<crate>` — um crate · `cargo test -p daidalos-<crate> <nome>` — um teste
- `cargo clippy --workspace --all-targets -- -D warnings` · `cargo fmt --all` · `cargo fmt --all --check` · `cargo machete` (dependência sem uso)
- `dx serve -p daidalos-app` — o app desktop em desenvolvimento (CLI do Dioxus) · `dx build -p daidalos-app --release` e `target\dx\daidalos-app\release\windows\app\daidalos-app.exe --stress-scene` — a cena de carga com o contador de fps (o `cargo run` abre sem o tema)
- `cargo xtask dev` — tudo de uma vez: `.env`, Postgres (5433) e Garage, a API (8790, log em `target/dev/server.log`) e o app (`dx serve`) · `docker compose -f infra/compose/compose.yaml up -d` — só Postgres e Garage de desenvolvimento · `docker compose -f infra/compose/compose.yaml --profile prod up -d --build` — o mesmo com a imagem do server · `cargo run -p daidalos-server` — a API · `sqlx migrate run --source server/migrations` — aplica as migrações no `DATABASE_URL` · `cargo run -p daidalos-server -- user create <usuário> [--admin]` — cria conta (pede a senha duas vezes, sem eco)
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
- Toda aresta do grafo já está declarada, mesmo sem uso; a que o código ainda não usa fica em `[package.metadata.cargo-machete] ignored` do `Cargo.toml` do crate. Quem passa a usar a aresta tira o nome da lista (lista vazia → apaga a seção), senão o `cargo machete` do CI não vê dependência morta.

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
| api | `daidalos-api`: um arquivo por área de tipos de request/response, serde e validação (`health`, `auth` e os da biblioteca: `library`, `maps`, `folders`, `tags`, `trash`) | [`docs/context/api.md`](docs/context/api.md) |
| app | `daidalos-app`: composição em `main.rs`, tema e fontes embutidas, i18n (Fluent pt-BR e formatador de número), componentes compartilhados, roteamento, guarda da sessão, texturas e objetos (set e importados); detalhe em `app/interface.md` (+ `app/interface-moldura.md`, os componentes da moldura do editor), `app/sessao.md` (serviços, estado, telas e rotas da sessão) e `app/biblioteca.md` (repositório, relógio, estado, driver e telas da biblioteca e da lixeira) | [`docs/context/app.md`](docs/context/app.md) |
| editor | `app/src/editor/`, `app/src/routes/editor.rs` e a rota `/maps/:id`: hub com um filho por assunto em `editor/`: câmera e navegação, moldura e rota, viewport, estado de edição e Camadas, desenho, pintura do chão (pincel, célula, borracha), seleção, paredes (portas, janelas, vértices), objetos e dispersão, iluminação, autosave, cena de carga `--stress-scene`, spike do SVG e armadilhas | [`docs/context/editor.md`](docs/context/editor.md) |
| core | `daidalos-core`: regras do crate (sem relógio nem I/O), módulos `document` (`MapDocument` schema 8 com camadas de Chão (formas, traços e células por cor ou textura, com recortes), de Paredes (portas e janelas), de Objetos e de Iluminação, e migração), `lighting` (sombras e cena de luz), `texture` (`check_texture_image`), `geometry` (formas, snap, caixa girada, dispersão), `commands` (comandos e `History`) e `library` (nomes, limites, `FolderTree`), valores do grid e do mundo com faixas, padrão do grid e do fundo | [`docs/context/core.md`](docs/context/core.md) |
| infra | Compose (Postgres 17, Garage e o bucket, `server` no profile `prod`), Dockerfile do server, portas, credenciais e o `.env.example` | [`docs/context/infra.md`](docs/context/infra.md) |
| server | `daidalos-server`: config e env vars, pool e `ping`, migrações no boot, router com log por requisição, `GET /health`; esquema do Postgres em `server/esquema.md`, auth (login, sessões, `AuthUser`, rate limit, CLI, admin inicial do `.env`) em `server/auth.md`, `/folders`, `/tags`, `/trash` e o expurgo da lixeira em `server/biblioteca.md`, `/maps` (salvar o documento com `doc_version`) em `server/maps.md` | [`docs/context/server.md`](docs/context/server.md) |
| xtask | `cargo xtask <tarefa>`: o alias, as tarefas existentes e como acrescentar uma | [`docs/context/xtask.md`](docs/context/xtask.md) |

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
   - O Clippy vale pelo `--workspace`: com `-p` ele pode passar e o do workspace falhar, porque as features unificadas mudam a expansão das macros (o `tracing` soma ramos à `cognitive_complexity`).
   - O checkout usa `core.autocrlf=true` e o `rustfmt.toml` pede `newline_style = "Unix"`: o `cargo fmt` (e o `--check`) converte ou acusa CRLF → LF em arquivos que você não tocou, inclusive de outra sessão. Formate só os seus (`rustfmt <arquivo>`) e devolva o CRLF dos alheios com `git checkout -- <arquivo>` quando a diferença for só o fim de linha.
