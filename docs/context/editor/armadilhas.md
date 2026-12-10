# Armadilhas do editor

Pegadinhas que valem para o editor inteiro. As do desenho, da seleção e do salvamento ficam no filho delas ([`desenho.md`](desenho.md), [`selecao.md`](selecao.md), [`salvamento.md`](salvamento.md)). Hub: [`../editor.md`](../editor.md).

- `WorldPoint` não tem constante de origem: a câmera inicial nasce de `WorldPoint::new(0.0, 0.0)?` (o `?` nunca falha com literal finito, mas o tipo pede).
- Sem foco, o webview manda o `keydown` ao `body` e nenhum handler do Dioxus o vê: a moldura precisa segurar o foco (`tabindex="-1"` + `set_focus` no `onmounted`) para os atalhos funcionarem. No build `--release` esse `set_focus` falha no WebView2 (log `editor frame did not take the focus`, `Deserialize("invalid type: null, expected a boolean")`): os atalhos só respondem depois do primeiro clique na moldura. Não corrigido.
- `EventHandler` só nasce dentro do runtime do Dioxus: no teste, um componente raiz cria o `on_select` em vez de `EventHandler::new` fora dele.
- Não troque o `EventHandler` passado a um componente conforme a ferramenta: o Dioxus reaponta o handler antigo para o novo. Passe um callback só, que decide pela ferramenta ativa (`AreaToolState::use_commit`).
- **Não verificado no app real (iluminação):** o painel, as ferramentas Luz e Área de luz, as barras, a seleção, marcadores e contornos só têm testes (SSR); no WebView2 só a cena de carga foi olhada (luzes, queda e sombras).
- `key` no `for` do `rsx!` vai no primeiro nó do bloco: com separador condicional antes do botão, embrulhe os dois num `Fragment { key: … }`.
- `InteractionLocation` não tem `element_coordinates`: ela vem de `InteractionElementOffset` (prelude). Para servir mouse e roda, `pointer_at(&**event)` (o `Event` embrulha um `Rc<…Data>`).
- `element_coordinates` é relativa ao alvo do evento: o SVG tem `pointer-events: none` para o alvo ser sempre o `main`. Ferramenta que precisar de clique em elemento do SVG troca para `client_coordinates` menos o retângulo do viewport.
- No `rsx!` do SVG, `aria_hidden` não existe em `svg`: use o atributo literal `"aria-hidden": "true"`.
- `cargo run -p daidalos-app --release` abre sem o `theme.css` (o `asset!` só resolve no bundle do `dx`): para ver ou medir a moldura de verdade, use `dx serve`/`dx build` e o executável em `target/dx/`.
- O contador de fps mede a cadência do `requestAnimationFrame` (a do monitor, 164 Hz na máquina do spike). Ele não vê o diff do Rust atrasando: para medir o conteúdo, conte as trocas do `d` do grid ([`spike-svg.md`](spike-svg.md)).
- `viewport.rs` com os testes passava de 500 linhas: os testes do grid estão em `viewport/tests.rs` e os da cena em `viewport/stress_layer.rs`.
- No SSR dos testes o viewport mede 0 × 0 e o culling some com as formas: teste da moldura que desenha confere o documento (`MapEditing`), não o SVG.
- O `Viewport` recebe o documento como `Rc<MapDocument>` refeito a cada mudança do `MapEditing`, e durante mover/redimensionar um clone com a prévia aplicada a cada `mousemove`: o custo com muitas formas não foi medido.
- **Não verificado no app real (paredes):** desenho, seleção, vértices e abertura só foram exercitados por testes (SSR e mouse serializado); aparência, cursores e duplo clique no WebView2 não foram conferidos.
- **Textura no app real:** o `<pattern>` com `<image>` (`data:` base64) de [`viewport.md`](viewport.md) só foi visto no WebView2 na cena de carga (traço e células); forma com textura num mapa aberto e textura importada não foram conferidas. Se a textura sair em branco ou sem repetir, suspeite do `patternUnits`/âncora e do `<image>` dentro do `<pattern>`. A forma com textura ausente leva `data-texture-missing="true"` e desenha a cor de reserva.
- **Não medido:** quanto do fps vai só para os `<pattern>` (um por id e escala, refeito quando o zoom muda o lado do ladrilho): a cena de carga os usa junto com as máscaras ([`cena-de-carga.md`](cena-de-carga.md)).
- **Não verificado:** o diálogo nativo do `rfd` (`NativeFilePicker::pick`, síncrono) bloqueia a thread da UI enquanto está aberto; o driver só cede o controle uma vez (`yield_once`) antes de abri-lo para o "Importando…" aparecer. Se travar a janela ou o autosave, o `pick` precisa ir para uma thread de bloqueio.
- **Caixa de altura zero:** um traço de pincel reto tem caixa geométrica sem altura (ou sem largura), e `mask`/`filter` com as unidades padrão (`objectBoundingBox`) o somem. Todo `<mask>` e `<filter>` de item usa `userSpaceOnUse` com região em pixels ([`viewport.md`](viewport.md)).
- **Não verificado no app real (pintura):** no WebView2 só a cena de carga foi olhada (traço suave com textura, traço duro e recortes em traços e células). Pintar de verdade (gestos, cursor, barra, prévia) e uma forma recortada e movida só têm testes (SSR e mouse serializado).
