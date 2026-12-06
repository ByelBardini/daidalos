# Viewport, pan e zoom

O `<svg>` do mapa (`app/src/editor/viewport.rs` e submódulos) e o gesto de pan e zoom (`app/src/editor/pan_gesture.rs` + `routes/editor/view_state.rs` e `viewport_pane.rs`). Hub: [`../editor.md`](../editor.md). A câmera: [`camera.md`](camera.md).

## Viewport (`app/src/editor/viewport.rs`)

- `Viewport { camera, size, grid, background (padrão MAP_BACKGROUND_DEFAULT, #d9cfb8), scene, document, selection, draft }` desenha o `<svg>` dentro do `main.editor-viewport`, de baixo para cima: o `rect` do fundo com `background`, a cena de carga (`g.stress-scene`), as camadas (`g.map-layer`), o grid num `<path>` só, a cruz de origem (14 px de braço a braço, fixa na tela, em `--color-guide`), a seleção ([`selecao.md`](selecao.md)) e a prévia do traço ([`desenho.md`](desenho.md)).
- Culling: `grid_path(camera, size, grid) -> Result<String, CameraError>` pega `camera.visible_cells(size)` e escreve uma linha por borda de célula visível (`M… V…` verticais, depois `M… H…` horizontais), de ponta a ponta das células visíveis. A borda à esquerda/acima de uma origem fracionária fica de fora (está fora da tela). `956×718` a 70 px com origem `(0, 0)` → 14 verticais e 11 horizontais; a 10 px → 96 e 72 (colunas inteiras + 1). Grid invisível → caminho vazio.
- `grid_stroke_width(camera, grid)` = espessura em células × zoom, mínimo 0,5 px (0,02 a 70 px = 1,4 px). Pontilhado: `stroke-dasharray` "largura 2×largura".
- `origin_cross_path(camera)`, `cell_under(camera, ScreenPoint) -> Result<CellCoord>` (o rodapé), `screen_point_from(f64, f64)` e `viewport_size_from(f64, f64)` (o `f64` dos eventos do Dioxus → `f32` da câmera; fora de `f32` vira erro), `wheel_pixels(WheelDelta)` (linha = 40 px, página = 800 px).
- Erro da câmera ao desenhar → `tracing::warn!` e só o fundo; nunca `panic`.
- Camadas (`viewport/shape_layer.rs`): `Viewport { document: Option<Rc<MapDocument>> }` desenha um `g.map-layer` com `opacity` por camada **visível**, de baixo para cima. `layer_shapes(camera, size, document) -> Result<Vec<LayerSvg { id, opacity, shapes }>>` (puro) guarda só as formas cuja caixa, alargada por meio contorno, toca as células visíveis; `ShapeSvg { id, outline: ScreenShape::{Rect, Ellipse, Polygon { points }}, fill, stroke: Option<SvgStroke { color, width }> }` em pixels pela câmera (contorno = células × zoom, mínimo 0,5 px). Polígono com `fill-rule="evenodd"`. `screen_shape` e `polygon_points` são `pub(super)`: a prévia do traço os reusa.

## Pan e zoom (`app/src/editor/pan_gesture.rs` + `routes/editor/view_state.rs` e `viewport_pane.rs`)

- `PanGesture` (pura, `Copy`): `press_space`/`release_space`, `press_button(MouseButton, ScreenPoint, hand_tool) -> bool` (começou), `release_button`, `cancel_drag`, `move_to(ScreenPoint) -> Result<Option<ScreenDelta>>`, `is_dragging`, `is_space_held`. Botão do meio (`MouseButton::Auxiliary`) e direito (`Secondary`) arrastam sempre; o esquerdo só com espaço ou com `hand_tool` (a Mão ativa), e o arraste da Mão sobrevive a soltar o espaço; soltar o espaço encerra só o arraste que ele começou; soltar outro botão não encerra.
- `is_pan_key(&Key)` = espaço. `wheel_zoom_factor(delta_y_px) = 2^(−delta/500)` (giro para cima aproxima; giros opostos se anulam; teto de ±1000 px por evento; `NaN` → 1).
- Ligação (`EditorFrame` + `ViewportPane` privado): `ViewState { camera, size, pan, cursor }` de sinais. O `onkeydown`/`onkeyup` da moldura tratam o espaço antes da troca de ferramenta (com `prevent_default`, para o espaço não apertar o botão em foco). No `main`: `onresize` (content box) → `ViewportSize`; `onmousedown` (`prevent_default` quando começa arraste: o botão do meio abriria a rolagem automática); `onmousemove` → `pan_by` + célula sob o cursor; `onmouseup`; `onmouseleave` encerra o arraste e esvazia a célula; `onwheel` → `zoom_at(cursor, fator)` (a câmera trava em 10..=400); `oncontextmenu` com `prevent_default` (senão o menu do WebView2 abre). Classe `--pan-ready` (espaço ou Mão, cursor `grab`)/`--panning` troca o cursor. O pan vem antes do traço e da seleção no `mousedown`.

## Testes

- `cargo test -p daidalos-app editor::pan_gesture` e `editor::viewport`: gesto, roda, contagem de linhas, espessura, cruz e o SVG por `dioxus-ssr` (sem UI para as funções puras).
- `editor::viewport::shape_layer`: camadas, culling, conversão.
