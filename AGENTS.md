# AGENTS.md — daidalos

Leia este arquivo **antes** de explorar ou alterar o código. O produto está descrito em [`docs/spec.md`](docs/spec.md) (editor de grids e mapas de batalha para RPG: app desktop em Dioxus, 100% local em SQLite, com instalador e atualização pelos releases do GitHub; servidor em Axum e Postgres só com contas e login; o mapa sai em PNG/JPG/WebP). O detalhe por área do que já existe fica em [`docs/context/`](docs/context/) — abra só o arquivo relevante para a tarefa. Estilo e comportamento do agente: `CLAUDE.md`.

> **Estado do repositório:** workspace criado; o layout abaixo vira real conforme as áreas nascem. Pasta que ainda não existe segue esta forma ao nascer, e o `/atualizar-contexto` corrige o que mudar. Versões: todas em `[workspace.dependencies]` do `Cargo.toml` da raiz; cada crate só declara `<crate>.workspace = true`.

## Stack

| Crate                          | Tecnologias                                                                                                                                                                  |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/core` (`daidalos-core`) | Rust puro: modelo do documento (`MapDocument`, camadas, paredes, aberturas, objetos, luzes, áreas e notas do mestre), iluminação (sombras e cena de luz), regras da biblioteca (nomes, limites, árvore de pastas), geometria, comandos de undo/redo, migração do esquema, renderizador `tiny-skia`, exportação (`image`, `webp`), texto da imagem do mestre (`ab_glyph`, fonte Hanken Grotesk embutida), validação e redução da imagem importada (`texture/`: `image`, `sha2`), pacote `.daidalos` (zip), o `.lkmap` do Lorkarium (`serde_json`, `base64`); `serde`, `uuid` (só o tipo dos ids do documento; o core não sorteia) |
| `crates/api` (`daidalos-api`)   | Tipos da API (request/response) com `serde`, `#[serde(deny_unknown_fields)]` e construtor que valida: os da biblioteca (contrato interno do app) e os de auth e health; depende só de `serde` e `daidalos-core`  |
| `app/` (`daidalos-app`)         | Dioxus 0.7 (desktop, webview), CSS com variáveis de tema (só escuro), viewport do editor em SVG, router do Dioxus, biblioteca no SQLite local (SQLx 0.9, `sqlite-bundled`, só em `services/local_library/`, migrações em `app/migrations/`), `cargo-packager-updater` (só em `services/updates/`), `rfd` (diálogos de arquivo, só em `services/textures/` e `services/export/`) e `dirs` (pasta de dados `~/.daidalos`, por `services::data_base`; o `%APPDATA%` só para migrar, no `main.rs` e em `mcp/ports.rs`), `rmcp` 3.16 e `tracing-subscriber` (o servidor MCP de `--mcp`: `rmcp` só em `mcp/`, e como cliente em `app/tests/`), `serde_json` (índice dos objetos importados), `arboard` (área de transferência, só em `services/text_clipboard.rs`), `base64` (`data:` do padrão SVG e das miniaturas de textura), `time` com `local-offset` (fuso local do relógio de parede, só em `services/wall_clock.rs`), `uuid` v7 (ids do documento e da biblioteca, só em `services/id_source.rs`), Fluent (i18n, pt-BR padrão) |
| `server/` (`daidalos-server`)   | Só contas e login (o app não fala com ele): Axum 0.8, Tokio, SQLx 0.9 + PostgreSQL 17, `argon2`, `sha2` + `rand` (token da sessão), `tracing` (JSON), migrações em `server/migrations/`, CLI de admin (`user create`, senha por `rpassword`) |
| `xtask/`                        | `cargo xtask`: ferramentas do repositório (dev, mockup das telas por `dioxus-ssr`, marca do instalador, arte dos sprites de porta e janela e as tarefas de release) |
| Ferramentas                     | Rust 1.99+ (edition 2024), Cargo workspace (resolver 3), `rustfmt`, Clippy (limites em `clippy.toml` e `[workspace.lints]`), `cargo-machete`, `dx` (build e instalador NSIS), `cargo-packager` (assinatura da atualização, só no CI), Docker Compose (Postgres do server), GitHub Actions (CI e release) |

