# Seleção das formas e das paredes

Numa camada de Objetos a Selecionar segue outras regras: [`objetos.md`](objetos.md). Numa camada de Iluminação (luzes e áreas): [`iluminacao.md`](iluminacao.md).

A ferramenta Selecionar (V) pega formas da camada ativa, move, redimensiona pelas 8 alças, apaga e repinta; cada gesto é um passo de undo. Hub: [`../editor.md`](../editor.md). Componentes e classes: [`../app/interface.md`](../app/interface.md). Desenho das formas: [`desenho.md`](desenho.md).

## Regras

- Só **formas**: traço e célula (itens do Chão sem `geometry().shape()`) são tinta e não entram no clique, na caixa, na seleção do `MapEditing` (`select` os descarta), nem na barra de estilo (o viewport os desenha como os outros itens, [`viewport.md`](viewport.md)).
- Só a **camada ativa**: o gesto lê `layer(active_layer).shapes()` e a seleção do `MapEditing`. Camada travada, oculta ou ausente: o `ViewportPane` recebe `selects = false` (nenhum gesto) e a seleção é limpa. Sair da Selecionar também limpa a seleção (a barra de estilo some, ou vira "Próxima forma" com uma forma escolhida).
- Clique: a forma **de cima** que pinta o ponto (`AreaFill::paints`, de trás para a frente; o buraco aberto pela borracha não a pega). Sem Shift, a forma que não estava selecionada vira a única, com o grupo dela (já selecionada: a seleção fica, para mover todas); com Shift, entra ou sai. Depois do clique numa forma o gesto é **mover**.
- Clique no vazio: sem Shift limpa a seleção; o arraste vira **caixa de seleção**, que pega as formas cuja caixa (`bounds`) toca o retângulo, borda encostando conta (`WorldRect::intersects`); com Shift soma. Caixa de um ponto só (clique sem arrastar) não seleciona nada.
- Alça: a até `HANDLE_REACH_PX` = 6 px **de tela** do centro de uma das 8 alças da caixa da seleção (a união das caixas das selecionadas) → **redimensionar**. A distância sai da `Camera`.
- Mover: deslocamento = ponto − início; com snap efetivo (interruptor XOR Alt) arredondado a 0,5 célula pelo `snap_to_grid` do core (`(3,3)` → `(4,3; 3,2)` = `(1,5; 0)`; sem snap, `(1,3; 0,2)`).
- Redimensionar: a alça segue o ponto (com snap efetivo), o lado ou canto oposto fica; alça de lado mexe um eixo só. Shift nas alças de canto mantém a proporção (escala = a maior das duas; `(1,1)-(9,7)` puxado a `(13,7)` → `(1,1)-(13,10)`). O lado não passa de `MIN_SELECTION_SIDE` = 0,5 célula (a alça não cruza o lado oposto).
- Soltar: mover com deslocamento ≠ 0 → um `ReplaceShapes` com cada forma `translated`; redimensionar → um `ReplaceShapes` com cada forma `fitted(caixa do início, caixa nova)`. Nos dois, `AreaFill::moved_to` leva os recortes junto. Geometria recusada pelo core (ou nada mudou) → nenhum comando.
- Teclas na moldura (depois do histórico e antes do traço): Del/Backspace → `RemoveShapes` com os ids selecionados; Esc → limpa a seleção. Sem seleção, a tecla segue para os outros atalhos. Os campos do painel param a propagação, então nada disso vale com o foco num campo.
- O cursor sair do viewport desiste do gesto (o documento não muda).

## Grupo (`app/src/editor/grouping.rs`, sem UI)

Vale para formas, paredes e objetos; luzes e notas não agrupam.

- A unidade do clique é o grupo: clicar num membro não selecionado seleciona o grupo; Shift soma ou tira o grupo inteiro; a caixa que toca um membro o pega. Clicar num item **já selecionado** mantém a seleção (é o que deixa mover o item isolado). A abertura não entra em grupo.
- Duplo clique com a Selecionar (`isolate_at`, chamado por `SelectionState::double_click`): num membro, seleciona só ele. Parede agrupada: o primeiro duplo clique isola; com ela já isolada, o seguinte divide o segmento.
- `group_command(&MapEditing, &dyn IdSource) -> Option<EditCommand>`: 2+ selecionados → um `Replace*` com o mesmo `GroupId` novo (dois grupos viram um); menos de 2 ou já um grupo inteiro → `None`.
- `ungroup_command(&MapEditing)`: solta todos os membros dos grupos tocados pela seleção; sem grupo → `None`.
- `selected_group(&MapEditing) -> Option<GroupId>`: a seleção é exatamente um grupo inteiro (2+, sem abertura junto).
- Mover, apagar, estilo e as demais ações valem só sobre o que está selecionado.
- Na tela (`routes/editor/group_events.rs`): Ctrl+G agrupa e Ctrl+Shift+G desagrupa; com 2+ formas, paredes ou objetos a tecla nunca chega ao WebView2. No fim das barras da seleção (formas, paredes e a linha da tinta dos objetos), o botão "Agrupar" (2+ que não são um grupo) ou "Desagrupar" (grupo inteiro ou membro isolado, inclusive o grupo que sobrou com 1); item solto não tem botão. Salvamento parado ou camada recusando: sem atalho nem botão. Com um grupo inteiro, o título dos objetos é "Grupo de N objetos" e o rodapé diz "Duplo clique pega um item · Ctrl+Shift+G desagrupa".
- Testes: `editor::grouping`, `routes::editor::tests::{grouping, group_keys}`.

