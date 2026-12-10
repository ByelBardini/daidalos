# Iluminação no editor

Hub: [`../editor.md`](../editor.md). Valores, documento, comandos e sombras: [`../core/iluminacao.md`](../core/iluminacao.md). Componentes: [`../app/interface-moldura.md`](../app/interface-moldura.md).

## Painel "Iluminação do mapa"

- `editor/frame/lighting_panel.rs` (`LightingPanel`), sempre visível abaixo de Camadas quando há documento. Só emite `LightingSettings` novos; `routes/editor/lighting_events.rs` os grava por `EditCommand::SetLighting`, então cada ação é um passo de undo.
- Desligada: só a chave "Iluminar o mapa" e o aviso. Ligada: atalhos, "Escuridão" e "Cor do ambiente" (`ColorPopover`, sem a aba Textura).
- Atalhos (valores só no app): Dia `#ffffff`/0 · Entardecer `#6b3f2a`/45 % · Noite `#1b2440`/70 % · Breu `#000000`/100 %. Marcado só quando cor **e** escuridão batem.
- A escuridão vira comando só no `change` (ao soltar); o número acompanha o arraste. Escolher o valor que já está não gera passo.
- Salvamento parado: a seção continua visível, com tudo desabilitado.

## Camada de Iluminação

O "+" de Camadas oferece "Camada de iluminação" (`LayerKind::Lighting`), criada como "Iluminação <n>" acima da ativa.

## Luz no viewport (`editor/viewport/lighting_layer.rs`)

- `LightingLayer { camera, size, document }`, montado pelo `Viewport` depois das camadas e antes do grid; grid, cruz, seleção e prévia ficam sem escurecer. Com a iluminação desligada não desenha nada.
- Um `g.lighting` com `mix-blend-mode:multiply;isolation:isolate` e `opacity="0.85"` (teto de escuro **só do editor**; não está na cena do core).
- Dentro, na ordem: `rect.lighting-base` (`LightScene::base`, a vista toda) → `.lighting-area` (`fill` + `fill-opacity`) → `<defs>` com um `radialGradient` por luz (`userSpaceOnUse`, cheio até `1 − softness`, zero no raio) e um `polygon.lighting-light` por luz (o polígono de visibilidade, `mix-blend-mode:screen`) → `.lighting-darkness` (preto + `fill-opacity`).
- Culling: área e escuridão pela caixa da geometria, luz pela caixa de `posição ± raio`. Os ids `lighting-light-<n>` contam só as luzes desenhadas.
- `LightSceneCache` guarda a `LightScene` do último documento (comparado por valor: a tela entrega uma cópia nova a cada redesenho). Pan e zoom só refazem a conversão pela `Camera`.
- Testes em `lighting_layer/tests.rs` (`dioxus-ssr` + cache). Desempenho com 100 luzes: [`cena-de-carga.md`](cena-de-carga.md).

## Ferramenta Luz (I)

- Só numa camada de Iluminação visível e destravada (`LayerKind::needed_by`); fora dela o botão fica desabilitado e o rodapé diz o motivo.
- `editor/light_placing.rs` (`LightPlacing`, sem UI): o estilo da próxima luz (padrão `LightSource::DEFAULT`) e `placed_on(id, (com_snap, sem_snap), documento)`, que encosta a luz para fora da parede (`nudge_off_walls`).
- `routes/editor/viewport_pane/light_gesture.rs` (`LightToolState`): o `mousedown` vira um `AddLights` com id de `IdSource::light_id`; sob o cursor, `DraftShape::Light` (centro e círculo do raio) e a cruz do snap (`SnappedCursor`, o mesmo da ferramenta Objeto).
- Barra "Próxima luz": `editor/frame/light_bar.rs` (`LightBar { title, source, on_change, mixed, children }`): Raio, Suavidade, Intensidade (`BarSlider`, o mesmo da Dispersão) e cor. Os controles só avisam ao soltar, então cada gesto é um `on_change` com um `LightEdit` (só o valor mexido); `mixed: LightMix` mostra "—"; `children` são as ações no fim da barra.

## Marcadores (`editor/viewport/light_markers.rs`)

