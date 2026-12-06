# Desenho das formas

As ferramentas Retângulo (R), Elipse (L) e Polígono (P) traçam formas na camada ativa, com snap, prévia no viewport e o estilo da barra "Próxima forma" (no topo do viewport). Hub: [`../editor.md`](../editor.md). Componentes e classes: [`../app/interface.md`](../app/interface.md).

## Regras

- A forma nasce na **camada ativa** por `EditCommand::AddShape { layer, shape }` (`MapEditing::execute`, então entra no undo/redo); o id vem da `IdSource` do contexto (`shape_id()`; sem ela, a forma não entra e fica no log). A ferramenta continua ativa depois do traço.
- Camada ativa travada, oculta ou ausente: a barra já desabilita as formas e o `ViewportPane` não recebe `on_shape`, então nenhum gesto traça.
- Trocar de ferramenta, de camada ativa, ou a camada passar a recusar desenho no meio do traço **desiste** dele (`use_cancel_drawing_on_change`: um `use_memo` de `(camada ativa, bloqueada?)` + `use_effect` com a ferramenta).
- Snap efetivo = interruptor do rodapé **XOR** Alt segurado (`effective_snap`); o ponto com snap é o `snap_to_grid` do core (múltiplos de 0,5 célula). A conversão tela → mundo é só da `Camera` (`drawing_point(camera, at, snap)`).
- Forma de área 0 não vira comando: clique sem arrastar, arraste numa linha só, polígono colinear ou com menos de 3 pontos.

## Retângulo e elipse (`app/src/editor/shape_drawing.rs`)

- `DragShapeDraft::start(DragShapeKind::{Rectangle, Ellipse}, point)`, `update(point, square)`, `preview() -> Option<ShapeGeometry>`, `finish(self) -> Option<ShapeGeometry>`. Sem UI.
- A caixa é a dos dois cantos em qualquer sentido (`(5,3)` → `(2,1)` dá a mesma caixa de `(2,1)` → `(5,3)`). A elipse ocupa a caixa: centro no meio, raios = meia largura e meia altura (`(1,1)`–`(4,3)` → centro `(2,5; 2)`, raios `(1,5; 1)`).
- Shift (`square`): o lado é o maior dos dois, no sentido do arraste (`(0,0)`→`(−3,1)` → `(−3,0)`–`(0,3)`).
- No viewport: botão esquerdo desce → `start`; `mousemove` → `update` com o Shift do evento; sobe → `finish`. O cursor sair do viewport desiste do arraste.

## Polígono (`app/src/editor/polygon_drawing.rs`)

- `PolygonDraft` (vazio = nada em traço): `click(point, screen_distance_to_first) -> PolygonStep::{Continue, Close(ShapeGeometry), Invalid}`, `double_click()`, `enter()`, `backspace()`, `escape()`, `key(&Key) -> Option<PolygonStep>`, `points()`, `is_drawing()`. `CLOSE_DISTANCE_PX` = 8.
- Com 3 pontos ou mais, clique a até 8 px **de tela** do primeiro fecha (a distância sai da `Camera` no `viewport_pane`, do pixel clicado ao primeiro ponto); ponto igual ao último é ignorado (o segundo clique do duplo clique); o duplo clique e o Enter fecham com os pontos que já tem. Fechar inválido → `Invalid` e o rascunho fica. Backspace tira o último (sem ponto → desistiu); Esc desiste.
- Os pontos entram no `mousedown` do botão esquerdo; o `ondoubleclick` do `main` fecha. Enter/Backspace/Esc chegam pelo `onkeydown` da moldura (`DrawingState::key`, só com traço em curso, com `prevent_default`; sem traço a tecla segue para os outros atalhos). Esc com arraste em curso desiste do arraste. Os campos do painel (hex, espessura) param a propagação das teclas.

## Estado do traço (`routes/editor/viewport_pane.rs`)

- `DrawingState` (`pub(super)`, `Copy`, sinais): o `Option<DragShapeDraft>`, o `PolygonDraft` e o ponto sob o cursor com o flag do snap. `use_new`, `cancel`, `key`; privados `press`, `track`, `release`, `double_click`, `leave`, `view() -> Option<DraftView>`.
- `ViewportPane` recebe `tool`, `drawing`, `snap_on` e `on_shape: Option<EventHandler<ShapeGeometry>>`. A `EditorFrame` monta `on_shape` com `use_shape_commit(editing, next_shape)` só com documento e sem bloqueio.

## Prévia (`app/src/editor/viewport/draft_overlay.rs`)

- `DraftView { shape: Option<DraftShape>, snap_cross: Option<WorldPoint> }`, `DraftShape::{Outline(ShapeGeometry), Polygon { points, cursor }}`. O `Viewport` desenha `g.draft-overlay` com `draft: Some(…)` **por cima do grid e da cruz de origem**, nunca no documento.
- Retângulo/elipse: `rect`/`ellipse.draft-shape` (tracejado). Polígono: `polyline.draft-path` dos pontos, `line.draft-to-cursor` (tracejada, do último ao cursor), `line.draft-closing` (fraca, do cursor ao primeiro, com 2+ pontos) e `rect.draft-vertex` de 8 px (o primeiro de 14 px). Cruz do snap: `path.snap-cross` de 16 px no cursor, só com snap efetivo e uma forma ativa.
- Cores no `theme.css`: `--color-primary` (traço), `--color-panel` (miolo do vértice), `--color-guide` (cruz). Reaproveita `screen_shape` e `polygon_points` do `shape_layer` (`pub(super)`).

