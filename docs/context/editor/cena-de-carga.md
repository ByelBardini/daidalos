# Cena de carga (`--stress-scene`)

A cena sintética que mede o viewport SVG sob carga. O spike da spec §3: protocolo, números e decisão (**o SVG fica**) em [`spike-svg.md`](spike-svg.md). Hub: [`../editor.md`](../editor.md).

- `app/src/launch_options.rs`: `LaunchOptions::parse(args)` recebe os argumentos do `main.rs` (o primeiro, o nome do programa, fica de fora). `--stress-scene` → `SceneMode::Stress`; `--mcp` → o servidor, sem janela ([`../mcp.md`](../mcp.md)); qualquer outro → `LaunchOptionsError::UnknownArgument` ("unknown argument `--x`, expected one of: --stress-scene, --mcp"), e o `main` sai com código 2 antes da janela. O `main` põe o `SceneMode` no contexto (`with_context`); o `EditorScreen` lê com `try_consume_context` (sem ele, `Normal`), então `VirtualDom::new(EditorScreen)` continua valendo.
- `app/src/editor/stress_scene.rs`: `StressScene::generate(seed)` com PRNG próprio (Park–Miller, sem crate): 3.000 `PlacedObject` do set inicial (os 63 do `ObjectPack` em rodízio, no tamanho do pacote, centro de célula em `0..200`, giro de 37° em 37°, escala 1, sem espelho, `blocks_light` o do catálogo) e 300 `StressWall { corners }` (2 a 4 cantos em `0..=200`, trechos ortogonais de 2 a 6 células). Mesma semente, mesma cena. `STRESS_SCENE_SEED = 7`; as paredes são as mesmas do spike.
- Tinta: 1 em cada 10 objetos (300 dos 3.000, pelo índice, sem gastar sorteio), com 4 cores em rodízio a 60 %.
- Luz: 100 `PointLight` em centro de célula (sorteados depois das paredes), com as 7 luzes do catálogo em rodízio. `lit_document()` devolve um `MapDocument` com a iluminação ligada (ambiente de noite) e as luzes, paredes e objetos. O `Viewport` usa esse documento só no `g.lighting`, nos contornos e nos marcadores; o desenho continua no `g.stress-scene`.
- Chão pintado (`stress_scene/painting.rs`, sorteado depois das luzes, então o resto não muda): 400 itens na camada de Chão, 3 traços para cada trecho de células. 300 traços (40 pontos em quartos de célula, 1 a 4 de largura, metade com desfoque 0,6), 100 trechos de 5×8 células e 100 recortes de 4 células (50 em traços, 50 em trechos, metade suaves); 2/3 com textura do pacote, 1/3 em cor lisa. `painted_document()` devolve um documento só com o chão, que o `Viewport` desenha com `MapLayers` por baixo do `g.stress-scene`.
- `app/src/editor/viewport/stress_layer.rs` (submódulo do viewport, reexportado por ele): `visible_objects` (os objetos cuja caixa toca a vista), `wall_path` (as paredes cuja caixa toca as células visíveis, `M…L…` pelos cantos), `wall_stroke_width` (0,25 célula × zoom). Os objetos saem pelo mesmo caminho das camadas de Objetos (`object_layer`: `<image>` uma vez no `<defs>`, um `<use>` por objeto). O `Viewport` desenha `g.stress-scene` entre o fundo e o grid só com `scene: Some(Rc<StressScene>)`.
- `app/src/editor/fps_meter.rs`: `FrameMeter` (janela de 120 intervalos, `record` recusa negativo ou não finito), `FrameStats` (mediana, p95 pelo posto mais próximo, `fps() = 1000 ÷ mediana`) e `FrameRateReadout { Off, Waiting, Measured }`. `collect_frame_times(meter)` roda um laço de `requestAnimationFrame` por `document::eval`, recebe lotes a cada 250 ms (`dioxus.send`) e loga mediana e p95 a cada segundo. Só é chamado na cena de carga (`use_future` no `StressState` de `routes/editor/stress.rs`).
- Na cena de carga a câmera abre a 25 % com origem `(−1, −1)`, o rodapé mostra `span.status-bar__fps` depois do snap e a dica vira `editor-stress-scene-hint`. Não há documento aberto (`lit_document` e `painted_document` só alimentam o viewport): pintar, camadas e salvamento ficam de fora; o `IdSource` está no contexto mesmo assim.

