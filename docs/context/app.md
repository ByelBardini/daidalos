# app

Hub do `daidalos-app` (Dioxus 0.7 desktop, webview). Detalhe dos componentes e das classes do tema em [`app/interface.md`](app/interface.md). Marca, cores e fontes: [`design-system.md`](design-system.md).

## Índice

| Arquivo | O que cobre |
| ------- | ----------- |
| [`app/sessao.md`](app/sessao.md) | Roteamento (`Route`, `SessionGate`, `LoginRoute`, `SessionPorts`) e o fluxo completo da sessão; serviços da sessão (`app/src/services/`): `ServerUrl`, o contrato do `AuthApi` (`HttpAuthApi`) e do `CredentialStore` (`KeyringCredentialStore`), os fakes de teste; o estado da sessão (`app/src/state/`): `SessionPhase`, transições e efeitos, `SessionDriver` e o calendário de novas tentativas |
| [`app/biblioteca.md`](app/biblioteca.md) | Portas da biblioteca (`app/src/services/`): o transporte HTTP compartilhado (`http_transport.rs`), o contrato do `LibraryRepository` (rota por método, tabela de `LibraryFailure`) e do `RemoteLibraryRepository`, o `WallClock` (`SystemWallClock`), os fakes `ScriptedLibraryRepository` e `FixedWallClock`; o estado puro (`LibraryView`, transições, avisos, caminho e destinos de mover) e o `LibraryDriver` em `app/src/state/`; as telas (`routes/library/`: barra, painel, grade, miniatura, estados, rota `/`, menu e diálogos das ações, arrastar, lixeira) e a data relativa (`i18n/relative_time.rs`) |
| [`app/interface.md`](app/interface.md) | Componentes compartilhados (`Icon`, `IconButton`, `PanelSection` e os do formulário: `TextField`, `PasswordField`, `CheckboxField`, `PrimaryButton`, `SecondaryButton`/`TextButton`, `FormMessage`, `SearchField`), `Dialog`, `ActionMenu`, os da janela (`WindowControls`, `WindowDragRegion`) props, ícones existentes e o mapa token → classe do `theme.css` |
| [`app/interface-moldura.md`](app/interface-moldura.md) | Props e HTML dos componentes da moldura do editor (`app/src/editor/frame/`): `TitleBar`, `ToolBar`, `SidePanels`, `StyleBar`, `WallStyleBar`, `OpeningStyleBar`, `ColorPopover` (abas Cor e Textura), `LayersPanel`, `StatusBar` e o `Viewport` |

## Composição (`app/src/main.rs`)

- `main` monta a janela (`window_config`: "Daidalos", 1280×800, mínima 1024×640, ícone `daidalos.ico`, sem menu nativo, sem o menu do botão direito do navegador no release (`with_disable_context_menu(!cfg!(debug_assertions))`: no `dx serve` ele fica, para o "Inspecionar" do WebView2), com o tratador de arquivos soltos do Dioxus desligado (`with_disable_drag_drop_handler(true)`: no Windows o WebView2 engole o `drop` do HTML, o arrastar da biblioteca, enquanto ele estiver ligado) e **sem a moldura do Windows** (`with_decorations(false)`: a barra, o arrastar e os botões minimizar/maximizar/fechar são do app, por `services::use_desktop_window_chrome()` no `App` e no `StressApp`; ver [`app/interface.md`](app/interface.md)) — o `dx` 0.7 não tem chave de janela no `Dioxus.toml`) e põe o `Translator` pt-BR no contexto por `LaunchBuilder::with_context_provider`.
- Antes da janela, `session_ports()` monta `ServerUrl::from_build()`, `HttpAuthApi`, `RemoteLibraryRepository` (o mesmo endereço), `KeyringCredentialStore`, `SystemWallClock` e lê o token guardado (cofre ilegível → `None`; o driver relê e registra). Falha ao montar sai no `stderr` com código 1 (só terminal, nunca interface). As `SessionPorts` vão ao contexto por `with_context`, e nas duas cenas um `Arc<dyn IdSource>` (`UuidV7IdSource`).
- `App` (`ThemeHead` + `Router::<Route>`) chama `use_session_root(ports)`: a sessão (`Signal<SessionPhase>`, `SessionDriver`) e a biblioteca (`Signal<LibraryView>`, `LibraryDriver`, repositório, relógio) no contexto e o `launch()` disparado. As rotas passam pela guarda da sessão: sem sessão, o login; com ela, a biblioteca em `/` ([`app/biblioteca.md`](app/biblioteca.md)) e o editor do mapa em `/maps/:id` ([`editor.md`](editor.md)). Detalhe em [`app/sessao.md`](app/sessao.md).
- `ThemeHead` carrega o tema (`document::Stylesheet` com `asset!("/assets/theme.css")`) e pré-carrega a Hanken Grotesk.
- `--stress-scene` abre o `StressApp` (`ThemeHead` + `EditorScreen`): pula a guarda e não monta as portas da sessão.
- Antes da janela, `launch_scene()` passa os argumentos a `LaunchOptions::parse` (`app/src/launch_options.rs`) e põe o `SceneMode` no contexto (`with_context`); argumento desconhecido sai no `stderr` com código 2 ([`editor/cena-de-carga.md`](editor/cena-de-carga.md)).
- `app/src/lib.rs` expõe `components`, `editor`, `i18n`, `launch_options`, `routes`, `services` e `state` como biblioteca: o binário e o `cargo xtask mockup` usam os mesmos módulos.
- `app/src/state/` também guarda o autosave do mapa aberto (`MapAutosave`, `MapSaveDriver`): contrato em [`editor/salvamento.md`](editor/salvamento.md).

