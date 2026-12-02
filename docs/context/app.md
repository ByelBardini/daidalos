# app

Hub do `daidalos-app` (Dioxus 0.7 desktop, webview). Detalhe dos componentes e das classes do tema em [`app/interface.md`](app/interface.md). Marca, cores e fontes: [`design-system.md`](design-system.md).

## Índice

| Arquivo | O que cobre |
| ------- | ----------- |
| [`app/interface.md`](app/interface.md) | Componentes compartilhados (`Icon`, `IconButton`, `PanelSection`) e os da moldura do editor (`TitleBar`, `ToolBar`, `SidePanels`, `StatusBar`), props, ícones existentes e o mapa token → classe do `theme.css` |

## Composição (`app/src/main.rs`)

- `main` monta a janela (`window_config`: "Daidalos", 1280×800, mínima 1024×640, ícone `daidalos.ico`, sem menu nativo — o `dx` 0.7 não tem chave de janela no `Dioxus.toml`) e põe o `Translator` pt-BR no contexto por `LaunchBuilder::with_context_provider`.
- `App` carrega o tema (`document::Stylesheet` com `asset!("/assets/theme.css")`) e pré-carrega a Hanken Grotesk. A tela é a `EditorScreen` (`daidalos_app::routes`): o app abre direto na moldura do editor ([`editor.md`](editor.md)); não há roteamento entre telas ainda.
- Antes da janela, `launch_scene()` passa os argumentos a `LaunchOptions::parse` (`app/src/launch_options.rs`) e põe o `SceneMode` no contexto (`with_context`); argumento desconhecido sai no `stderr` com código 2 ([`editor.md`](editor.md), cena de carga).
- `app/src/lib.rs` expõe `components`, `editor`, `i18n`, `launch_options` e `routes` como biblioteca: o binário e o `cargo xtask mockup` usam os mesmos módulos.

## Tema e fontes (`app/assets/`)

- `theme.css`: os tokens de [`cores.md`](design-system/cores.md) e [`tipografia.md`](design-system/tipografia.md) no `:root`, mais `--opacity-disabled`, `--focus-ring-*` e `--transition-fast`; `@font-face` das quatro famílias; reset mínimo; foco só em `:focus-visible`; as classes dos componentes (lista em `app/interface.md`). Nenhuma cor fora de variável.
- `fonts/`: WOFF2 variáveis (eixo `wght`) de Cinzel, Cormorant Garamond (+ itálico), Hanken Grotesk e JetBrains Mono, com os `OFL.txt`. Origem (commit do `google/fonts`) e licenças em `app/assets/CREDITS.md`; asset de terceiro novo entra lá.
- Empacotamento: o CSS vai com hash (`assets/theme-<hash>.css`) e a pasta `fonts` sem hash (`asset!(…, AssetOptions::folder())`), então o `url('fonts/…')` relativo do tema acha os arquivos. Fonte nova: arquivo em `fonts/` + `@font-face` no tema, nada no Rust.

## i18n (`app/src/i18n/`)

- O único lugar que importa `fluent-bundle`/`unic-langid`. `Translator::pt_br()` monta o bundle com os `.ftl` embutidos por `include_str!` (lista `PT_BR_SOURCES` em `mod.rs`); erro de parse ou chave repetida vira `I18nError` citando o arquivo.
- Uso: `use_translator()` num componente; `tr("chave")` e `tr_with("chave", &[("arg", MessageArg::from(140))])`. Chave inexistente devolve a própria chave e registra `tracing::warn!` com `key`.
- Isolamento bidi desligado (`set_use_isolating(false)`): o texto sai limpo no SSR e nos testes.
- Números: todo número de mensagem passa pelo formatador do bundle, que chama `i18n::number::format_number` — milhar com ponto, decimal com vírgula, menos tipográfico `−` (U+2212), metade arredondada para longe do zero (`17,25` com 1 casa → `17,3`). Casas: as naturais do valor, limitadas por `maximumFractionDigits` e completadas até `minimumFractionDigits` do `NUMBER()` da mensagem.
- `pt-BR/editor.ftl`: as chaves da moldura (`editor-*`: título, ferramentas `editor-tool-<nome>` e `-hint`, painéis, grid, rodapé) com o texto exato das telas aprovadas. Arquivo `.ftl` novo: em `pt-BR/` e na lista `PT_BR_SOURCES`.

## Testes

- `cargo test -p daidalos-app`: i18n e formatador sem UI; componentes renderizados por `dioxus-ssr` (`VirtualDom::new_with_props` + `rebuild_in_place` + `dioxus_ssr::render`) conferindo o HTML acessível.
- O log é conferido por um `Subscriber` de teste nomeado (`RecordingSubscriber` em `i18n/mod.rs`), sem `tracing-subscriber`.

## Armadilhas

- `rsx!` não tem `aria_hidden`/`focusable` no `svg`: use o atributo por string (`"aria-hidden": "true"`).
- Array de `const fn` não é promovido a `'static` num `match`: os traços dos ícones são `const` de módulo.
- O `AssetOptions::css()` do manganis 0.7.10 ignora `with_hash_suffix(false)`: não conte com nome fixo do CSS; caminho relativo a partir dele, sim.
