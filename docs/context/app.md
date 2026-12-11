# app

Hub do `daidalos-app` (Dioxus 0.7 desktop, webview). Detalhe dos componentes e das classes do tema em [`app/interface.md`](app/interface.md). Marca, cores e fontes: [`design-system.md`](design-system.md).

## Índice

| Arquivo | O que cobre |
| ------- | ----------- |
| [`app/biblioteca.md`](app/biblioteca.md) | Portas da biblioteca (`app/src/services/`): o contrato do `LibraryRepository`, as `LibraryFailure` e o `LibraryOpener`, o `WallClock` (`SystemWallClock`), os fakes `ScriptedLibraryRepository`, `ScriptedLibraryOpener` e `FixedWallClock`; o estado puro (`LibraryView`, transições, avisos, caminho e destinos de mover) e o `LibraryDriver` em `app/src/state/`; as telas (`routes/library/`: barra, painel, grade, miniatura, estados, rota `/`, menu e diálogos das ações, arrastar, lixeira) e a data relativa (`i18n/relative_time.rs`) |
| [`app/banco-local.md`](app/banco-local.md) | A biblioteca no SQLite do computador (`services/local_library/`): caminho `%APPDATA%\daidalos\library.db`, abertura com cópia antes de migrar, esquema, `LocalMaps` (inclui lista e busca), `LocalFolders`, `LocalTags`, `LocalTrash` e o `LocalLibraryRepository` |
| [`app/interface.md`](app/interface.md) | Componentes compartilhados (`Icon`, `IconButton`, `PanelSection` e os do formulário: `TextField`, `CheckboxField`, `PrimaryButton`, `SecondaryButton`/`TextButton`, `FormMessage`, `SearchField`), `Dialog`, `ActionMenu`, os da janela (`WindowControls`, `WindowDragRegion`) props, ícones existentes e o mapa token → classe do `theme.css` |
| [`app/interface-moldura.md`](app/interface-moldura.md) | Props e HTML dos componentes da moldura do editor (`app/src/editor/frame/`): `TitleBar`, `ToolBar`, `SidePanels`, `StyleBar`, `WallStyleBar`, `OpeningStyleBar`, `ColorPopover` (abas Cor e Textura), `LayersPanel`, `StatusBar` e o `Viewport` |

## Composição (`app/src/main.rs`)

- No release o binário não abre console (`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`).
- `main` monta a janela (`window_config`: "Daidalos", 1280×800, mínima 1024×640, ícone `daidalos.ico`, sem menu nativo, sem o menu do botão direito do navegador no release (`with_disable_context_menu(!cfg!(debug_assertions))`: no `dx serve` ele fica, para o "Inspecionar" do WebView2), com o tratador de arquivos soltos do Dioxus desligado (`with_disable_drag_drop_handler(true)`: no Windows o WebView2 engole o `drop` do HTML, o arrastar da biblioteca, enquanto ele estiver ligado) e **sem a moldura do Windows** (`with_decorations(false)`: a barra, o arrastar e os botões minimizar/maximizar/fechar são do app, por `services::use_desktop_window_chrome()` no `App` e no `StressApp`; ver [`app/interface.md`](app/interface.md)) — o `dx` 0.7 não tem chave de janela no `Dioxus.toml`) e põe o `Translator` pt-BR no contexto por `LaunchBuilder::with_context_provider`.
- Antes da janela, `library_ports()` monta `LibraryPorts { opener: LocalLibraryOpener, clock: SystemWallClock }`, que vai ao contexto por `with_context`; nas duas cenas entra um `Arc<dyn IdSource>` (`UuidV7IdSource`). Não há login nem rede.
- `App` é `ThemeHead` + `UpdateHost { LibraryBoot { Router::<Route> {} } }`. O `LibraryBoot` (`routes/library_boot.rs`) abre a biblioteca já dentro da janela: abrindo → "Abrindo a biblioteca…"; aberta → põe no contexto o `Signal<LibraryView>`, o `LibraryDriver`, o repositório e o relógio e desenha as rotas; falhou → "Não deu para abrir sua biblioteca neste computador." + "Tentar de novo". Antes de abrir, a janela sem moldura já tem a barra com a marca e os controles (`div.boot-window`).
- Rotas (`routes/mod.rs`): `/` é a biblioteca ([`app/biblioteca.md`](app/biblioteca.md)) e `/maps/:id` o editor do mapa ([`editor.md`](editor.md)).
- `ThemeHead` carrega o tema (`document::Stylesheet` com `asset!("/assets/theme.css")`) e pré-carrega a Hanken Grotesk.
- `--stress-scene` abre o `StressApp` (`ThemeHead` + `EditorScreen`): não abre o banco.
- Antes da janela, `launch_scene()` passa os argumentos a `LaunchOptions::parse` (`app/src/launch_options.rs`) e põe o `SceneMode` no contexto (`with_context`); argumento desconhecido sai no `stderr` com código 2 ([`editor/cena-de-carga.md`](editor/cena-de-carga.md)).
- `app/src/lib.rs` expõe `components`, `editor`, `i18n`, `launch_options`, `routes`, `services` e `state` como biblioteca: o binário e o `cargo xtask mockup` usam os mesmos módulos.
- `app/src/state/` também guarda o autosave do mapa aberto (`MapAutosave`, `MapSaveDriver`): contrato em [`editor/salvamento.md`](editor/salvamento.md).