## Serviços (`app/src/services/`)

- Todo I/O do app atrás de trait, com fake nomeado em `app/src/test_support.rs`: o transporte HTTP (`http_transport.rs`, o único lugar que monta o cliente `reqwest`), a API do auth, o repositório da biblioteca e o relógio de parede (contrato em [`app/biblioteca.md`](app/biblioteca.md)), os ids do documento (`IdSource { layer_id, shape_id }` em `services/id_source.rs`; `UuidV7IdSource` é o único `Uuid::now_v7` do app; fake `SequentialIdSource`, `…0001`, `…0002` num contador só), o cofre do token (`keyring`, só em `services/credentials/`). Contrato em [`app/sessao.md`](app/sessao.md). A janela sem moldura (`WindowChrome`, `DesktopWindowChrome`, `use_desktop_window_chrome`) mora em `services/window_chrome.rs`, o único lugar que usa `dioxus::desktop`; contrato em [`app/interface.md`](app/interface.md). Texturas (`services/textures/`): `TexturePack` (10 `PackTexture { id, name_key, bytes, fallback }` por `include_bytes!`; `fallback` = cor média, conferida por teste contra o PNG), porta `TextureStore { import, load }` (valida por `check_texture_image`; `load` ausente = `Ok(None)`) com `LocalTextureStore` (`<dados>/daidalos/textures/<hash>`) e fake `InMemoryTextureStore`, porta `TextureFilePicker` (`pick` → `PickedTexture::{Picked, Cancelled}`) com `NativeFilePicker` (`rfd`) e fake `ScriptedFilePicker`. `dirs`, `rfd` e o `std::fs` das texturas moram só ali. Os fakes (`pub`, não `cfg(test)`) servem também aos testes de `app/tests/`. As portas são síncronas e sem `Send`: `main.rs` as põe no contexto das duas cenas por `with_context_provider` (`Arc<dyn TextureStore>` = `LocalTextureStore::in_data_dir()`, ou `InMemoryTextureStore` vazio + `warn` sem pasta de dados; `Arc<dyn TextureFilePicker>` = `NativeFilePicker`). `base64` (`data:` do padrão SVG e das miniaturas) fica em `editor/viewport/texture_defs.rs` e `editor/frame/texture_tab.rs`. Uso: [`editor/viewport.md`](editor/viewport.md) e [`editor/desenho.md`](editor/desenho.md).
- Env var **de build** `DAIDALOS_SERVER_URL` (lida por `option_env!` em `ServerUrl::from_build`, padrão `http://127.0.0.1:8790`): o endereço do server é do build, sem arquivo de config nem tela.
- O endereço **nunca** aparece em texto de interface nem em mensagem mostrada ao usuário; só no `tracing`.

## Tema e fontes (`app/assets/`)

- `theme.css`: os tokens de [`cores.md`](design-system/cores.md) e [`tipografia.md`](design-system/tipografia.md) no `:root`, mais `--opacity-disabled`, `--focus-ring-*` e `--transition-fast`; `@font-face` das quatro famílias; reset mínimo; foco só em `:focus-visible`; as classes dos componentes (lista em `app/interface.md`). Nenhuma cor fora de variável.
- `fonts/`: WOFF2 variáveis (eixo `wght`) de Cinzel, Cormorant Garamond (+ itálico), Hanken Grotesk e JetBrains Mono, com os `OFL.txt`. Origem (commit do `google/fonts`) e licenças em `app/assets/CREDITS.md`; asset de terceiro novo entra lá.
- Empacotamento: o CSS vai com hash (`assets/theme-<hash>.css`) e a pasta `fonts` sem hash (`asset!(…, AssetOptions::folder())`), então o `url('fonts/…')` relativo do tema acha os arquivos. Fonte nova: arquivo em `fonts/` + `@font-face` no tema, nada no Rust.

