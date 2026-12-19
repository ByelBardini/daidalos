# Ferramenta Objeto, Dispersão e seleção de objetos

Colocar, espalhar e editar objetos na camada de Objetos. Hub: [`../editor.md`](../editor.md). Desenho dos objetos: [`viewport.md`](viewport.md). Painel Objetos (props e HTML): [`../app/interface-moldura.md`](../app/interface-moldura.md). `PlacedObject` e comandos: [`../core.md`](../core.md).

## Onde mora

| Arquivo | O que faz |
| ------- | --------- |
| `app/src/editor/object_placing.rs` | `ObjectPlacing` (sem UI): o escolhido (`ObjectChoice`), giro, escala, espelhos (`Mirror`), tinta (`retint`), roda, teclas, `object_at(id, posição)`, `placed_on` (com o encosto na parede) e `off_walls` |
| `app/src/editor/frame/objects_panel/choice.rs` | `ObjectChoice { asset, size, light, blocks_light }`: quem monta a escolha diz com o que o objeto nasce (`of_pack`, `of_kit`, `upload`) |
| `app/src/editor/frame/objects_panel/kits.rs` | Os kits no painel: o kit aberto em grupos, os achados pela busca, "Importar kit…" e "Remover kit" |
| `app/src/editor/frame/objects_panel/tags.rs` | Tags no painel: `TagBoard` (lê e grava o `AssetTagStore`), `TagSearch` (nome ou tag), atalhos, menu "Tags…" do bloco e o diálogo |
| `app/src/editor/frame/objects_panel/shelf_combobox.rs` | `ShelfCombobox`: o campo "Tema" com busca por nome de tema ou kit; emite a `Shelf` escolhida em `on_pick` |
| `app/src/services/objects/pack.rs` | Catálogo do set; `PackObject::light()` e `blocks_light()` |
| `app/src/editor/frame/object_bar.rs` | `ObjectBar`: título, Giro, Escala e botões de ícone com dica (espelhos; na seleção, ordem, duplicar e apagar) (CSS `.object-bar__*`) |
| `app/src/routes/editor/viewport_pane/object_gesture.rs` | `ObjectToolState`: liga ponteiro, painel, roda, teclas e barra; emite `AddObjects` |
| `app/src/editor/viewport/draft_overlay.rs` | `DraftShape::Object`: a prévia a 50 % (`image.draft-object`, sem `<defs>`) |
| `app/src/editor/scatter_painting.rs` | `ScatterPainting` e `ScatterBrush` (sem UI): marcados, valores da barra, traço e `objects(ids)` |
| `app/src/editor/scatter_painting/sets.rs` | O pincel e o conjunto salvo (`ScatterSet`): `apply`, `is_changed_from`, `as_set` |
| `app/src/editor/frame/scatter_bar.rs` | `ScatterBar`: Raio, Densidade, Escala mínima/máxima, "Girar ao acaso" (controles em `frame/bar_slider.rs` e `bar_number.rs`) |
| `viewport_pane/scatter_gesture.rs` | `ScatterToolState`: semente, arraste, `AddObjects` ao soltar; `apply`, `is_changed_from` e `as_set` do pincel |
| `routes/editor/scatter_sets.rs` | Os conjuntos ligados ao store: lista, escolhido, gravações e falhas (`use_scatter_sets`) |
| `app/src/editor/object_selection.rs` (+ `object_selection/gesture.rs`, `action.rs`, `lighting.rs`) | A Selecionar sem UI: `ObjectLayerSelection`, `ObjectGesture`, `ObjectAction`, `ObjectLighting` (o que a barra mostra) e `ObjectLightEdit` (`Emits`, `Light`, `Blocks`) |
| `editor/frame/object_light_controls.rs` | `ObjectLightControls`: a linha da luz na barra da seleção |
| `editor/frame/object_tint_controls.rs` | `ObjectTintControls`: a linha "Tinta" (seleção e próximo objeto) |
| `editor/object_selection/tint.rs` | `TintEdit` (`Color`, `Strength`, `Clear`) e `ObjectTint` (o que a linha mostra) |
| `routes/editor/style_dock/objects.rs` | A barra dos selecionados ligada aos comandos |
| `app/src/editor/map_editing/object_pick.rs` | `object_selection`, `select_objects`, `active_objects` |
| `viewport_pane/object_gesture.rs` | `ObjectPointer` (gesto e prévia), `apply_object_action` (barra e teclado), `apply_object_light` e `apply_object_tint` |

## Comportamento

- Só age (`places`) com mapa, camada de Objetos ativa, visível e destravada, e salvamento andando. Fora disso não há painel, barra nem prévia, e o rodapé diz o motivo.
- Clique esquerdo: `AddObjects` com um objeto (um passo de undo), centro em meia célula (snap do rodapé XOR Alt), id de `IdSource::object_id` (sem ela, só log). Sem objeto escolhido, nada.
- Shift+roda gira 15° (para baixo soma; lê `deltaY` ou, se zero, `deltaX`). Alt+roda muda a escala em 10 pontos (para cima aumenta), presa em 0,1..=10. Na ferramenta Objeto essas rodas nunca dão zoom; a roda sozinha segue no zoom.
- X e Y (sem Ctrl, Alt ou Meta) espelham; os botões da barra também.
- O escolhido, o giro, a escala, os espelhos e a tinta ficam na tela enquanto o mapa está aberto, inclusive ao trocar de ferramenta.