## Gesto (`app/src/editor/selection_gesture.rs`, sem UI)

- `LayerSelection { shapes, selected }` (a camada ativa): `bounds()`, `topmost_at(point)`, `handle_under(camera, at)`, `hover_cursor(point, handle)`.
- `SelectionGesture::{Idle, Moving { start, delta }, Resizing { handle, start_bounds, bounds }, BoxSelecting { start, end, additive }}`: `press(layer, point, handle, shift) -> (gesto, Option<seleção nova>)`, `drag(point, snap, shift) -> Result<(), WorldError>`, `preview(layer) -> Option<Vec<AreaFill>>`, `marquee()`, `cursor()`, `release(layer_id, layer) -> Option<SelectionRelease::{Command(EditCommand), Select(Vec<ShapeId>)}>`.
- `selection_key(&Key) -> Option<SelectionKey::{Delete, Clear}>`, `remove_selected(layer, ids) -> Option<EditCommand>`.
- `selection_gesture/handle.rs`: `SelectionHandle` (8, `ALL` no sentido horário, `position(bounds)`, `is_corner()`) e `SelectionCursor::{Move, Resize(handle)}` com `class()` → `editor-viewport--move`, `--resize-nwse`, `--resize-nesw`, `--resize-ew`, `--resize-ns`.

## Na tela (`routes/editor/viewport_pane.rs` + `viewport_pane/selection.rs`)

- `SelectionState` (`Copy`, sinais do gesto e do cursor parado): `use_new`, `cancel`, `press`, `track`, `release`, `cursor_class`, `shown`. O `ViewportPane` recebe `editing`, `selecting` e `selects`; com `selects` o botão esquerdo é da seleção (o pan pelo meio/direito/espaço vem antes).
- Prévia: durante mover/redimensionar o viewport desenha um **clone do documento** com o `ReplaceShapes` aplicado (a forma original some até soltar, a ordem de desenho fica); a caixa da seleção segue a prévia.
- Cursor: a classe do gesto em curso ou do cursor parado vai junto da do `main`, menos quando o pan manda (Mão, espaço, arraste).
- `use_cancel_gestures_on_change((drawing, selecting, scatter, painting), tool, editing)`: trocar ferramenta ou camada ativa (ou a camada passar a recusar) desiste do traço, da pintura e do gesto; fora da Selecionar ou com a camada recusando, limpa a seleção. `SelectionState::key(editing, key, editable)`.

## Overlay (`app/src/editor/viewport/selection_overlay.rs`)

- `Viewport { selection: Option<SelectionView { bounds, marquee, resizable, vertices, midpoints, picked, ends, object_frame, lights }> }` (as 8 alças só com `resizable`; `rect.vertex-handle` e `circle.midpoint-handle` na parede com alças) desenha `g.selection-overlay` depois do grid e da cruz de origem e antes da prévia do traço: `rect.selection-box` (tracejado 1,5 px em `--color-selection`, preenchimento a 8 %), 8 `rect.selection-handle` de 8 px (`--color-card` com borda em `--color-selection`) e `rect.selection-marquee` (a caixa em arraste, mesmo traço). `(1,1)-(12,5; 7)` a 70 px com origem `(−1,−1)` → `x=140 y=140 width=805 height=420`.

## Barra de estilo da seleção (`routes/editor/style_dock.rs`)

- Com seleção, a barra do topo do viewport ([`desenho.md`](desenho.md)) mostra "1 forma selecionada" / "<n> formas selecionadas" (plural do Fluent) no lugar de "Próxima forma", e cada mudança vira `StyleEdit::command(shown, layer, ids)` em `MapEditing::execute` (um passo de undo).
- `SelectedShapes::of(shapes, selected)`: `ids` na ordem de desenho, `style` = o da primeira (parte desligada com a cor padrão), `mixed: MixedStyle { fill, outline }` (cor, espessura **ou** ligado diferem). Parte mista: amostra listrada "várias", nenhuma espessura marcada, popover com hex vazio. Mista inclui cor × textura ou texturas diferentes (a comparação é a da `Paint` inteira, escala incluída): o popover abre na aba Cor e a aba Textura não marca nenhuma textura; escolher uma textura (ou mudar a escala de uma textura única) vira **um** `SetShapeStyle` para todas as selecionadas, um passo de undo.
- `command`: mexer no preenchimento manda `SetShapeStyle { fill: Some(edited.fill_color()), stroke: None }` (`Some(None)` desliga); mexer no contorno, `stroke: Some(edited.stroke())`, com `fill: None` (a outra parte de cada forma fica).
- Rodapé com seleção (e camada livre): `editor-selection-hint` ("Arraste uma alça para redimensionar … · X e Y espelham · ] e [ mudam a ordem").

