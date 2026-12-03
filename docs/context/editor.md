# editor

Hub do editor de mapas no app (`app/src/editor/`): a câmera, as ferramentas, a moldura e o viewport SVG (grid, pan e zoom). A tela que junta tudo é `app/src/routes/editor.rs`; os componentes da moldura (props e HTML) estão em [`app/interface.md`](app/interface.md). Composição do app, tema e i18n: [`app.md`](app.md). Valores do mundo (`WorldPoint`, `CellCoord`, `PixelsPerCell`): [`core.md`](core.md).

## Regra

- A conta mundo ↔ tela mora **só** em `app/src/editor/camera.rs`. Viewport, ferramentas e painéis pedem a conversão à `Camera`; nunca multiplicam por pixels por célula por conta própria.
- O mundo é medido em células (unidade do mundo = 1 célula); a tela, em pixels a partir do canto superior esquerdo do viewport.
- Zoom: `PixelsPerCell` do core, faixa **10..=400** px por célula; **100 % = 70 px** (`PixelsPerCell::DEFAULT`).

## Câmera (`app/src/editor/camera.rs`)

| Tipo | O que é |
| ---- | ------- |
| `Camera` | `origin: WorldPoint` (o ponto do mundo no canto superior esquerdo do viewport) + `zoom: PixelsPerCell`. `Copy`; `new(origin, zoom)` (`const`), `origin()`, `zoom()` |
| `ScreenPoint` | Pixel da tela, finito: `new(x, y) -> Result`, `x()`, `y()` |
| `ScreenDelta` | Arrasto em pixels, finito: `new(x, y) -> Result` |
| `ViewportSize` | Largura e altura finitas e `>= 0`: `new(width, height) -> Result` |
| `CellRange` | Faixa de células, as duas pontas incluídas: `first()`, `last()` |
| `CameraError` | `InvalidZoomFactor { factor }`, `NonFiniteScreen { x, y }`, `InvalidViewport { width, height }`, `World(WorldError)` (estouro de `f32` ou célula fora de `i32`) |

Operações:

- `world_to_screen(WorldPoint) -> Result<ScreenPoint>` = `(mundo − origin) × zoom`; `screen_to_world(ScreenPoint) -> Result<WorldPoint>` = `origin + tela ÷ zoom`.
- `pan_by(&mut self, ScreenDelta) -> Result<()>`: o conteúdo acompanha o arrasto, então a origem anda ao contrário (`(-140, 70)` a 70 px → origem `(2, -1)`).
- `zoom_at(&mut self, cursor: ScreenPoint, factor: f32) -> Result<()>`: multiplica o zoom, trava na faixa (`PixelsPerCell::clamped`) e recalcula a origem para o ponto do mundo sob o cursor ficar sob o cursor (a roda do mouse). `factor` `NaN`, infinito, `0` ou negativo → `InvalidZoomFactor` citando o valor.
- `visible_cells(ViewportSize) -> Result<CellRange>`: da célula que contém a origem à que contém o canto inferior direito (célula vista em parte conta). `956×718` a 70 px com origem `(0, 0)` → `(0, 0)..=(13, 10)`.
- `zoom_percent() -> f32`: `zoom ÷ 70 × 100` (17,5 px → 25 %).
- Erro não muda a câmera: `pan_by` e `zoom_at` só gravam depois de tudo validado.

## Ferramentas (`app/src/editor/tool.rs`)

`EditorTool` (padrão `Select`), na ordem da barra, com os separadores antes de Parede e de Objeto (`starts_group()`):

| Ferramenta | Atalho | Chave Fluent |
| ---------- | ------ | ------------ |
| `Select` | V | `editor-tool-select` |
| `PaintCell` | — | `editor-tool-paint-cell` |
| `TextureBrush` | B | `editor-tool-texture-brush` |
| `Fill` | G | `editor-tool-fill` |
| `Eraser` | E | `editor-tool-eraser` |
| `Wall` | W | `editor-tool-wall` |
| `Door` | D | `editor-tool-door` |
| `Object` | O | `editor-tool-object` |
| `Scatter` | — | `editor-tool-scatter` |
| `Note` | — | `editor-tool-note` |

- `EditorTool::ALL`, `shortcut() -> Option<char>` (maiúscula), `icon()`, `name_key()`, `hint_key()` (`<chave>-hint`, a dica do rodapé).
- `from_shortcut(char)` sem diferença de maiúscula; `from_key_press(&Key, Modifiers)` recusa Ctrl, Alt e Meta (são de outros atalhos, Ctrl+Z desfaz) e aceita Shift.
- Nesta base a ferramenta só muda o destaque, o tooltip e a dica; a ação no viewport chega com o documento do mapa.