- `textures/`: pacote inicial de texturas, 10 PNG 256 × 256 sem emenda, gerados proceduralmente (crédito em `CREDITS.md`). Ids = nome do arquivo sem `.png`: `pedra-lisa`, `pedra-musgosa`, `laje-escura`, `tabua-de-carvalho`, `terra-batida`, `grama-curta`, `areia-fina`, `agua-rasa`, `tijolo-velho`, `cascalho`. `app/tests/texture_pack_files.rs` confere nomes, assinatura PNG e 256 × 256. O catálogo no código é `services/textures/pack.rs` (nomes `texture-<id>` em `i18n/pt-BR/editor.ftl`).

## i18n (`app/src/i18n/`)

- O único lugar que importa `fluent-bundle`/`unic-langid`. `Translator::pt_br()` monta o bundle com os `.ftl` embutidos por `include_str!` (lista `PT_BR_SOURCES` em `mod.rs`); erro de parse ou chave repetida vira `I18nError` citando o arquivo.
- Uso: `use_translator()` num componente; `tr("chave")` e `tr_with("chave", &[("arg", MessageArg::from(140))])`. Chave inexistente devolve a própria chave e registra `tracing::warn!` com `key`.
- Isolamento bidi desligado (`set_use_isolating(false)`): o texto sai limpo no SSR e nos testes.
- Números: todo número de mensagem passa pelo formatador do bundle, que chama `i18n::number::format_number` — milhar com ponto, decimal com vírgula, menos tipográfico `−` (U+2212), metade arredondada para longe do zero (`17,25` com 1 casa → `17,3`). Casas: as naturais do valor, limitadas por `maximumFractionDigits` e completadas até `minimumFractionDigits` do `NUMBER()` da mensagem.
- `pt-BR/editor.ftl`: as chaves da moldura (`editor-*`: título, ferramentas `editor-tool-<nome>` e `-hint`, painéis, grid, rodapé) com o texto exato das telas aprovadas. `pt-BR/window.ftl`: os rótulos dos controles da janela (`window-minimize`, `-maximize`, `-restore`, `-close`). `pt-BR/auth.ftl`: as chaves do login e da abertura (`auth-*`: assinatura, frase, rótulos, botões, erros de campo, falhas do auth, aviso de sessão encerrada, textos da abertura), lista em [`app/sessao.md`](app/sessao.md). `pt-BR/library.ftl`: as chaves da biblioteca (`library-*`: caminho, painel, cabeçalho, busca e ordem, grade, data de edição, estados e avisos), lista em [`app/biblioteca.md`](app/biblioteca.md). Arquivo `.ftl` novo: em `pt-BR/` e na lista `PT_BR_SOURCES`.

## Testes

- `cargo test -p daidalos-app`: i18n e formatador sem UI; componentes renderizados por `dioxus-ssr` (`VirtualDom::new_with_props` + `rebuild_in_place` + `dioxus_ssr::render`) conferindo o HTML acessível.
- O log é conferido por um `Subscriber` de teste nomeado (`i18n::recording::RecordingSubscriber`, `#[cfg(test)] pub(crate)`; `RecordingSubscriber::capture(|| ..)` devolve o resultado e os eventos), sem `tracing-subscriber`. Ele grava também o TRACE do Dioxus: filtre por `WARN`/`ERROR` ao procurar chave faltando.

## Armadilhas

- `rsx!` não tem `aria_hidden`/`focusable` no `svg`: use o atributo por string (`"aria-hidden": "true"`).
- Array de `const fn` não é promovido a `'static` num `match`: os traços dos ícones são `const` de módulo.
- O `AssetOptions::css()` do manganis 0.7.10 ignora `with_hash_suffix(false)`: não conte com nome fixo do CSS; caminho relativo a partir dele, sim.
- Macro do `tracing` conta ramos na `cognitive_complexity`, e mais com as features unificadas do workspace (o `-p daidalos-app` passa, o `--workspace` não): numa função que já tem `match`, ponha o log numa função própria (ver `log_unreachable` e `unexpected` em `services/auth_api.rs`).