## Serviços (`app/src/services/`)

- Todo I/O do app atrás de trait, com fake nomeado em `app/src/test_support.rs`: o repositório da biblioteca e o relógio de parede (contrato em [`app/biblioteca.md`](app/biblioteca.md)), os ids do documento (`IdSource { layer_id, shape_id, wall_id, opening_id, object_id, light_id, area_id }` para o documento e `{ map_id, folder_id, tag_id }` para a biblioteca, em `services/id_source.rs`; `UuidV7IdSource` é o único `Uuid::now_v7` do app; fake `SequentialIdSource`, `…0001`, `…0002` num contador só). A janela sem moldura (`WindowChrome`, `DesktopWindowChrome`, `use_desktop_window_chrome`) mora em `services/window_chrome.rs`, o único lugar que usa `dioxus::desktop`; contrato em [`app/interface.md`](app/interface.md). Texturas (`services/textures/`): `TexturePack` (10 `PackTexture { id, name_key, bytes, fallback }` por `include_bytes!`; `fallback` = cor média, conferida por teste contra o PNG), porta `TextureStore { import, load }` (valida por `check_texture_image`; `load` ausente = `Ok(None)`) com `LocalTextureStore` (`<dados>/daidalos/textures/<hash>`) e fake `InMemoryTextureStore`, porta `TextureFilePicker` (`pick` → `PickedTexture::{Picked, Cancelled}`) com `NativeFilePicker` (`rfd`) e fake `ScriptedFilePicker`. `dirs`, `rfd` e o `std::fs` das texturas moram só ali. Os fakes (`pub`, não `cfg(test)`) servem também aos testes de `app/tests/`. As portas são síncronas e sem `Send`: `main.rs` as põe no contexto das duas cenas por `with_context_provider` (`Arc<dyn TextureStore>` = `LocalTextureStore::in_data_dir()`, ou `InMemoryTextureStore` vazio + `warn` sem pasta de dados; `Arc<dyn TextureFilePicker>` = `NativeFilePicker`). `base64` (`data:` do padrão SVG e das miniaturas) fica em `editor/viewport/texture_defs.rs` e `editor/frame/texture_tab.rs`. Uso: [`editor/viewport.md`](editor/viewport.md) e [`editor/desenho.md`](editor/desenho.md).
- Banco local (`services/local_library/`, o único `sqlx` do app, migrações em `app/migrations/`): `LocalDatabase`, `LocalMaps`, `LocalFolders`, `LocalTags`, `LocalTrash`, `LocalLibraryRepository` (a porta `LibraryRepository` sobre eles), `library_path` e o `LocalLibraryOpener` ([`app/banco-local.md`](app/banco-local.md)).
- A única rede do app é a da atualização (abaixo): sem login, sem token, sem env var de servidor.

## Atualização (`services/updates/`, `state/update*.rs`)

