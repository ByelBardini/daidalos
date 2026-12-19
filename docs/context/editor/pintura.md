# Pincel, célula e borracha

As ferramentas de pintura (Pincel e Célula no Chão; a Borracha em qualquer camada): os gestos puros (sem UI), a barra e a ligação com o mouse e as teclas. Hub: [`../editor.md`](../editor.md). Valores do traço, recortes e `ReplaceShapes`: [`../core/pintura.md`](../core/pintura.md).

## Onde mora

| Arquivo (`app/src/editor/`) | O quê |
| --------------------------- | ----- |
| `paint_settings.rs` | `PaintSettings` (valores das três barras, só em memória), `CellSize` 1..=5, `EraserMode::{Piece, Item}`, `PaintTool::{Brush, Cell, Eraser}`, `SizeStep` (`[`, `]` e Shift+roda) |
| `brush_stroke.rs` | `StrokeTrail` (caminho de pincel ou borracha) e `BrushStroke` |
| `cell_painting.rs` | `CellStroke` e `square_bounds` (o quadrado sob o cursor) |
| `erasing.rs` | `LayerEraser`: a Borracha em qualquer camada, escolhe pelo `LayerContent` |
| `erasing/floor.rs` | `EraserStroke` e `Erasure { replaced, removed }` (Chão) |
| `erasing/walls.rs` | `WallEraser`: corta ou tira paredes, portas e janelas |
| `erasing/markers.rs` | `MarkerEraser`: objetos, luzes, áreas e notas |
| `frame/paint_bar.rs` | `PaintBar { tool, settings, layer, on_change }`, `mode_hint_key` e `eraser_has_modes` |
| `../routes/editor/viewport_pane/paint_gesture.rs` | `PaintGestureState`: os valores das barras, o traço em curso, o cursor |
| `../routes/editor/paint_events.rs` | `paint_key` (`[`, `]`, Esc, Ctrl+Z/Y no meio do traço), `paint_bar`, `paint_hint_key` |

## Barra e tela

- Numa camada de Chão, B/C/E (e E em qualquer camada editável) mostram a `PaintBar` no lugar da barra de estilo; os `PaintSettings` moram no `PaintGestureState` que o `EditorFrame` cria, só em memória.
- Pincel: tinta, Largura e Desfoque. Célula: tinta e Tamanho 1–5. Borracha: "Por onde passa" / "Item inteiro" e, só no primeiro, Largura e Desfoque (os da borracha, separados dos do pincel). Nas Paredes não há Desfoque; em Objetos, Iluminação e Notas a barra é só o título (`eraser_has_modes`).
- Dica do rodapé da Borracha por camada e modo: `mode_hint_key` (`None` = a da ferramenta, no Chão "por onde passa").
- A tinta reaproveita a `ColorSwatch` e o seletor da barra de estilo (cor ou textura); ao lado, o nome da textura ou o hexadecimal (`style_bar::paint_name`).
- A classe `.paint-bar` aperta os espaços: a barra da borracha tem de caber nos 700 px de viewport da janela mínima.

## No viewport