## Carga com objetos reais (2026-12-07)

Mesma máquina e mesmo protocolo de [`spike-svg.md`](spike-svg.md) (build `dx --release`, entrada pelo CDP, viewport 956×720, monitor 164 Hz), 3 execuções. Duas diferenças: o arraste começa **para dentro** do mapa (a tela fica cheia o tempo todo) e foi anotada a contagem de `<use>` na tela. A medida é a troca de conteúdo do SVG por segundo, não o `requestAnimationFrame`.

| Cenário | Objetos na tela (mediana) | Atualizações/s (3 execuções) | Intervalo mediana / p95 (ms) | Meta ~60 |
| ------- | ------------------------- | ---------------------------- | ---------------------------- | -------- |
| pan a 100 % | ~15 | 97, 155, 113 | 6,1–6,7 / 12–24 | atinge |
| pan a 25 % (zoom de abertura) | ~185 | 56, 89, 80 | 11–16 / 17–33 | no limite (1 execução abaixo) |
| pan a 14 % (zoom mínimo) | ~550 | **37, 36, 25** | 24–38 / 42–57 | **não atinge** |
| zoom, um giro por quadro (~0,6 s) | até 134 | 60, 90, 59 | 8–13 / 28–42 | no limite |
| zoom, giros pelo CDP (~1 s) | até 153 | 43, 45, 40 | 23–25 / 26–30 | inconclusivo (ritmo da entrada) |

Nada foi otimizado. Os 156–159/s do spike no zoom mínimo eram com `rect` liso, e lá o arraste saía do mapa: os números não são comparáveis um a um. A causa não foi isolada (rasterização das imagens no WebView2 ou o diff no Rust). Ficaram **sem medir**, por a cena não ter documento: o painel Objetos com 3.000 colocados e a prévia da dispersão (até 500 `<use>` por movimento).

## Carga com 100 luzes (2026-12-09): reprovada no pan a 25 %

O pan a 25 % fica abaixo da régua também com a iluminação desligada. Números em [`spike-svg.md`](spike-svg.md), seção "Com iluminação". Nada foi otimizado.

## Carga com chão pintado (2026-12-10): reprovada no pan a 25 %

Sem a pintura o pan a 25 % passa na régua; com ela, não (mediana 19 a 20 ms, p95 29 a 34 ms). Números e causa provável em [`spike-svg.md`](spike-svg.md), seção "Com chão pintado". Nada foi otimizado.

## Carga com objetos tingidos (2026-12-19)

Mesma máquina, build `dx --release`, entrada pelo CDP (`Input.dispatchMouseEvent`, botão do meio), viewport 956×720, pintura e iluminação ligadas; medida pela troca do `d` do grid, 10 s por linha, 2 execuções. "Sem filtro" é a mesma tela com `use[filter]{filter:none !important}` injetado. Mediana / p95 em ms (atualizações/s).

| Cenário | Com tinta | Sem filtro |
| ------- | --------- | ---------- |
| pan a 25 % (~165–180 objetos, ~20 tingidos) | 8,5–9,5 / 13,9–15,0 (101–114) | 8,3–9,5 / 13,6–14,7 (106–118) |
| pan a 14 % (~320–545 objetos, ~40–60 tingidos) | 18,1–20,7 / 26,9–30,6 (49–55) | 18,2–19,9 / 26,8–28,2 (51–57) |

A 25 % passa de 60 atualizações/s. No zoom mínimo fica abaixo de 60 com e sem o filtro; a tinta custa no máximo uns poucos quadros. Não comparar com as tabelas anteriores: o roteiro de entrada é outro.

## Testes

- `cargo test -p daidalos-app editor::stress_scene`, `editor::fps_meter`, `editor::viewport::stress_layer` e `launch_options`: cena determinística, do tamanho da spec e só com o set (SVG: um `<use>` por objeto visível, cada imagem uma vez), mediana/p95/janela, culling de objetos e paredes, a flag e o argumento recusado (sem UI, exceto o SVG por `dioxus-ssr`). O laço do `requestAnimationFrame` só roda no webview, então não tem teste.