## Moldura (`app/src/editor/frame/` + `app/src/routes/editor.rs`)

- `EditorScreen` (em `routes/editor.rs`, reexportado por `routes`) é a grade `52px 1fr 272px` × `48px 1fr 32px`: `TitleBar` e `StatusBar` ocupam a linha inteira; no meio, `ToolBar`, o viewport (`main.editor-viewport` com o SVG do mapa) e `SidePanels`. Props (todas com padrão): `path: Vec<TitleCrumb>` (vai para a `TitleBar`), `document: Option<MapDocument>` (fundo e grid do viewport e do painel Grid; sem ele, `GridSettings::default()` e `MAP_BACKGROUND_DEFAULT`) e `overlay: Option<Element>` (toma o lugar do SVG dentro do `main`, num `div.editor-state` centralizado). A `EditorRoute` a monta; a cena de carga abre direto nela, sem props.
- Estado: `Signal<EditorTool>` da ferramenta ativa e `Signal<bool>` do tooltip aberto. Clique escolhe a ferramenta e fecha o tooltip; o atalho escolhe e abre o tooltip da ativa (nome + `kbd` do atalho); qualquer outra tecla o fecha.
- Teclado: a moldura (`div.editor-frame`, `tabindex="-1"`) pega o foco no `onmounted` e em qualquer clique dentro dela, e o `onkeydown` dela recebe as teclas que sobem dos botões. Tab percorre as ferramentas com o foco em ouro.
- O painel Grid mostra o grid do documento (sem documento, `GridSettings::default()`), só leitura, formatado pelo i18n.
- Caminho na barra: `TitleBar { path: Vec<TitleCrumb { label, on_select: Option<EventHandler<()>> }> }`. O último nível é o mapa (`span.title-bar__map`); os outros, `span.title-bar__library` com um `a href="#"` quando têm `on_select` (o clique faz `prevent_default` e chama o handler). Sem `path`, "Biblioteca / Mapa sem nome" como antes.
- Conta na barra de título: com a sessão no contexto (`Signal<SessionPhase>` em `SignedIn` + `SessionDriver`), a `TitleBar` recebe `TitleBarAccount { username, on_sign_out }` e mostra, depois de desfazer/refazer, `div.title-bar__account` com `span.title-bar__user` e o `IconButton` `LogOut` (`aria-label` "Sair da conta <usuário>", chave `editor-sign-out`). O clique roda `driver.sign_out()`. Sem sessão no contexto (cena de carga, mockup, testes), sem conta. Na janela sem moldura, a mesma barra leva a área de arrastar (`WindowDragRegion`, depois do caminho) e os controles da janela (`WindowControls`, colados à direita depois do Sair), ver [`app/interface.md`](app/interface.md).

## Rota `/maps/:id` (`app/src/routes/editor/open_map.rs`, `daidalos_app::routes::EditorRoute`)

- `EditorRoute { id }` lê `GET /maps/:id` por um `use_resource` (reativo ao `id`) com o `Arc<dyn LibraryRepository>` e o token do `SessionDriver` do contexto. O documento é só leitura: salvar e autosave são do plano do editor.
- Estados: lendo → `overlay` "Abrindo o mapa…" (`p.library-state__text`, `role="status"`); pronto → `document` do `MapResponse`; `NotFound` (apagado, na lixeira ou de outro dono) → "Este mapa não está mais aqui" / "Ele foi apagado ou movido para a lixeira." / "Voltar à biblioteca" (`SecondaryButton`, abre a raiz); `Offline` → "Sem conexão com o servidor. Confira sua internet e tente de novo.", outra falha → "Algo deu errado do nosso lado. Tente de novo em instantes.", ambas em `FormMessage` de erro com "Tentar de novo" (`restart` do recurso); `Unauthenticated` → `SessionDriver::expire()` (a guarda leva ao login com "Sua sessão terminou").
- Caminho: `folder_path` da `LibraryView` do contexto (as pastas já lidas pela biblioteca) até a pasta do mapa, mais o nome. Antes da resposta, a pasta e o nome vêm do mapa na lista da vista; sem ele, o último nível diz "Abrindo…" (erro: "Mapa indisponível"); no 404, "Mapa não encontrado" e só a "Biblioteca". Clique num nível → `driver.open(lugar)` por `spawn_forever` (a tarefa sobrevive ao editor desmontar) + `navigator().push(Route::Library {})`.
- Textos no `editor.ftl` (`editor-map-*`, `editor-crumb-*`, `editor-back-to-library`); `.editor-state` no `theme.css`.

## Viewport (`app/src/editor/viewport.rs`)