- O botão esquerdo pinta (`paints` = ferramenta de pintura com mapa, camada editável e salvamento andando; Pincel e Célula só no Chão, a Borracha em qualquer tipo). Meio, direito e espaço + esquerdo movem a vista sem pintar; com a vista sendo arrastada no meio de um traço, o traço não cresce.
- Os três usam o ponto **sem** snap do grid (a célula já cai na grade).
- No Chão, a prévia vai ao `Viewport` pelo prop `pending` (`PendingPaint`); a da Borracha nas outras camadas é o documento com o comando aplicado num clone (`PaintGestureState::previewed`, ids de parede provisórios, sem gastar a `IdSource`); o documento só muda ao terminar, num comando, então a revisão (autosave) sobe uma vez por traço.
- Soltar o botão **ou sair do viewport** grava. Desistem: Esc, Ctrl+Z/Ctrl+Y (consomem a tecla: o histórico não anda, porque a borracha guarda os itens do começo), trocar de ferramenta ou de camada ativa, a camada travar/ocultar e o salvamento parar. `release` confere de novo a ferramenta e a camada do traço.
- Cursor: círculo da largura (pincel e borracha por onde passa no Chão e nas Paredes), círculo de 0,25 célula (borracha "Item inteiro" e nas outras camadas), quadrado das células (célula).
- `[` e `]` só sem Ctrl/Alt/Meta e com ferramenta de pintura ativa (a Borracha em camada sem largura consome a tecla e não muda o valor); os campos das barras e do painel param a propagação das teclas, então digitar neles não muda o tamanho.
- Shift+roda dá o mesmo passo de `[` e `]` (regra do editor inteiro, no [hub](../editor.md#regras)).

## Regras

- Padrões: tinta = a cor padrão do preenchimento da forma (separada da "Próxima forma"), largura 2, desfoque 0, célula 1, borracha 2 / 0 / "Por onde passa".
- `settings.stepped(tool, step)`: largura de 0,25 em 0,25 até 2 e de 0,5 acima (um passo nunca pula o 2), presa em 0,25..=10; célula ±1 em 1..=5. Borracha em "Item inteiro" não muda nada (a barra não mostra largura).
- **Trilha:** ponto novo só a `>= max(largura / 8, 0,05)` do último guardado. Vale para o pincel e para a borracha "por onde passa".
- **Pincel:** `BrushStroke::start(id, &settings, at)` → `extend(at)` → `item()` (prévia) → `finish(layer)` = `AddShape`. Clique sem arrastar é a bolinha de um ponto.
- **Célula:** `CellStroke::start(id, &settings, at) -> Result<_, WorldError>`; canto do quadrado em `célula − (N − 1) / 2`; entre dois eventos pinta a reta de células (salto acima de 4096 células pinta só o destino). Um arraste = um item `Cells` = `AddShape`.
- **Borracha:** `EraserStroke::start(&settings, at, shapes)` → `extend(at, shapes)` → `preview(shapes) -> Erasure` → `finish(layer, shapes) -> Option<EditCommand>`. `shapes` são os itens da camada ativa, de baixo para cima, **como estavam no começo do arraste**. O modo é o da barra ao começar. Nada atingido → `None`.
  - "Por onde passa": `ReplaceShapes` com `erased(caminho)` só nos itens `touched_by`.
  - "Item inteiro": a cada ponto (e a cada 0,125 célula entre dois eventos, para o arraste rápido não saltar item) marca o item **de cima** que `paints` o ponto. Se ele já está marcado, o de baixo fica. Forma e traço saem inteiros; num item de célula sai só aquela célula, e o item vazio é removido. `RemoveShapes`, `ReplaceShapes` ou `Batch` dos dois: um undo.
- Quem liga ao viewport escolhe o id pela `IdSource` (`shape_id()`) no começo do arraste: a prévia e o comando usam o mesmo.

## Borracha fora do Chão

A tela usa o `LayerEraser` em todas as camadas; o `EraserStroke` sozinho fica na cena de carga.

- `LayerEraser::start(&settings, camera, at, &LayerContent)` → `extend(camera, at)` → `command(layer, new_id) -> Option<EditCommand>`. Guarda o conteúdo do começo do arraste. `floor_preview()` dá a `Erasure` no Chão e `None` nas outras, cuja prévia é o comando aplicado a um clone do documento. `new_id` só é chamado para pedaço novo de parede.
- **Paredes, "Por onde passa":** `openings_under` tira as portas e janelas tocadas e as passa em `keep` ao `Wall::cut` ([`../core/paredes.md`](../core/paredes.md)): o vão não é cortado no mesmo arraste; outro arraste corta. Comando: `ReplaceWalls` (primeiros pedaços), `RestoreWalls` (os outros, logo acima, na ordem de desenho) e `RemoveWalls` (as que somem), num `Batch` quando há mais de um.
- **Paredes, "Item inteiro":** `pick_at` com folga de `WALL_REACH_PX`: porta ou janela sai sozinha; o corpo tira a parede inteira.
- **Objetos, luzes, áreas e notas:** sem modos; a cada ponto sai só o de cima (`top_at`, `hit_at` com a luz antes da área, `note_under`), sem o grupo. O já marcado continua por cima, então o de baixo fica.
- Amostras entre dois eventos a cada 0,125 célula; em paredes e marcadores o passo encolhe ao alcance na tela (6 px e 8 px), para o zoom alto não saltar alvo.
- A Borracha passa em qualquer tipo de camada (`active_layer_block_for`); travada e oculta continuam bloqueando. `LayerKind::needed_by(Eraser)` ainda responde Chão só para a barra de ferramentas desabilitá-la nesses casos.

## Testes

- `editor::erasing` (Chão, paredes, marcadores e a escolha pelo conteúdo) e `editor::map_editing::layer_block`.
- `routes::editor::tests::painting`: a moldura com mouse serializado (traço com tinta, largura e desfoque da barra, célula, os dois modos da borracha, desistências, saída do viewport, pan, camada travada, `[`/`]`, revisão e prévia).
- `routes::editor::tests::erasing`: a Borracha em cada camada (prévia, um Ctrl+Z, Esc, travada, barra, dica, cursor, tamanho). O viewport dos testes mede 0 × 0: só o que toca a origem do mundo é desenhado.
- `routes::editor::tests::size_wheel`: Shift+roda em cada ferramenta com tamanho, sem zoom.