Um `circle.light-marker` (8 px de tela, na cor da luz) por ponto de luz das camadas **visíveis**, travadas inclusive, com a iluminação ligada ou não. Vão por cima do grid e da cruz de origem, fora do `g.lighting`, e por baixo da seleção e da prévia.

## Ferramenta Área de luz (A)

- Mesma regra de camada da Luz (`LayerKind::needed_by`).
- `editor/area_drawing.rs` (sem UI): `AreaBrush { shape: AreaShape, tint: AreaTint }`. Padrão: Retângulo e "Ambiente" `#ffffff`/0. `AreaTint` guarda cor e escuridão enquanto a escuridão mágica está escolhida; `effect()` dá o `AreaEffect` e `area(id, geometria)`, a `LightArea`.
- O traço é o das formas: o viewport recebe `AreaToolState::stroke_tool(ativa)` (Retângulo, Elipse ou Polígono), então snap, Alt, Shift, Enter, Backspace, Esc e forma degenerada são os de [`desenho.md`](desenho.md). Trocar a forma na barra desiste do traço em curso.
- `routes/editor/viewport_pane/area_gesture.rs`: o traço pronto vira um `AddAreas` (id de `IdSource::area_id`). `use_commit` é **um** callback que decide pela ferramenta ativa: passar outro handler ao `ViewportPane` faria o Dioxus reapontar o antigo (o das formas) para o novo.
- Rodapé: "Arraste para desenhar a área"; no Polígono, a dica do polígono.
- Barra "Próxima área": `editor/frame/area_bar.rs`. `AreaBar { title, tint, on_change, mixed, shapes, children }` (efeito; no "Ambiente", Escuridão ao soltar e cor; `on_change` recebe um `AreaEdit`) e `AreaShapeChoice { shape, on_pick }`, que a barra da seleção não usa.

## Selecionar (V) na camada de Iluminação

- Puro em `editor/light_selection.rs`: `LightingPick { lights, areas }` (no `MapEditing`: `lighting_selection`, `select_lighting`, `active_lights`, `active_areas`), `LightingLayerSelection`, `LightingGesture`. O gesto embrulha o `SelectionGesture` das formas, então snap do deslocamento, alças, Shift (proporção) e caixa são os de [`selecao.md`](selecao.md).
- Clique: o marcador da luz (8 px de tela) vence a área de cima. Shift soma ou tira. A caixa pega as luzes dentro dela e as áreas que ela toca.
- Mover leva luzes e áreas juntas; as 8 alças só existem com **só áreas** selecionadas. Com os dois tipos, um `Batch` (um passo de undo). Soltar sem mudar não cria passo.
- Desfazer no meio do arraste desiste do gesto (a pega guarda a `revision()` do aperto).
- Ctrl+D copia a (+0,5; +0,5) e seleciona as cópias; Del apaga (`LightingAction`, em `light_selection/edit.rs`).
- Barra (`routes/editor/style_dock.rs`): só luzes → `LightBar`; só áreas → `AreaBar` sem a forma; os dois → "<n> itens selecionados". Sempre com duplicar e apagar. A edição muda só o valor mexido em cada item (`restyled_lights`, `restyled_areas`); escuridão e cor não mexem na escuridão mágica; com os dois efeitos juntos nenhum fica marcado.
- Overlay: cada luz selecionada ganha `rect.selection-box` de 28 px e `circle.selection-radius` (`SelectionView::lights`); as áreas, a caixa da união delas.
- Rodapé: `editor-light-selection-hint`, ou `editor-area-selection-hint` com só áreas.
- Na tela: `viewport_pane/light_selection.rs` (`LightingPointer`, `apply_lighting_action`), chamado pelo `SelectionState`.
- Testes: `editor::light_selection`, `routes::editor::tests::light_selection`.

## Contornos das áreas (`editor/viewport/area_outlines.rs`)

Um `rect`/`ellipse`/`polygon.area-outline` (tracejado em `--color-guide`) por área das camadas **visíveis**, travadas inclusive, com a iluminação ligada ou não. Vão por cima do grid, logo antes dos marcadores de luz.