- `Viewport { camera, size, grid, background (padrão MAP_BACKGROUND_DEFAULT, #d9cfb8), scene }` desenha o `<svg>` dentro do `main.editor-viewport`: o `rect` do fundo com `background`, o grid num `<path>` só e a cruz de origem (14 px de braço a braço, fixa na tela, em `--color-guide`).
- Culling: `grid_path(camera, size, grid) -> Result<String, CameraError>` pega `camera.visible_cells(size)` e escreve uma linha por borda de célula visível (`M… V…` verticais, depois `M… H…` horizontais), de ponta a ponta das células visíveis. A borda à esquerda/acima de uma origem fracionária fica de fora (está fora da tela). `956×718` a 70 px com origem `(0, 0)` → 14 verticais e 11 horizontais; a 10 px → 96 e 72 (colunas inteiras + 1). Grid invisível → caminho vazio.
- `grid_stroke_width(camera, grid)` = espessura em células × zoom, mínimo 0,5 px (0,02 a 70 px = 1,4 px). Pontilhado: `stroke-dasharray` "largura 2×largura".
- `origin_cross_path(camera)`, `cell_under(camera, ScreenPoint) -> Result<CellCoord>` (o rodapé), `screen_point_from(f64, f64)` e `viewport_size_from(f64, f64)` (o `f64` dos eventos do Dioxus → `f32` da câmera; fora de `f32` vira erro), `wheel_pixels(WheelDelta)` (linha = 40 px, página = 800 px).
- Erro da câmera ao desenhar → `tracing::warn!` e só o fundo; nunca `panic`.

## Pan e zoom (`app/src/editor/pan_gesture.rs` + `routes/editor.rs`)

- `PanGesture` (pura, `Copy`): `press_space`/`release_space`, `press_button(MouseButton, ScreenPoint) -> bool` (começou), `release_button`, `cancel_drag`, `move_to(ScreenPoint) -> Result<Option<ScreenDelta>>`, `is_dragging`, `is_space_held`. Botão do meio (`MouseButton::Auxiliary`) arrasta sempre; o esquerdo só com espaço; soltar o espaço encerra só o arraste que ele começou; soltar outro botão não encerra.
- `is_pan_key(&Key)` = espaço. `wheel_zoom_factor(delta_y_px) = 2^(−delta/500)` (giro para cima aproxima; giros opostos se anulam; teto de ±1000 px por evento; `NaN` → 1).
- Ligação (`EditorScreen` + `ViewportPane` privado): `ViewState { camera, size, pan, cursor }` de sinais. O `onkeydown`/`onkeyup` da moldura tratam o espaço antes da troca de ferramenta (com `prevent_default`, para o espaço não apertar o botão em foco). No `main`: `onresize` (content box) → `ViewportSize`; `onmousedown` (`prevent_default` quando começa arraste: o botão do meio abriria a rolagem automática); `onmousemove` → `pan_by` + célula sob o cursor; `onmouseup`; `onmouseleave` encerra o arraste e esvazia a célula; `onwheel` → `zoom_at(cursor, fator)` (a câmera trava em 10..=400). Classe `--pan-ready`/`--panning` troca o cursor.
- Rodapé: `StatusBar { tool, cursor: (view.cursor)(), zoom_percent: camera.zoom_percent(), frame_rate }`.

## Cena de carga (`--stress-scene`)

O spike da spec §3: protocolo, números e decisão (**o SVG fica**) em [`editor/spike-svg.md`](editor/spike-svg.md).

- `app/src/launch_options.rs`: `LaunchOptions::parse(args)` recebe os argumentos do `main.rs` (o primeiro, o nome do programa, fica de fora). `--stress-scene` → `SceneMode::Stress`; qualquer outro → `LaunchOptionsError::UnknownArgument` ("unknown argument `--x`, expected one of: --stress-scene"), e o `main` sai com código 2 antes da janela. O `main` põe o `SceneMode` no contexto (`with_context`); o `EditorScreen` lê com `try_consume_context` (sem ele, `Normal`), então `VirtualDom::new(EditorScreen)` continua valendo.
- `app/src/editor/stress_scene.rs`: `StressScene::generate(seed)` com PRNG próprio (Park–Miller, sem crate): 3.000 `StressObject { cell, color }` em `0..200` e 300 `StressWall { corners }` (2 a 4 cantos em `0..=200`, trechos ortogonais de 2 a 6 células). Mesma semente, mesma cena. `STRESS_SCENE_SEED = 7`; as cores do mockup são constantes `Color::rgb`.
- `app/src/editor/viewport/stress_layer.rs` (submódulo do viewport, reexportado por ele): `visible_objects` (um `ObjectRect` por objeto cuja célula está em `visible_cells`), `wall_path` (as paredes cuja caixa toca as células visíveis, `M…L…` pelos cantos), `wall_stroke_width` (0,25 célula × zoom). O `Viewport` desenha `g.stress-scene` entre o fundo e o grid só com `scene: Some(Rc<StressScene>)`.
- `app/src/editor/fps_meter.rs`: `FrameMeter` (janela de 120 intervalos, `record` recusa negativo ou não finito), `FrameStats` (mediana, p95 pelo posto mais próximo, `fps() = 1000 ÷ mediana`) e `FrameRateReadout { Off, Waiting, Measured }`. `collect_frame_times(meter)` roda um laço de `requestAnimationFrame` por `document::eval`, recebe lotes a cada 250 ms (`dioxus.send`) e loga mediana e p95 a cada segundo. Só é chamado na cena de carga (`use_future` no `StressState` de `routes/editor.rs`).
- Na cena de carga a câmera abre a 25 % com origem `(−1, −1)`, o rodapé mostra `span.status-bar__fps` depois do snap e a dica vira `editor-stress-scene-hint`.

