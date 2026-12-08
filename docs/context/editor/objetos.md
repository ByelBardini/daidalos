# Ferramenta Objeto, Dispersão e seleção de objetos

Colocar, espalhar e editar objetos na camada de Objetos. Hub: [`../editor.md`](../editor.md). Desenho dos objetos: [`viewport.md`](viewport.md). Painel Objetos (props e HTML): [`../app/interface-moldura.md`](../app/interface-moldura.md). `PlacedObject` e comandos: [`../core.md`](../core.md).

## Onde mora

| Arquivo | O que faz |
| ------- | --------- |
| `app/src/editor/object_placing.rs` | `ObjectPlacing` (sem UI): o escolhido (`ObjectChoice`), giro, escala, espelhos (`Mirror`), roda, teclas e `object_at(id, posição)` |
| `app/src/editor/frame/object_bar.rs` | `ObjectBar`: título, Giro, Escala e botões de ícone com dica (espelhos; na seleção, ordem, duplicar e apagar) (CSS `.object-bar__*`) |
| `app/src/routes/editor/viewport_pane/object_gesture.rs` | `ObjectToolState`: liga ponteiro, painel, roda, teclas e barra; emite `AddObjects` |
| `app/src/editor/viewport/draft_overlay.rs` | `DraftShape::Object`: a prévia a 50 % (`image.draft-object`, sem `<defs>`) |
| `app/src/editor/scatter_painting.rs` | `ScatterPainting` e `ScatterBrush` (sem UI): marcados, valores da barra, traço e `objects(ids)` |
| `app/src/editor/frame/scatter_bar.rs` | `ScatterBar`: Raio, Densidade, Escala mínima/máxima, "Girar ao acaso" |
| `viewport_pane/scatter_gesture.rs` | `ScatterToolState`: semente, arraste, `AddObjects` ao soltar |
| `app/src/editor/object_selection.rs` (+ `object_selection/action.rs`) | A Selecionar sem UI: `ObjectLayerSelection`, `ObjectGesture`, `ObjectAction` |
| `app/src/editor/map_editing/object_pick.rs` | `object_selection`, `select_objects`, `active_objects` |
| `viewport_pane/object_gesture.rs` | `ObjectPointer` (gesto e prévia) e `apply_object_action` (barra e teclado) |

## Comportamento

- Só age (`places`) com mapa, camada de Objetos ativa, visível e destravada, e salvamento andando. Fora disso não há painel, barra nem prévia, e o rodapé diz o motivo.
- Clique esquerdo: `AddObjects` com um objeto (um passo de undo), centro em meia célula (snap do rodapé XOR Alt), id de `IdSource::object_id` (sem ela, só log). Sem objeto escolhido, nada.
- Shift+roda gira 15° (para baixo soma; lê `deltaY` ou, se zero, `deltaX`). Alt+roda muda a escala em 10 pontos (para cima aumenta), presa em 0,1..=10. Na ferramenta Objeto essas rodas nunca dão zoom; a roda sozinha segue no zoom.
- X e Y (sem Ctrl, Alt ou Meta) espelham; os botões da barra também.
- O escolhido, o giro, a escala e os espelhos ficam na tela enquanto o mapa está aberto, inclusive ao trocar de ferramenta.

## Dispersão (S)

- Só age (`scatters`) nas mesmas condições da Objeto; mostra o painel, a barra e o círculo do raio sob o cursor.
- No painel, cada clique marca ou desmarca; a marcação é própria da Dispersão (a da Objeto não muda) e fica em memória. Sem marcado, o rodapé diz "Escolha um ou mais objetos no painel para espalhar" e o arraste não faz nada.
- Padrões: raio 1,5 (0,5–10, passo 0,5), densidade 3 (1–10), escala 60–110 % (10–300 %, passo 10; a mínima e a máxima se empurram), giro ao acaso ligado.
- Arraste: prévia a 50 % (`DraftShape::Scatter`, com `<defs>` de ids `draft-*`); soltar cria um `AddObjects` só. A prévia e o criado saem de `scatter_along` com a mesma semente, tirada dos bytes de um id novo da `IdSource` (uma por arraste). Teto de 500 por arraste.
- Sem snap e sem espelho. Esc, sair do viewport ou trocar de ferramenta ou camada desiste.
- Objeto importado ausente não aparece na prévia.

## Selecionar (V) na camada de Objetos

- Clique: o de cima sob o ponto, pela caixa girada. Shift soma ou tira; o arraste no vazio é a caixa (pega o que ela toca). Camada travada ou oculta não seleciona.
- Mover: com snap, o centro do objeto pego vai ao meio da célula e os outros andam o mesmo tanto.
- Com um objeto a caixa gira com ele (`OrientedBox`); com vários é a alinhada que envolve o conjunto. 4 cantos e a alça redonda 33 px para fora do lado de cima (`ScreenFrame`, usado no desenho e no acerto). Canto: escala uniforme a partir do centro, presa em 0,1..=10 para o conjunto todo. Redonda: gira em passos de 15° (Alt solta, sem depender do snap do rodapé). Vários giram e escalam em torno do centro do conjunto.
- X e Y viram cada um no lugar; Ctrl+D copia a (+0,5; +0,5) e seleciona as cópias; Del apaga. `]` traz para frente e `[` envia para trás (topo ou fundo da camada, sem trocar a ordem entre os escolhidos; `ArrangeObjects`). Barra "N objetos selecionados" com espelhos, ordem, Duplicar e Apagar; giro e escala mostram "—" quando diferem.
- Cada gesto ou ação é um passo de undo; soltar sem mudar não cria passo.

## Armadilhas

- A barra fica dentro do `main`: ela para `mousedown`, `mousemove`, duplo clique e roda, senão o clique num botão colocaria um objeto.
- Importar não muda o documento: quem desenha um objeto ausente (`MapLayers`, o aviso do painel) lê o sinal `editor::ObjectImports` do contexto, que `routes/editor.rs` soma no `Imported`.
- No teste de tela o viewport não tem tamanho: só a célula da origem é desenhada.

## Testes

- `cargo test -p daidalos-app object`: `ObjectPlacing`, a barra, a prévia e a tela (`routes/editor/tests/objects.rs` `tests/object_selection.rs` e `tests/scatter.rs`); a Dispersão sozinha: `cargo test -p daidalos-app scatter`.
