# Paredes, portas e janelas no editor

Hub do assunto no app: desenho da parede, porta e janela, seleção, vértices, edição da abertura e o SVG. Hub do editor: [`../editor.md`](../editor.md). Modelo e geometria: [`../core/paredes.md`](../core/paredes.md).

## Desenhar a parede

- `app/src/editor/wall_drawing.rs`: `WallDraft` puro; `click(point, screen_distance_to_first)`, `finish()`, `key`, `escape` → `WallStep::{Continue, Close(pontos), Finish(pontos), Invalid}`. Clique a até 8 px do primeiro fecha (3+ pontos; com 2, `Invalid` e o rascunho fica); duplo clique ou Enter termina aberta (2+ pontos); ponto repetido é ignorado.
- Estilo: `frame/wall_style.rs`, `WallStyle { thickness, paint }` (padrão Média 0,2 e `#5b564d`), `WallStyleEdit`, `WALL_PRESETS` (0,1 · 0,2 · 0,35 · 0,5), `WallStyle::wall(id, points, closed)` e a barra `WallStyleBar` ("Próxima parede"), que usa a amostra `ColorSwatch` de `style_bar.rs`.
- Ligação: `routes/editor/style_dock.rs` (`NextStyle::{Shape, Wall, Opening}`) escolhe a barra; `viewport_pane/drawing.rs` guarda o `WallDraft` e emite `AddWall` na camada ativa (um passo de undo), com id de `IdSource::wall_id`. Camada de Chão, travada ou oculta: sem gesto e sem barra.
- Prévia: `DraftShape::Wall` (a do polígono sem a volta ao primeiro ponto).
- Testes: `editor::wall_drawing`, `editor::frame::wall_style`, `routes::editor::tests::walls`.

## Porta e janela por arraste

- `app/src/editor/opening_placing.rs`: `OpeningDraft::{Idle, Hover, Dragging}` puro sobre `nearest_segment` (alcance 0,5 célula) e `OpeningSpan::from_drag`. `moved(walls, point, snap)`, `press`, `release -> Option<OpeningPlacement { wall, span }>`, `preview`. O cursor parado mostra (e o clique coloca) a meia célula sob ele; arrastando, o vão cresce de 0,5 em 0,5 a partir dela; o segmento do início vale até soltar; vão sobre outro ou segmento curto → sem prévia e nada entra.
- O ponto vai **sem** o snap do grid; o snap (interruptor XOR Alt) encaixa em meias células ao longo do segmento.
- Escolha da próxima abertura (`opening_placing/choice.rs`): `OpeningChoice` (tipo, um desenho por tipo, "Aberta" e os dois espelhos; trocar Porta ↔ Janela lembra o desenho de cada um) e `OpeningEdit::{Kind, Sprite, Open, Flip}` (`from_key`: X e Y sem Ctrl/Alt). `OpeningChoice::opening(id, span)` monta a abertura.
- Barra `OpeningStyleBar` (`frame/opening_style.rs`, duas linhas): Porta | Janela, o interruptor "Aberta" (só porta), "Trocar o lado da dobradiça (X)", "Trocar o lado de abrir (Y)" e as miniaturas `button.opening-sprite` do tipo (`data:` do `OpeningPack`). A ligação é `routes/editor/style_dock/openings.rs`; `next_opening_key` leva o X e o Y da ferramenta à próxima.
- Ligação: `viewport_pane/drawing.rs` (`DrawingState::aim`, `Drawn::Opening`) troca a parede por `with_opening_added` num `ReplaceWalls`; id de `IdSource::opening_id`. Esc ou sair do viewport desiste. `DrawingState::opening_hint` dá o texto do rodapé.
- Prévia: `DraftShape::Opening` (`rect.draft-opening` e, arrastando, `text.draft-label` "<n> células", claro com contorno escuro para ler sobre parede e chão) sobre o desenho escolhido: `DrawingState::previewed` entrega ao viewport uma cópia do documento com a abertura já no lugar (cursor parado ou arraste); o mapa em edição não muda.
- Testes: `editor::opening_placing`, `editor::frame::opening_style`, `routes::editor::tests::openings`.

## Selecionar, mover e apagar

Regras e ligação em [`selecao.md`](selecao.md) ("Paredes e aberturas").

## Editar vértices