## Barra de estilo (`app/src/editor/frame/style_bar.rs`, `shape_style.rs`, `color_popover.rs`, `hsv.rs`)

- Flutua centrada no topo do viewport (`div.style-bar-dock` no `ViewportPane`, prop `style_bar`; com o aviso do salvamento, desce para 64 px). Aparece só com uma forma escolhida numa camada que aceita desenho (a próxima forma, **sem título**) ou com seleção (título "<n> formas selecionadas", [`selecao.md`](selecao.md)); a ligação com a tela mora em `routes/editor/style_dock.rs`. O painel lateral ficou só com Camadas (o painel Grid saiu: ainda não há como editar o grid).
- `ShapeStyle { fill: Color, fill_on: bool, outline: ShapeStroke, outline_on: bool }` (padrão Pedra `#8a8273` ligado, contorno `#5b564d` 0,1 célula desligado); `fill_color()`/`stroke()` dão `None` com a parte desligada, e **as duas podem ficar desligadas** (a forma fica invisível, mas selecionável). `area_fill(id, geometry) -> AreaFill`. Vive num `Signal` da `EditorFrame` (não vai para o documento).
- `StyleEdit::{Fill, FillOn, OutlineColor, OutlineOn, OutlineWidth}`; `ShapeStyle::edited`: escolher cor ou espessura **liga** a parte que ela pinta.
- Barra (`div.style-bar role="toolbar"` "Estilo da forma"): título opcional em caixa alta; por parte, `button.style-switch role="switch"` (`aria-checked`, trilho 32 × 18 e o nome) e, **só com a parte ligada**, `button.style-swatch` 28 px (`aria-label` "Cor do preenchimento: #8a8273", `aria-expanded`; mista `--mixed` listrada) e, no contorno, `div.stroke-widths role="radiogroup"` com 4 `button role="radio"` que desenham o traço: `STROKE_PRESETS` Fina 0,05, Média 0,1, Grossa 0,25, Muito grossa 0,5 (não há mais campo numérico). Trocar um interruptor fecha o seletor aberto. O `mousedown` e o duplo clique na barra param a propagação (não começam traço nem seleção).
- `ColorPopover { label, color, mixed, on_pick, on_close }` (`div.color-popover role="dialog"` sob a amostra): quadrado de saturação × brilho 224 × 148 e barra de matiz 224 px, arrastáveis (`Hsv` em `f64`, `track_fraction`); o arraste mostra a cor ao vivo e só entrega a `on_pick` ao soltar (um passo de undo na seleção). Durante o arraste, `div.color-popover__capture` fixo cobre a janela: o ponto continua valendo fora do trilho (canto do trilho guardado pelo `client − element` do `mousedown`) e `mousemove` sem botão (soltou fora da janela) termina. Hex `#rrggbb` ("Cor em hexadecimal") e as 8 cores entregam na hora; hex inválido marca o campo ("Use #rrggbb, como #8a8273."). Fecha no Esc (o `keydown` do popover não sobe para a moldura) ou no `mousedown` do `div.color-popover__backdrop` fixo.
- `MAP_PALETTE`: Pedra `#8a8273`, Pedra escura `#5b564d`, Madeira `#8b6a46`, Terra `#7a6a4f`, Grama `#6f7f4f`, Água `#4f6f7a`, Areia `#c9b48a`, Tijolo `#a0503a` (chaves `editor-color-*`).

## Testes

- `cargo test -p daidalos-app editor::shape_drawing editor::polygon_drawing`: os rascunhos sem UI (caixa nos dois sentidos, Shift, elipse, clique sem arraste, fechar pelo primeiro ponto, 12 px, duplo clique, Enter com 2 pontos, Backspace, Esc, colinear, teclas).
- `editor::viewport::draft_overlay`, `editor::frame::style_bar` e `editor::frame::color_popover`: SVG e barra por `dioxus-ssr` (prévia do polígono no pixel da tela `#editor-poligono`, cruz, interruptores, as duas partes desligadas, espessura, amostra mista, popover: cor de mapa, hex inválido, arraste com `SerializedMouseData` de coordenadas da janela e do elemento, Esc, clique fora). `editor::frame::hsv` e `shape_style`: a conta sem UI (ida e volta RGB ↔ HSV, cantos do quadrado, estilo e comandos).
- `routes::editor::tests::drawing`: a moldura com mouse serializado (`SerializedMouseData` com coordenadas do elemento): arrastar com o Retângulo a 70 px e origem `(−1,−1)` → `Rect (1,1)-(9,7)` com o preenchimento digitado no popover e Ctrl+Z tira; Elipse, Alt sem snap, polígono por Enter e pelo primeiro ponto, Esc, troca de ferramenta (`#[tokio::test]` com `settle`, o efeito precisa rodar) e camada travada.

## Armadilhas

- O `use_effect` não roda no `render_immediate_to_vec` dos testes por `dioxus-ssr` (só com `wait_for_work`, como o `settle`): estado local sincronizado com a prop por efeito fica velho no teste e um quadro atrasado no app. O campo hex deriva no render (mostra o digitado só enquanto não é cor).
- `Listeners::with_attr` só acha atributo **dinâmico** (expressão, não literal): por isso o fundo do popover tem `aria_hidden: true.to_string()`. A barra e o popover nascem num render depois do `mount`: pegue os ouvintes do evento que os montou (`press` e `pointer` devolvem os `Listeners`; `Listeners::and` junta renders).