## Layout do repositório

```
crates/core/src/document/     # MapDocument, Layer, conteúdo por tipo de camada, schema_version e migrações
crates/core/src/geometry/     # Pontos, retângulos, polígonos, caixa girada, sorteio da dispersão, snap no grid, desenho de porta e janela (opening_layout), espelho (unidade do mundo = 1 célula)
crates/core/src/lighting/     # Iluminação: o que barra a luz, polígono de visibilidade, encosto na parede e a cena de luz
crates/core/src/library/      # Regras da biblioteca: MapName/FolderName/TagName, limites, FolderTree, copy_name
crates/core/src/commands/     # Comandos de edição e a pilha de undo/redo
crates/core/src/render/       # Rasterização tiny-skia e texto (o único lugar que importa tiny-skia e ab_glyph)
crates/core/src/export/       # PNG/JPG/WebP e o .lkmap do Lorkarium em lorkarium/ (o único lugar que importa image/webp, além de texture/)
crates/core/src/texture/      # check_texture_image valida e dá o hash da imagem importada; fit_texture_image reduz a que não cabe (image, sha2)
crates/core/src/package/      # Pacote .daidalos (zip com manifest, map.json, thumbnail, assets)
crates/core/assets/fonts/     # Hanken Grotesk (OFL), a fonte da legenda da imagem do mestre
crates/core/tests/golden/     # Imagens de referência da exportação
crates/api/src/<área>.rs      # Tipos da API por área (auth, library, maps + maps/query.rs e maps/document.rs, folders, tags, trash; depois assets)
app/src/main.rs               # Raiz de composição: monta serviços e o contexto (ou, com --mcp, as portas do MCP)
app/src/mcp/                  # Servidor MCP por stdio, sem janela: portas, erro de ferramenta, esquema portátil (schema.rs) e um arquivo de ferramentas por área
app/tests/                    # Integração do app pela API pública: a sessão MCP de ponta a ponta (cliente rmcp) e os arquivos dos pacotes
app/src/routes/               # Telas: biblioteca, kits e editor, atrás da abertura do banco (library_boot.rs); configurações depois
app/src/routes/library/       # Biblioteca (rota /): barra, painel, grade, ações e diálogos (Conectar uma IA), arrastar, lixeira, aviso de atualização
app/src/editor/               # Viewport SVG, câmera (mundo ↔ tela), ferramentas, estado de edição (MapEditing), desenho, seleção e grupos, área de transferência, painéis do editor, minimapa
app/src/components/           # Componentes de interface compartilhados por 2+ telas
app/src/state/                # Estado da aplicação (signals/contexto): biblioteca, autosave do mapa, atualização, exportação e importação de kit em segundo plano, cada um com seu driver, as miniaturas (gerador) e o desenho do minimapa
app/src/services/             # Portas de I/O: LibraryRepository, local_library/ (SQLite), data_folder (a pasta ~/.daidalos e a migração do AppData), TextClipboard, updates/ (UpdateSource), WallClock, IdSource (ids), textures/ (TexturePack, TextureStore, TextureFilePicker, KitFolderPicker), objects/ (ObjectPack, ObjectStore, kits/: KitStore e importador, scatter_sets/: conjuntos da Dispersão, tags/: tags de objetos), thumbnails/ (ThumbnailStore, o cache das miniaturas), export/ (SavePicker, ExportSink, PackRenderAssets, FileRevealer), OpeningPack (sprites de porta e janela embutidos), a janela sem moldura
app/src/i18n/                 # Fluent e os arquivos .ftl
app/assets/                   # CSS (tokens do tema escuro), fontes, ícones, textures/ (10 PNGs do pacote inicial de texturas), objects/ (63 PNGs do set inicial de objetos), openings/ (7 sprites de porta e janela, gerados pelo xtask), pacote inicial de assets (CC0)
app/assets/brand/             # Marca: daidalos-icon.svg (fonte), variação de ouro, daidalos.ico, png/ (ícones e assinatura)
app/migrations/               # Migrações do banco local (SQLite); LF fixo no .gitattributes, nunca editar uma já distribuída
app/installer/                # Instalador NSIS: template, páginas (.nsh) e art/ (BMP gerado pelo xtask)
server/src/main.rs            # Sobe o server: config, banco, router (ou a CLI)
server/src/app/               # Monta o Router e o AppState, registra os módulos
server/src/config/            # Leitura e validação das env vars e do .env (o único lugar que lê std::env)
server/src/database/          # Pool do SQLx e transações
server/src/auth/              # Extrator AuthUser (sessão por token), rate limit do login
server/src/cli/               # Subcomandos do binário (user create) e a porta da senha sem eco
server/src/ports/             # Traits de I/O que não é banco (Clock, IdGenerator, PasswordHasher, SessionTokens)
server/src/infrastructure/    # Um adaptador por porta (relógio do sistema, UUID v7, argon2, token da sessão)
server/src/modules/<m>/       # Um módulo por área (health, users, sessions)
server/migrations/            # SQL das migrações (sqlx migrate)
server/tests/                 # Integração: Router real + Postgres descartável (#[sqlx::test]); fakes públicos em support/
server/Dockerfile             # Imagem do server (multi-stage); contexto do build na raiz, filtrado pelo .dockerignore
xtask/                        # cargo xtask <tarefa>
infra/compose/compose.yaml    # Postgres de desenvolvimento do server (e Garage, reservado ao storage); serviço do server (profile prod); garage.toml ao lado
docs/spec.md                  # Especificação do produto (escopo, modelo, arquitetura, fases)
docs/context/                 # Memória do projeto para agentes de IA: <area>.md é o índice, <area>/ o detalhe
docs/plans/                   # Planos (fora do git): pasta do /planejamento e do /construir-tela, arquivo único do /refatorar
.claude/commands/             # /commit, /executar-plano, /atualizar-contexto, /melhorar-skills, /refatorar-server, /refatorar-app, /testar; /planejamento e /construir-tela são portas da skill planejar
.claude/skills/refatorar/          # /refatorar <alvo>: Clippy + lentes por leitura, plano em fases
.claude/skills/testar/             # /testar <alvo>: cenários do contrato → vermelho → verde → prova de que morde
.claude/skills/desenvolver-server/ # /desenvolver-server <pedido>: fatia nova do server camada por camada
.claude/skills/planejar/           # /planejamento e /construir-tela: grill, telas por dioxus-ssr, plano em pasta (README + fases)
.claude/skills/executar-plano/     # /executar-plano <plano>: ondas de sessões paralelas, portão por onda, contexto e commit no fim
.github/                      # CI (workflows/ci.yml), release do app (workflows/release.yml), dependabot.yml, ISSUE_TEMPLATE/, pull_request_template.md
```