## Espelho e ordem (`editor/shape_actions.rs` e `editor/wall_actions.rs`, sem UI)

- `ArrangeAction::from_key`: `X`/`Y` espelham, `]`/`[` mudam a ordem; com Ctrl, Meta ou Alt não age (lê `ObjectAction::from_key`).
- Espelho: um só eixo, no centro da caixa da seleção (nas paredes, `selection_bounds`), sem arredondar; a seleção não leva célula nem traço, então o arredondamento de `AreaFill::mirrored` não entra. `shape_command` → `ReplaceShapes`; `wall_command` → `ReplaceWalls` (as portas e janelas viram junto, `Wall::mirrored`). A textura continua ancorada no mapa.
- Ordem: `ArrangeShapes`/`ArrangeWalls` para o topo ou o fundo de **todos** os itens da camada (tinta inclusive), sem trocar os escolhidos entre si; já na ponta → nenhum comando (a tecla é usada mesmo assim).
- Na tela: `SelectionStyle::selection_key` tenta objetos, depois formas e paredes (`style_dock/drawn.rs`), depois a abertura; só vale com `selects` (camada travada ou outra ferramenta não age; com o Pincel, `[`/`]` mudam o tamanho). Os 4 botões das barras são `ArrangeButtons` (`editor/frame/arrange_buttons.rs`), que também dá `ActionButton`, `MirrorButtons` e `OrderButtons` à barra dos objetos.
- Testes: `editor::shape_actions`, `editor::wall_actions`, `editor::frame::arrange_buttons`, `routes::editor::tests::arrange`.

## Paredes e aberturas

Numa camada de Paredes a Selecionar usa outro gesto; a seleção é `WallSelection { walls, openings }`, separada da de formas (nunca as duas: cada uma só guarda o que existe na camada ativa).

- Puro em `app/src/editor/wall_selection.rs`: `pick_at(walls, point, margem)` (distância ≤ meia espessura + `WALL_REACH_PX` = 6 px de tela; a abertura sob o ponto vence a parede), `WallGesture::{Idle, Moving, Boxing}`, `selection_bounds`, `remove_wall_selection`, `SelectedWalls::{of, restyle}`.
- Clique, Shift e clique no vazio como nas formas; a caixa pega só **paredes** (a caixa delas, com meia espessura, toca o retângulo). Arrastar uma abertura a desliza, e as pontas mudam a largura ([`paredes.md`](paredes.md)). Com uma só parede selecionada há alças de vértice, que vencem o mover ([`paredes.md`](paredes.md)).
- Mover: o mesmo deslocamento com snap das formas, um `ReplaceWalls`; as aberturas mantêm `segment` e `center`.
- Del: `RemoveWalls` e, para aberturas de paredes que ficam, `ReplaceWalls` sem elas; com os dois, um `Batch` (um passo de undo).
- Barra: "<n> paredes selecionadas" (`WallStyleBar` com `mixed_thickness` / `mixed_paint`); cada mudança troca só aquela parte em todas, num `ReplaceWalls`. Uma abertura só: a barra da abertura ([`paredes.md`](paredes.md)); várias aberturas sem parede: sem barra. Rodapé: `editor-wall-arrange-hint` com parede selecionada; `editor-wall-selection-hint` só com aberturas.
- Na tela: `viewport_pane/wall_gesture.rs` (`WallPointer`), chamado pelo `SelectionState`; a caixa não tem alças.
- Testes: `editor::wall_selection`, `routes::editor::tests::wall_selection`.

## Testes

- `cargo test -p daidalos-app editor::selection_gesture`: forma de cima, só formas (traço, célula, buraco da borracha), recorte movido junto, outra camada, Shift, caixa encostando na borda, Shift na caixa, mover com e sem snap, alça de canto e Shift, alça de lado, travar em 0,5, várias formas no `fitted`, alça a 6 px, cursor, teclas (sem UI; testes em `selection_gesture/tests.rs`).
- `editor::viewport::selection_overlay` e `editor::frame::shape_style`: SVG por `dioxus-ssr` (caixa e alças nos pixels da tela `#editor-formas`) e o estilo da seleção sem UI (primeira forma, partes mistas, preenchida × só contorno).
- `routes::editor::tests::selection`: a moldura com mouse serializado — mover duas formas com snap e um Ctrl+Z volta tudo, alça de canto, caixa + Del, Esc tira a barra, repintar duas formas pelo popover num passo, camada travada não seleciona.

## Armadilhas

- A barra nasce no render do clique que seleciona: os ids de ouvinte do `mount` do teste não a têm. `click` e `pointer` (em `tests/drawing.rs`) devolvem os `Listeners` do render; `select_both` junta os de todos os renders com `Listeners::and`.