- Porta `UpdateSource` (`Send + Sync`, no contexto como `Arc<dyn UpdateSource>`): `check` → `Option<UpdateVersion>`; `download(chunks)` → os bytes do instalador, com a assinatura já conferida, mandando um `DownloadChunk { bytes, total }` por pedaço (`bytes` é o do pedaço, não o acumulado) num `UnboundedSender`; `install(bytes)`, que no app de verdade **encerra o processo** (`exit(0)`) e roda o NSIS em `/P /R`. Erros em `UpdateFailure` (`Check`, `Download`, `Install`, `NothingFound`). Fake público: `ScriptedUpdateSource` (`announcing`, `failing_check`, `delivering`, `failing_download`, `installing`, `failing_install`; `checked()`, `installed()`).
- Adaptador `PackagerUpdateSource` (`updates/packager.rs`, o único lugar que importa `cargo-packager-updater`, 0.2.3): a lib é síncrona e roda em `spawn_blocking`. Endpoint `UPDATE_ENDPOINT` = `https://github.com/ByelBardini/daidalos/releases/latest/download/latest.json`; versão instalada = `CARGO_PKG_VERSION` do app.
- Chave pública: constante `UPDATE_PUBLIC_KEY` no mesmo arquivo, o conteúdo do `.pub` do `cargo packager signer generate`. Enquanto começar com `SUBSTITUA_`, ou no build de debug (`dx serve`), `app_update_source()` devolve uma porta que nunca acha versão.
- A 0.2.3 confere só a assinatura minisign; não compara o `version:` do comentário assinado com o do manifesto.
- `AppUpdate` (puro): `Idle` → `Available` → `Downloading { received, total }` → `Downloaded` → `Installing`; `Failed` (aceita novo download, que começa do zero); `Postponed` ("Depois", vale até fechar o app). `percent()` vai até 100 e é `None` sem `Content-Length`.
- `UpdateDriver::new(porta, Signal<AppUpdate>)`: `check` (falha só gera `warn`), `download` (não instala), `postpone`, `install` (só em `Downloaded`). O futuro do `download` tem de rodar numa tarefa que sobreviva à troca de tela.
- O `main.rs` põe o `app_update_source()` no contexto e o `UpdateHost` acima das rotas; o aviso na biblioteca e quando instalar estão em [`app/biblioteca.md`](app/biblioteca.md).

## Tema e fontes (`app/assets/`)

- `theme.css`: os tokens de [`cores.md`](design-system/cores.md) e [`tipografia.md`](design-system/tipografia.md) no `:root`, mais `--opacity-disabled`, `--focus-ring-*` e `--transition-fast`; `@font-face` das quatro famílias; reset mínimo; foco só em `:focus-visible`; as classes dos componentes (lista em `app/interface.md`). Nenhuma cor fora de variável.
- `fonts/`: WOFF2 variáveis (eixo `wght`) de Cinzel, Cormorant Garamond (+ itálico), Hanken Grotesk e JetBrains Mono, com os `OFL.txt`. Origem (commit do `google/fonts`) e licenças em `app/assets/CREDITS.md`; asset de terceiro novo entra lá.
- Empacotamento: o CSS vai com hash (`assets/theme-<hash>.css`) e a pasta `fonts` sem hash (`asset!(…, AssetOptions::folder())`), então o `url('fonts/…')` relativo do tema acha os arquivos. Fonte nova: arquivo em `fonts/` + `@font-face` no tema, nada no Rust.

- `textures/`: pacote inicial de texturas, 10 PNG 256 × 256 sem emenda, gerados proceduralmente (crédito em `CREDITS.md`). Ids = nome do arquivo sem `.png`: `pedra-lisa`, `pedra-musgosa`, `laje-escura`, `tabua-de-carvalho`, `terra-batida`, `grama-curta`, `areia-fina`, `agua-rasa`, `tijolo-velho`, `cascalho`. `app/tests/texture_pack_files.rs` confere nomes, assinatura PNG e 256 × 256. O catálogo no código é `services/textures/pack.rs` (nomes `texture-<id>` em `i18n/pt-BR/editor.ftl`).
- `objects/`: set inicial de objetos, 63 PNG RGBA vistos de cima, 200 px por célula, gerados proceduralmente (crédito em `CREDITS.md`). Id = nome do arquivo sem `.png`; tamanho 1×1 célula salvo o indicado (largura×altura). `app/tests/object_pack_files.rs` confere a lista, o tamanho e o canal alfa.
  - `masmorra`: `barril`, `bau`, `caixote`, `mesa-de-pedra` 2×1, `sarcofago` 1×2, `altar` 2×1, `estatua`, `pilar`, `braseiro`, `ossos`, `caveira`, `entulho`, `tocha` (de parede; a chapa fica no lado de cima)
  - `taverna`: `mesa-redonda`, `mesa-comprida` 3×1, `cadeira`, `banco` 2×1, `cama` 1×2, `estante` 2×1, `balcao` 3×1, `lareira` 2×1, `tapete` 3×2, `caneca`, `vela`, `tonel-deitado` 2×1, `prato-de-comida`, `mesa-larga` 3×2
  - `natureza`: `arvore` 2×2, `pinheiro` 2×2, `arbusto`, `pedregulho`, `pedra-pequena`, `tronco-caido` 3×1, `toco`, `cogumelos`, `flores`, `moita`, `vitoria-regia`, `galhos`
  - `acampamento`: `fogueira`, `barraca` 2×2, `saco-de-dormir` 1×2, `mochila`, `lenha`, `caldeirao`, `carroca` 2×3, `suporte-de-armas` 2×1, `lanterna`, `saco`, `corda`, `alvo-de-treino`
  - `cidade`: `poco` 2×2, `barraca-de-feira` 3×2, `banca-de-peixe` 2×1, `fonte` 3×3, `poste`, `placa`, `barco-a-remo` 2×4, `ancora`, `rede`, `caixas-empilhadas`, `bebedouro` 2×1, `canteiro` 2×1