Comandos da raiz:

- `cargo build --workspace` · `cargo check --workspace`
- `cargo test --workspace` — unit, `tests/` e doctests de todos os crates · `cargo test -p daidalos-<crate>` — um crate · `cargo test -p daidalos-<crate> <nome>` — um teste
- `cargo clippy --workspace --all-targets -- -D warnings` · `cargo fmt --all` · `cargo fmt --all --check` · `cargo machete` (dependência sem uso)
- `dx serve -p daidalos-app` (ou `cargo xtask dev`) — o app desktop em desenvolvimento (CLI do Dioxus) · `dx build -p daidalos-app --release` e `target\dx\daidalos-app\release\windows\app\daidalos-app.exe --stress-scene` — a cena de carga com o contador de fps (o `cargo run` abre sem o tema)
- `dx bundle -p daidalos-app --release --package-types nsis` — o instalador do Windows ([`docs/context/infra.md`](docs/context/infra.md))
- Server: `docker compose -f infra/compose/compose.yaml up -d` — Postgres (5433) e Garage de desenvolvimento · `docker compose -f infra/compose/compose.yaml --profile prod up -d --build` — o mesmo com a imagem do server · `cargo run -p daidalos-server` — a API (8790) · `sqlx migrate run --source server/migrations` — aplica as migrações no `DATABASE_URL` · `cargo run -p daidalos-server -- user create <usuário> [--admin]` — cria conta (pede a senha duas vezes, sem eco)
- `cargo xtask mockup <pasta das telas> [saída]` — as telas de um plano num `index.html` só, renderizadas com os componentes reais · `cargo xtask installer-art` — a marca do instalador · `cargo xtask opening-art` — os sprites de porta e janela · `release-version`, `release-notes`, `latest-json`, `stamp-version` — usadas pelo workflow de release ([`docs/context/xtask.md`](docs/context/xtask.md))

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
| api | `daidalos-api`: um arquivo por área de tipos de request/response, serde e validação (`health` e `auth`, do server; `library`, `maps`, `folders`, `tags` e `trash`, o contrato interno da biblioteca do app) | [`docs/context/api.md`](docs/context/api.md) |
| app | `daidalos-app`: composição em `main.rs`, tema e fontes embutidas, i18n (Fluent pt-BR e formatador de número), componentes compartilhados, roteamento, atualização, texturas, objetos (set e importados, tags e conjuntos da Dispersão), miniaturas da biblioteca, minimapa, sprites de porta e janela, exportação em segundo plano e a faixa dela, kits de assets; detalhe em `app/kits.md`, `app/interface.md` (+ `app/interface-moldura.md`, os componentes da moldura do editor), `app/banco-local.md` (a biblioteca no SQLite: abertura, esquema, stores) e `app/biblioteca.md` (porta, relógio, estado, driver, telas e o aviso de atualização; ações e lixeira em `app/biblioteca-acoes.md`) | [`docs/context/app.md`](docs/context/app.md) |
| editor | `app/src/editor/`, `app/src/routes/editor.rs` e a rota `/maps/:id`: hub com um filho por assunto em `editor/`: câmera e navegação, moldura e rota, viewport, estado de edição e Camadas, desenho, pintura do chão (pincel, célula), Borracha em todas as camadas, grid, seleção e grupos, copiar e colar (área de transferência), paredes (portas, janelas, vértices), objetos (set, importados e kits), tinta e dispersão (com conjuntos salvos), tags no painel Objetos, minimapa, iluminação, exportação em imagem (botão, diálogo, área marcada), autosave, cena de carga `--stress-scene`, spike do SVG e armadilhas | [`docs/context/editor.md`](docs/context/editor.md) |
| core | `daidalos-core`: regras do crate (sem relógio nem I/O), módulos `document` (`MapDocument` schema 12, com tinta e grupo, a área de exportação, camadas de Notas do mestre, de Chão (formas, traços e células por cor ou textura, com recortes), de Paredes (portas e janelas com sprite, corte pela Borracha, espelho e ordem), de Objetos e de Iluminação, e migração), `render` (o mapa em pixels, `tiny-skia`), `export` (PNG/JPG/WebP, a imagem do mestre e a imagem pequena das miniaturas e do minimapa), `lighting` (sombras e cena de luz), `texture` (`check_texture_image`, `fit_texture_image`), `geometry` (formas, snap, caixa girada, dispersão), `commands` (comandos e `History`) e `library` (nomes, limites, `FolderTree`), valores do grid e do mundo com faixas, padrão do grid e do fundo | [`docs/context/core.md`](docs/context/core.md) |
| infra | Instalador NSIS, workflow de release (segredos e checklist), Compose do server (Postgres 17, Garage, `server` no profile `prod`), Dockerfile do server, portas e o `.env.example` | [`docs/context/infra.md`](docs/context/infra.md) |
| mcp | `app/src/mcp/`: o servidor MCP (`daidalos-app --mcp`): o diálogo "Conectar uma IA" e o trecho por IA (`AiClient`), como sobe, portas, registro de ferramentas, esquema portátil e erros, as 31 ferramentas (biblioteca, edição, catálogo, ver e exportar), parada pelo instalador e testes | [`docs/context/mcp.md`](docs/context/mcp.md) |
| server | `daidalos-server` (só contas e login): config e env vars, pool e `ping`, migrações no boot, router com log por requisição, `GET /health`; esquema do Postgres em `server/esquema.md`, auth (login, sessões, `AuthUser`, rate limit, CLI, admin inicial do `.env`) em `server/auth.md` | [`docs/context/server.md`](docs/context/server.md) |
| xtask | `cargo xtask <tarefa>`: o alias, as tarefas existentes e como acrescentar uma | [`docs/context/xtask.md`](docs/context/xtask.md) |