- Puro em `app/src/editor/vertex_editing.rs`: `handled_wall` (só com **uma** parede selecionada e nenhuma abertura), `vertex_under` (6 px de tela), `VertexDrag` (guarda a última parede válida), `split_at` (a até 6 px do meio divide no meio), `without_vertex`, `VertexRefusal`.
- Arrastar um vértice (snap = interruptor XOR Alt) → um `ReplaceWalls`. Além do que o core aceita, a prévia trava no último ponto válido e soltar **não** emite comando: o rodapé avisa. Esc no arraste desiste só dele.
- Duplo clique no segmento divide (parede agrupada: o primeiro só a isola, [`selecao.md`](selecao.md)); clicar um vértice e Del o remove (sem vértice clicado, Del apaga a parede).
- Ligação: `viewport_pane/vertex_gesture.rs` (`VertexPointer`), chamado pelo `WallPointer`. O aviso (`save_notice::vertex_refusal_text`, `editor-vertex-*`) vai a `StatusBar { hint, warn }` e vale enquanto a revisão do documento não muda e há seleção.
- Testes: `editor::vertex_editing`, `routes::editor::tests::vertices`.

## Editar a abertura selecionada

- Puro em `app/src/editor/opening_editing.rs`: `handled_opening` (só **uma** abertura e nenhuma parede), `end_points`, `end_under` (6 px de tela), `OpeningDrag`, `with_edit(walls, id, OpeningEdit)` (`None` sem mudança; trocar o tipo põe o desenho padrão dele e fecha).
- Pontas: mudam a largura com a outra ponta fixa, em passos de 0,5 (com snap); param em 0,5, em 4, no fim do segmento e na abertura vizinha.
- Meio: desliza o centro (passos de 0,5 com snap), travado nas pontas; a até 0,3 célula de outro segmento ou parede reencaixa lá. Onde não cabe, a prévia fica no último lugar válido e soltar não muda nada. Arraste menor que 0,1 célula é clique.
- Apertar uma abertura (sem Shift) seleciona só ela e já começa a deslizar. Esc no arraste desiste só dele. Cada gesto é um `ReplaceWalls` (com duas paredes, quando troca de parede).
- Na tela: `viewport_pane/opening_gesture.rs` (`OpeningPointer`), `rect.opening-handle` nas pontas e a barra "1 abertura selecionada" (a mesma `OpeningStyleBar`). Cada botão, e o X e o Y com a Selecionar, é um passo de undo.
- Testes: `editor::opening_editing`, `routes::editor::tests::opening_edit`.

## SVG (`app/src/editor/viewport/wall_layer.rs`)

- `wall_layer(camera, size, document) -> Result<Vec<WallLayerSvg { id, opacity, sprites, walls }>, CameraError>` (puro, só cores): camadas de Paredes **visíveis**, só com as paredes que tocam as células visíveis: a caixa dos pontos, alargada por meia espessura, unida ao `bounds` de cada abertura (a folha aberta sozinha na vista mantém a parede). `wall_layers(…, view, …, defs)` é a versão que registra texturas.
- `WallSvg { id, pieces, paint, edge, width, texture_missing, openings }`: `pieces` = `wall_pieces` do core já em pixels (`"x,y x,y"`); `width` = espessura × zoom, mínimo 0,5 px; `edge` = cor lisa (reserva), a dos batentes.
- Portas e janelas (`viewport/wall_layer/openings.rs`): `OpeningSvg { id, kind, sprite, slices, jambs }`, tudo do `opening_layout` do core levado à tela; o app não refaz a conta. `SliceSvg { view_box, transform }`: o trecho da imagem de 280 × 160 e o `matrix()` do quadro unitário do trecho em pixels.
- Elementos: um `polyline` por trecho (`fill="none"`, `stroke-linejoin="miter"`); depois, por abertura, um `g.wall-door` ou `g.wall-window` com uma fatia por `<g transform="matrix(…)"><svg width="1" height="1" viewBox preserveAspectRatio="none"><use href="#opening-sprite-…"/></svg></g>` e, por cima, os dois batentes como `polygon`. O `transform` fica no `g` porque no `svg` aninhado é SVG 2. As classes não têm regra no `theme.css`.
- Imagens: `<image id="opening-sprite-<Sprite>">` com o PNG do `OpeningPack` em `data:`, uma vez por sprite, no `<defs>` da primeira camada de Paredes que o usa (`WallLayerSvg::sprites`).
- Ordem: `MapLayers` (`shape_layer.rs`) intercala Chão e Paredes na ordem do documento, um `g.map-layer` por camada. Camada de Paredes **sem parede na vista não gera elemento** (o mapa novo já traz uma vazia).
- Texturas: o mesmo `TextureDefs` do Chão (um `<defs>` só; `stroke="url(#tex-…)"`); ausente → cor de reserva e `data-texture-missing="true"` nos `polyline`.
- Testes: `cargo test -p daidalos-app editor::viewport::wall_layer`.