## Luz e sombra ao nascer

- Acesos (intensidade 0,9, suavidade 0,5; cor e raio): `tocha` `#ffb45c` 6, `vela` `#ffcf8a` 2, `lanterna` `#ffd9a0` 5, `braseiro` e `lareira` `#ff9a4a` 5, `fogueira` `#ff8c3a` 7, `poste` `#ffe2b0` 6.
- Bloqueiam a luz: `pilar`, `estante`, `pedregulho`, `caixas-empilhadas`, `estatua`, `arvore`, `pinheiro`.
- Objeto de kit nasce com a `luz` e o `bloqueia_luz` do índice do kit ([`../app/kits.md`](../app/kits.md)); reimportar o kit com outros valores não muda o que já está no mapa.
- Os outros do set e os importados avulsos nascem sem nada. Vale para a Objeto e a Dispersão; objeto já no mapa não muda. A luz vem na `ObjectChoice`: o `ObjectRef` sozinho não diz, porque avulso e kit são o mesmo `Upload { hash }`.
- Só o objeto aceso é encostado (`nudge_off_walls`, ver [`../core/iluminacao.md`](../core/iluminacao.md)): na Objeto, para o lado do cursor sem snap, inclusive na prévia; na Dispersão, para o lado do ponto do traço (amostra do cursor) mais próximo do objeto. Mover um objeto depois não o encosta.

## Kits no painel

- Só com o `KitHost` no contexto. O combobox "Tema" ganha o grupo "Kits" (só com algum kit) entre os temas e "Seus objetos"; o `data-value` da opção é `kit:<nome>`.
- O combobox (`objects_panel/shelf_combobox.rs`) filtra temas, kits e "Seus objetos" pelo nome, sem acento nem caixa. Abre no clique ou nas setas, na prateleira atual; Enter escolhe, Esc, `blur` ou outro clique no campo desistem.
- Kit aberto: contagem e "Remover kit", objetos da raiz primeiro e uma seção por subpasta, sem "Seus objetos". Kit que sai da lista (aqui ou na tela Kits) devolve o tema a Masmorra.
- A busca olha o set inteiro, todos os kits (um bloco por kit, com o nome dele) e os avulsos, mesmo com um kit aberto.
- Miniaturas só do que é desenhado, guardadas por hash enquanto o painel está montado e relidas quando o catálogo muda ou entra um avulso.
- O painel emite `Imported` quando o `KitRevision` difere do último visto, começando no inicial: uma importação que terminou com o painel desmontado é avisada quando ele volta.

## Tags no painel

- Só com o `Arc<dyn AssetTagStore>` no contexto (`main.rs`, nas duas cenas); sem ele o painel não tem menu, atalhos nem busca por tag. Regra das que valem e store em [`../app.md`](../app.md).
- A busca casa nome **ou** tag, sem acento nem caixa, no set, nos avulsos e em todos os kits.
- Sob a busca, as tags em uso em ordem alfabética; clicar põe o nome no campo (`aria-pressed` na que está lá), clicar de novo limpa. Sem tag, não há fileira.
- "…" (no hover e no foco) ou botão direito abre o menu "Tags…", que abre o `TagsDialog` (contador `object-tags-count`); o "…" não marca o objeto. Lidas ao montar o painel e relidas depois de salvar.
- Índice ilegível: aviso, busca só por nome, sem menu nem atalhos. Gravação recusada: "Não deu para salvar as tags." até a próxima que der certo.
- O "…", o menu e o diálogo param as teclas; o bloco em si não (X e Y seguem como atalho depois de escolher o objeto).

## Dispersão (S)

- Só age (`scatters`) nas mesmas condições da Objeto; mostra o painel, a barra e o círculo do raio sob o cursor.
- No painel, cada clique marca ou desmarca; a marcação é própria da Dispersão (a da Objeto não muda) e fica em memória. Sem marcado, o rodapé diz "Escolha um ou mais objetos no painel para espalhar" e o arraste não faz nada.
- Padrões: raio 1,5 (0,5–10, passo 0,5), densidade 3 (1–10), escala 60–110 % (10–300 %, passo 10; a mínima e a máxima se empurram), giro ao acaso ligado. Shift+roda muda o raio em passos de 0,5.
- Arraste: prévia a 50 % (`DraftShape::Scatter`, com `<defs>` de ids `draft-*`); soltar cria um `AddObjects` só. A prévia e o criado saem de `scatter_along` com a mesma semente, tirada dos bytes de um id novo da `IdSource` (uma por arraste). Teto de 500 por arraste.
- Sem snap e sem espelho. Esc, sair do viewport ou trocar de ferramenta ou camada desiste.
- Objeto importado ausente não aparece na prévia.
- Conjunto ([`../app.md`](../app.md)): `apply` troca os marcados pelos do conjunto, na ordem dele (objeto repetido entra uma vez), prende a barra nas faixas e desiste do arraste. `is_changed_from` compara com o que o `apply` deixaria (valor preso não conta, nem a ordem das marcas; outro tamanho, luz ou bloqueio conta). `as_set` recusa sem marcado ou com mais de 100.
- Seletor no painel (só com `ScatterSetStore` no contexto): a lista é lida ao abrir o editor e relida depois de cada pedido; o escolhido e as marcas duram enquanto o mapa está aberto, os conjuntos valem entre mapas e execuções. Salvar e renomear deixam o conjunto escolhido; "Sem conjunto" e apagar mantêm as marcas. Gravação que falha mostra o aviso até a próxima operação que der certo; índice ilegível deixa só o aviso.
- `apply` não confere se o asset ainda existe (kit removido, importado apagado): fica marcado, sem bloco nem prévia, e a tela não avisa.