Área sem linha aqui ainda não tem doc: o `/atualizar-contexto` cria o hub junto com o primeiro código da área. Até lá, a referência é o `docs/spec.md`.

## Testes

- `cargo test` em todo crate, rodado da raiz. Unit no `#[cfg(test)] mod tests` do próprio arquivo (ou no `tests.rs` irmão quando o arquivo passaria de 500 linhas); testes pela API pública em `<crate>/tests/`; integração do server em `server/tests/`; fábricas e fakes em `<crate>/src/test_support.rs` (`#[cfg(test)]`) ou `<crate>/tests/support/`.
- O que é provado onde: o core em unit puro, mais os testes de imagem de referência da exportação em `crates/core/tests/golden/`; a API em unit só para o tipo com validação própria; no server, domínio e serviço em unit (sem banco, sem Axum, portas e repositório por fake nomeado) e borda, repositório, autenticação e **isolamento por dono** em integração (`#[sqlx::test]` cria um banco novo por teste num Postgres descartável, nunca o do compose); no app, estado, câmera e ferramentas do editor sem UI, banco local em SQLite (em memória, ou arquivo numa pasta temporária), e componente renderizado por `dioxus-ssr` conferindo o texto visível. Detalhe por crate em `.claude/commands/testar.md`.
- Sem meta de cobertura: a régua é a tabela de cenários do `/testar`.

