# Pincel, célula e borracha

As três ferramentas de chão: os gestos puros (sem UI), a barra e a ligação com o mouse e as teclas. Hub: [`../editor.md`](../editor.md). Valores do traço, recortes e `ReplaceShapes`: [`../core/pintura.md`](../core/pintura.md).

## Onde mora

| Arquivo (`app/src/editor/`) | O quê |
| --------------------------- | ----- |
| `paint_settings.rs` | `PaintSettings` (valores das três barras, só em memória), `CellSize` 1..=5, `EraserMode::{Piece, Item}`, `PaintTool::{Brush, Cell, Eraser}`, `SizeStep` (`[`, `]` e Shift+roda) |
| `brush_stroke.rs` | `StrokeTrail` (caminho de pincel ou borracha) e `BrushStroke` |
| `cell_painting.rs` | `CellStroke` e `square_bounds` (o quadrado sob o cursor) |
| `erasing.rs` | `EraserStroke` e `Erasure { replaced, removed }` |
| `frame/paint_bar.rs` | `PaintBar { tool, settings, on_change }` e `mode_hint_key` |
| `../routes/editor/viewport_pane/paint_gesture.rs` | `PaintGestureState`: os valores das barras, o traço em curso, o cursor |
| `../routes/editor/paint_events.rs` | `paint_key` (`[`, `]`, Esc, Ctrl+Z/Y no meio do traço), `paint_bar`, `paint_hint_key` |

## Barra e tela

- Numa camada de Chão, B/C/E mostram a `PaintBar` no lugar da barra de estilo; os `PaintSettings` moram no `PaintGestureState` que o `EditorFrame` cria, só em memória.
- Pincel: tinta, Largura e Desfoque. Célula: tinta e Tamanho 1–5. Borracha: "Por onde passa" / "Item inteiro" e, só no primeiro, Largura e Desfoque (os da borracha, separados dos do pincel).
- A tinta reaproveita a `ColorSwatch` e o seletor da barra de estilo (cor ou textura); ao lado, o nome da textura ou o hexadecimal (`style_bar::paint_name`).
- A classe `.paint-bar` aperta os espaços: a barra da borracha tem de caber nos 700 px de viewport da janela mínima.

## No viewport

- O botão esquerdo pinta (`paints` = ferramenta de pintura com mapa, camada de Chão editável e salvamento andando). Meio, direito e espaço + esquerdo movem a vista sem pintar; com a vista sendo arrastada no meio de um traço, o traço não cresce.
- Os três usam o ponto **sem** snap do grid (a célula já cai na grade).
- A prévia vai ao `Viewport` pelo prop `pending` (`PendingPaint`); o documento só muda ao terminar, num comando, então a revisão (autosave) sobe uma vez por traço.
- Soltar o botão **ou sair do viewport** grava. Desistem: Esc, Ctrl+Z/Ctrl+Y (consomem a tecla: o histórico não anda, porque a borracha guarda os itens do começo), trocar de ferramenta ou de camada ativa, a camada travar/ocultar e o salvamento parar. `release` confere de novo a ferramenta e a camada do traço.
- Cursor: círculo da largura (pincel e borracha por onde passa), círculo de 0,25 célula (borracha "Item inteiro"), quadrado das células (célula).
- `[` e `]` só sem Ctrl/Alt/Meta e com ferramenta de pintura ativa; os campos das barras e do painel param a propagação das teclas, então digitar neles não muda o tamanho.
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

## Testes

- `routes::editor::tests::painting`: a moldura com mouse serializado (traço com tinta, largura e desfoque da barra, célula, os dois modos da borracha, desistências, saída do viewport, pan, camada travada, `[`/`]`, revisão e prévia).
- `routes::editor::tests::size_wheel`: Shift+roda em cada ferramenta com tamanho, sem zoom.
