# Câmera e navegação

A câmera (`app/src/editor/camera.rs`, a única conta mundo ↔ tela) e a navegação pelo teclado e pelo rodapé (`app/src/editor/navigation_keys.rs`). Hub: [`../editor.md`](../editor.md).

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
- Enquadramentos em `app/src/editor/camera/framing.rs` (submódulo, mesmo `impl Camera`): `fit(self, WorldRect, ViewportSize, margin_px) -> Result<Camera>` = o maior zoom (travado em 10..=400) em que a caixa cabe com `margin_px` de cada lado, centrada; lado de tamanho 0 não limita; caixa num ponto mantém o zoom e só centra. `centered_on(self, WorldPoint, ViewportSize) -> Result<Camera>` mantém o zoom e põe o ponto no centro (`(0, 0)` em 956×718 a 70 px → origem `(−6,83, −5,13)`). `zoom_at_center(&mut self, ViewportSize, factor)` = `zoom_at` no centro do viewport.
- Minimapa em `app/src/editor/camera/minimap.rs` (submódulo; a conta; a tela é o `Minimap`, ligado em [`moldura.md`](moldura.md)): `Camera::visible_rect(ViewportSize) -> WorldRect` = o retângulo do mundo na vista (canto que estoura `f32` cai na origem). `MinimapFrame::new(content: Option<WorldRect>, view: WorldRect, size: ViewportSize)` = união do conteúdo com a vista, centrada como o `preserveAspectRatio="xMidYMid meet"`; `view_box() -> WorldRect` é a união (o SVG centra) e `world_at(ScreenPoint) -> WorldPoint` converte o pixel do minimapa, sobras inclusive. Escala própria, sem a faixa 10..=400; lado sem extensão não limita; sem escala (quadro num ponto, minimapa zero) devolve o centro. Quem clica usa `Camera::centered_on`.

## Navegação pelo teclado e pelo rodapé (`app/src/editor/navigation_keys.rs`)

- `NavigationAction::{Pan(ScreenDelta), ZoomIn, ZoomOut, FitAll, GoToOrigin}`; `applied_to(self, Camera, ViewportSize, Option<WorldRect>) -> Result<Camera>`: `Pan` = `pan_by`; zoom ×/÷ `STEP_ZOOM_FACTOR` (1,25) no centro; `FitAll` = `fit(caixa, FIT_MARGIN_PX = 48)`, sem forma → `centered_on((0, 0))`; `GoToOrigin` = `centered_on((0, 0))`, zoom igual.
- `navigation_action(&Key, Code, Modifiers) -> Option<NavigationAction>`: Alt/Meta → `None`. Setas sem Ctrl → `Pan` de 80 px no sentido em que a **vista** anda (`ArrowRight` → `Pan(−80, 0)`), 400 com Shift. Ctrl + `=`/`+`/`NumpadAdd` → `ZoomIn`; Ctrl + `-`/`NumpadSubtract` → `ZoomOut`. Shift + `Code::Digit1` → `FitAll`, Shift + `Code::Digit0` → `GoToOrigin`, pelo `Code` (no ABNT2 Shift+1 é "!"); com Ctrl, não.
- No `EditorScreen`, o `onkeydown` da moldura testa a navegação **antes** do espaço e da troca de ferramenta, faz `prevent_default` em toda ação (setas rolariam, Ctrl+=/− dariam zoom no WebView2) e fecha o tooltip. `Signal<bool>` do snap nasce ligado; o interruptor do rodapé o troca (o desenho e a seleção o leem).
- Rodapé: `StatusBar { tool, cursor, zoom_percent, frame_rate, snap_on, on_navigate, on_toggle_snap }`; `on_navigate` e as teclas chamam `ViewState::navigate(action, content)`, `content` = `document.content_bounds()` (formas das camadas visíveis).

## Testes

- `cargo test -p daidalos-app editor::camera`: unit sem UI em `app/src/editor/camera/tests.rs` (o `camera.rs` com os testes passaria de 500 linhas; conversão, ida e volta, pan, zoom no cursor, faixa, fator inválido, células visíveis, porcentagem, estouro), mais um doctest por item público.
- `cargo test -p daidalos-app editor::camera::framing` e `editor::navigation_keys`: enquadrar (margem, centro, zoom travado, ponto, linha), centralizar, zoom no centro, teclas e modificadores, `applied_to` (sem UI).
- `cargo test -p daidalos-app editor::camera::minimap`: retângulo visível, união, clique no centro, sobras, mapa de 1000 células, casos sem área e coordenadas negativas (unit no próprio arquivo).