## Testes

- `cargo test -p daidalos-app editor::camera`: unit sem UI em `app/src/editor/camera/tests.rs` (o `camera.rs` com os testes passaria de 500 linhas; conversão, ida e volta, pan, zoom no cursor, faixa, fator inválido, células visíveis, porcentagem, estouro), mais um doctest por item público.
- `cargo test -p daidalos-app editor::tool`: atalhos, modificadores e as chaves do `editor.ftl` de cada ferramenta (sem UI).
- `cargo test -p daidalos-app editor::pan_gesture` e `editor::viewport`: gesto, roda, contagem de linhas, espessura, cruz e o SVG por `dioxus-ssr` (sem UI para as funções puras).
- `cargo test -p daidalos-app editor::stress_scene`, `editor::fps_meter`, `editor::viewport::stress_layer` e `launch_options`: cena determinística e do tamanho da spec, mediana/p95/janela, culling de objetos e paredes, a flag e o argumento recusado (sem UI, exceto o SVG por `dioxus-ssr`). O laço do `requestAnimationFrame` só roda no webview, então não tem teste.
- `cargo test -p daidalos-app editor::frame` e `routes::editor`: os componentes por `dioxus-ssr` com o `Translator` posto por `provide_root_context` (botão pressionado, separadores, tooltip, desabilitados, grid formatado, dica, ordem das partes).

## Armadilhas

- `WorldPoint` não tem constante de origem: a câmera inicial nasce de `WorldPoint::new(0.0, 0.0)?` (o `?` nunca falha com literal finito, mas o tipo pede).
- Sem foco, o webview manda o `keydown` ao `body` e nenhum handler do Dioxus o vê: a moldura precisa segurar o foco (`tabindex="-1"` + `set_focus` no `onmounted`) para os atalhos funcionarem. No build `--release` esse `set_focus` falha no WebView2 (log `editor frame did not take the focus`, `Deserialize("invalid type: null, expected a boolean")`): os atalhos só respondem depois do primeiro clique na moldura. Não corrigido.
- `EventHandler` só nasce dentro do runtime do Dioxus: no teste, um componente raiz cria o `on_select` em vez de `EventHandler::new` fora dele.
- `key` no `for` do `rsx!` vai no primeiro nó do bloco: com separador condicional antes do botão, embrulhe os dois num `Fragment { key: … }`.
- `InteractionLocation` não tem `element_coordinates`: ela vem de `InteractionElementOffset` (prelude). Para servir mouse e roda, `pointer_at(&**event)` (o `Event` embrulha um `Rc<…Data>`).
- `element_coordinates` é relativa ao alvo do evento: o SVG tem `pointer-events: none` para o alvo ser sempre o `main`. Ferramenta que precisar de clique em elemento do SVG troca para `client_coordinates` menos o retângulo do viewport.
- No `rsx!` do SVG, `aria_hidden` não existe em `svg`: use o atributo literal `"aria-hidden": "true"`.
- `cargo run -p daidalos-app --release` abre sem o `theme.css` (o `asset!` só resolve no bundle do `dx`): para ver ou medir a moldura de verdade, use `dx serve`/`dx build` e o executável em `target/dx/`.
- O contador de fps mede a cadência do `requestAnimationFrame` (a do monitor, 164 Hz na máquina do spike). Ele não vê o diff do Rust atrasando: para medir o conteúdo, conte as trocas do `d` do grid ([`editor/spike-svg.md`](editor/spike-svg.md)).
- `viewport.rs` com os testes passava de 500 linhas: os testes do grid estão em `viewport/tests.rs` e os da cena em `viewport/stress_layer.rs`.