## Checklist rápido antes de editar

1. Achar o crate e a área do pedido; ler o `docs/context/<área>.md` (ou a seção do `docs/spec.md`) antes de qualquer fonte.
2. Regra que o app e o servidor usam → `crates/core`. Forma de dado que atravessa a rede → `crates/api`. Permissão e caso de uso → `domain.rs` do módulo no server.
3. Server: a camada está no nome do arquivo (tabela acima); área nova = pasta em `server/src/modules/` com `router()` registrado em `server/src/app/`.
4. App: desenho do mapa no viewport (`app/src/editor/`), sempre a partir do documento; conta mundo ↔ tela só na câmera; edição só por comando do core (undo/redo); dado só pelos `services/` (a biblioteca, pelo `LibraryRepository` sobre o SQLite local); tela em `app/src/routes/`.
5. Env var nova: em `server/src/config/`, no `.env.example` e recebida por parâmetro — nunca `std::env` fora de lá.
6. Mexeu no documento do mapa: `schema_version` e migração no core; no esquema do banco local: migração nova em `app/migrations/`; no render ou na exportação: os testes de imagem de referência.
7. Antes de finalizar: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
   - O Clippy vale pelo `--workspace`: com `-p` ele pode passar e o do workspace falhar, porque as features unificadas mudam a expansão das macros (o `tracing` soma ramos à `cognitive_complexity`).
   - O checkout usa `core.autocrlf=true` e o `rustfmt.toml` pede `newline_style = "Unix"`: o `cargo fmt` (e o `--check`) converte ou acusa CRLF → LF em arquivos que você não tocou, inclusive de outra sessão. Formate só os seus (`rustfmt <arquivo>`) e devolva o CRLF dos alheios com `git checkout -- <arquivo>` quando a diferença for só o fim de linha.