- Serviços de objetos (`services/objects/`): `ObjectPack` (`all`, `find`, `find_id`) é o catálogo dos 63 embutidos (`PackObject`: id, `ObjectTheme` `Dungeon`/`Tavern`/`Nature`/`Camp`/`City`, chave `object-<id>`, ainda sem texto no `.ftl`, largura e altura, `size()`, bytes). A porta `ObjectStore` (`import(bytes, name, width_cells)`, `list`, `load(hash)`; no contexto como `Arc<dyn ObjectStore>`) valida com `check_texture_image`, nome não vazio e largura `MIN_UPLOAD_WIDTH..=MAX_UPLOAD_WIDTH` (0,25..=20); a altura sai da proporção e tem de caber em 0,1..=40. Reimportar o mesmo conteúdo atualiza nome e tamanho. `LocalObjectStore` grava `<dados>/daidalos/objects/<hash>` e `index.json` (índice corrompido é erro e nada é sobrescrito); `InMemoryObjectStore` é o fake. O diálogo de arquivo é o `TextureFilePicker`.

## i18n (`app/src/i18n/`)

- O único lugar que importa `fluent-bundle`/`unic-langid`. `Translator::pt_br()` monta o bundle com os `.ftl` embutidos por `include_str!` (lista `PT_BR_SOURCES` em `mod.rs`); erro de parse ou chave repetida vira `I18nError` citando o arquivo.
- Uso: `use_translator()` num componente; `tr("chave")` e `tr_with("chave", &[("arg", MessageArg::from(140))])`. Chave inexistente devolve a própria chave e registra `tracing::warn!` com `key`.
- Isolamento bidi desligado (`set_use_isolating(false)`): o texto sai limpo no SSR e nos testes.
- Números: todo número de mensagem passa pelo formatador do bundle, que chama `i18n::number::format_number` — milhar com ponto, decimal com vírgula, menos tipográfico `−` (U+2212), metade arredondada para longe do zero (`17,25` com 1 casa → `17,3`). Casas: as naturais do valor, limitadas por `maximumFractionDigits` e completadas até `minimumFractionDigits` do `NUMBER()` da mensagem.
- `pt-BR/editor.ftl`: as chaves da moldura (`editor-*`: título, ferramentas `editor-tool-<nome>` e `-hint`, painéis, grid, rodapé) com o texto exato das telas aprovadas. `pt-BR/window.ftl`: os rótulos dos controles da janela (`window-minimize`, `-maximize`, `-restore`, `-close`). `pt-BR/library.ftl`: as chaves da biblioteca (`library-*`: caminho, painel, cabeçalho, busca e ordem, grade, data de edição, estados e avisos), lista em [`app/biblioteca.md`](app/biblioteca.md). Arquivo `.ftl` novo: em `pt-BR/` e na lista `PT_BR_SOURCES`.

## Testes

- `cargo test -p daidalos-app`: i18n e formatador sem UI; componentes renderizados por `dioxus-ssr` (`VirtualDom::new_with_props` + `rebuild_in_place` + `dioxus_ssr::render`) conferindo o HTML acessível.
- O log é conferido por um `Subscriber` de teste nomeado (`i18n::recording::RecordingSubscriber`, `#[cfg(test)] pub(crate)`; `RecordingSubscriber::capture(|| ..)` devolve o resultado e os eventos), sem `tracing-subscriber`. Ele grava também o TRACE do Dioxus: filtre por `WARN`/`ERROR` ao procurar chave faltando.

## Armadilhas

- `rsx!` não tem `aria_hidden`/`focusable` no `svg`: use o atributo por string (`"aria-hidden": "true"`).
- Array de `const fn` não é promovido a `'static` num `match`: os traços dos ícones são `const` de módulo.
- O `AssetOptions::css()` do manganis 0.7.10 ignora `with_hash_suffix(false)`: não conte com nome fixo do CSS; caminho relativo a partir dele, sim.
- Macro do `tracing` conta ramos na `cognitive_complexity`, e mais com as features unificadas do workspace (o `-p daidalos-app` passa, o `--workspace` não): numa função que já tem `match`, ponha o log numa função própria (ver `query_failed` em `services/local_library/mod.rs`).