## Selecionar (V) na camada de Objetos

- Clique: o de cima sob o ponto, pela caixa girada. Shift soma ou tira; o arraste no vazio é a caixa (pega o que ela toca). Camada travada ou oculta não seleciona.
- A unidade do clique e da caixa é o grupo; o duplo clique num membro pega só ele ([`selecao.md`](selecao.md), "Grupo").
- Mover: com snap, o centro do objeto pego vai ao meio da célula e os outros andam o mesmo tanto.
- Com um objeto a caixa gira com ele (`OrientedBox`); com vários é a alinhada que envolve o conjunto. 4 cantos e a alça redonda 33 px para fora do lado de cima (`ScreenFrame`, usado no desenho e no acerto). Canto: escala uniforme a partir do centro, presa em 0,1..=10 para o conjunto todo. Redonda: gira em passos de 15° (Alt solta, sem depender do snap do rodapé). Vários giram e escalam em torno do centro do conjunto.
- X e Y viram cada um no lugar; Ctrl+D copia a (+0,5; +0,5) e seleciona as cópias; Del apaga. `]` traz para frente e `[` envia para trás (topo ou fundo da camada, sem trocar a ordem entre os escolhidos; `ArrangeObjects`). Barra "N objetos selecionados" com espelhos, ordem, Duplicar e Apagar; giro e escala mostram "—" quando diferem.
- Cada gesto ou ação é um passo de undo; soltar sem mudar não cria passo.
- Terceira linha da barra: "Emite luz" (com Raio, Suavidade, Intensidade e cor só enquanto ligada) e "Bloqueia luz". Valem para a seleção inteira, um `ReplaceObjects` por ação. Seleção mista: chave desligada com "—", e ligar iguala todos (a luz vira `LightSource::DEFAULT`, inclusive nos que já eram acesos). Desligar remove a luz (ligar de novo não recupera a antiga). Um controle muda só o seu valor em cada aceso; valores diferentes mostram "—".
- Ligar a luz num objeto já sobre a parede não o encosta. Mover, girar, escalar e duplicar mantêm luz e bloqueio.

## Tinta

- Linha "Tinta" na barra da seleção (a segunda) e na "Próximo objeto": amostra (seletor só com a aba Cor), "Intensidade" e, com tinta, "Tirar tinta". A Dispersão não tinge.
- A primeira cor entra com 60 %; trocar a cor mantém a intensidade; 0 % ou "Tirar tinta" gravam `None`; intensidade num objeto sem tinta usa branco (não muda a imagem).
- Na seleção, cada escolha é um `ReplaceObjects` e mantém o outro valor de cada um; sem mudança, nenhum passo. Cores diferentes (ter e não ter conta): amostra riscada; intensidades diferentes: "—".
- O deslizante mostra o valor no `input` e grava no `change`.
- O próximo objeto guarda a tinta no `ObjectPlacing`, inclusive ao trocar de escolha; a prévia já sai tingida.

## Armadilhas

- CSS do seletor dentro da linha da tinta: a regra precisa de `.object-bar--stacked .object-bar__tint .color-popover`; com duas classes a regra da barra empilhada ganha e o popover sai cortado à esquerda.
- A barra fica dentro do `main`: ela para `mousedown`, `mousemove`, duplo clique e roda, senão o clique num botão colocaria um objeto.
- Importar não muda o documento: quem desenha um objeto ausente (`MapLayers`, o aviso do painel) lê o sinal `editor::ObjectImports` do contexto, que `routes/editor.rs` soma no `Imported`.
- No teste de tela o viewport não tem tamanho: só a célula da origem é desenhada.
- Não usar `MountedData::scroll_to*` numa lista dentro do painel: no Dioxus 0.7 ele chama `scrollIntoView` sem `block` e puxa o `.side-panels` inteiro para cima. O combobox mexe só no `scrollTop` da lista (`reveal_script`).

## Testes

- `cargo test -p daidalos-app object`: `ObjectPlacing`, a barra, a prévia e a tela (`routes/editor/tests/objects.rs` `tests/object_selection.rs` e `tests/scatter.rs`, com os conjuntos em `tests/scatter/sets.rs`); a Dispersão sozinha: `cargo test -p daidalos-app scatter`.
