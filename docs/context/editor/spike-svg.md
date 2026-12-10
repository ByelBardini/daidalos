# Spike de desempenho do SVG

A spec §3 pede prova de que o viewport em SVG aguenta a cena de carga da §9 antes de construir em cima dele. Este arquivo guarda o protocolo, os números, a máquina e a decisão. Hub: [`../editor.md`](../editor.md).

## Decisão

**O SVG fica** (medição de 2026-12-01). Nos três cenários da regra, com entrada saturada, a vista atualizou a cada quadro do monitor (164 Hz). A mediana ficou em 6,0 a 6,1 ms (≈ 164 fps) e o p95 em no máximo 10,1 ms. A regra pede mediana ≥ 55 fps e p95 ≤ 25 ms.

Ressalva: foi medido numa máquina só, de mesa e forte (abaixo). Máquina modesta não foi medida. Se alguém reclamar de lentidão, o protocolo abaixo se repete nela.

## A cena de carga

- `dx build -p daidalos-app --release` e depois `target\dx\daidalos-app\release\windows\app\daidalos-app.exe --stress-scene`.
- (A cena abaixo é a do spike; hoje os objetos são os do set, ver [`cena-de-carga.md`](cena-de-carga.md).)
- A cena: 200×200 células, 3.000 objetos (quadrados de 0,7 célula, um `rect` cada, nas 4 cores do mockup) e 300 paredes (polilinhas ortogonais de 2 a 4 pontos, num `path` só). Semente 7, `StressScene::generate` em `app/src/editor/stress_scene.rs`.
- Abre a 25 %. Objetos e paredes passam pelo mesmo culling do grid: só o que toca as células visíveis vira elemento.
- No zoom mínimo (14 %), são ~520 objetos na tela. A 25 %, ~170. A 100 %, ~10.
- O rodapé mostra "N fps · M ms" pela mediana dos últimos 120 intervalos do `requestAnimationFrame` (`FrameMeter` em `fps_meter.rs`).
- A cada segundo o log (`stderr`, nível `info`) traz `fps`, `median_ms`, `p95_ms` e `samples`.

## Protocolo

Janela de 1280×800, viewport de 956×720. A entrada é injetada pelo protocolo de depuração do WebView2. Os eventos são de entrada real do Chromium (`Input.dispatchMouseEvent`), não `dispatchEvent`, e o cursor do sistema não se mexe.

1. Abrir o app com `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` e `--stress-scene`.
2. Gravar dentro da página, durante cada cenário:
   - o intervalo entre quadros do `requestAnimationFrame`;
   - o instante de cada troca do `d` do `path.viewport-grid` (`MutationObserver`): o intervalo entre trocas é o fps do conteúdo;
   - o atraso de cada evento de entrada até a troca seguinte.
3. Cenários:
   - **(b)** 10 s de arrastes com o botão do meio a 25 %. São diagonais de 80 % do viewport, ida e volta, com movimento a cada ack (~164 eventos/s).
   - **(a)** O mesmo a 100 %, depois de 10 giros de 100 px no centro.
   - **(c)** 20 giros de 100 px para dentro (25 % → 400 %) e 20 de volta, sem intervalo. O CDP espera o ack de cada giro, então a entrada fica em ~49/s.
   - **(c2)** O mesmo zoom com um `WheelEvent` disparado na página a cada quadro (~164/s), para saturar a entrada.
   - **(d)**, informativo: pan no zoom mínimo (10 px por célula), o pior caso de objetos visíveis.
4. Mediana e p95 de cada série.

O roteiro da medição (um script Node 22+ por CDP, sem dependências) e os resultados brutos não estão no repositório: o passo a passo acima basta para refazê-lo.

Para medir à mão, sem CDP: abra com `--stress-scene`, arraste e gire a roda por 10 s em cada zoom e leia no log a linha `stress scene frame times`. Essa leitura só cobre o ritmo de quadros; veja a armadilha abaixo.

## Números

Três execuções válidas, com o app reiniciado antes de cada uma. Em todas, a cadência do `requestAnimationFrame` ficou em mediana 6,1 ms e p95 ≤ 6,2 ms; o pior quadro teve 12,3 ms.

A tabela mostra a troca de conteúdo do SVG (intervalo entre atualizações). Cada célula traz mediana / p95, em ms, e entre parênteses as atualizações por segundo de cada execução.

| Cenário | Execução 1 | Execução 2 | Execução 3 | Passa |
| ------- | ---------- | ---------- | ---------- | ----- |
| (a) pan a 100 % | 6,1 / 7,3 (163/s) | 6,1 / 7,7 (159/s) | 6,0 / 7,1 (163/s) | sim |
| (b) pan a 25 % | 6,1 / 10,0 (157/s) | 6,1 / 10,1 (157/s) | 6,0 / 6,8 (163/s) | sim |
| (c) zoom 25 → 400 → 25 %, giros pelo CDP | 19,3 / 24,9 (50/s) | 19,6 / 24,6 (49/s) | 19,9 / 26,2 (48/s) | sim¹ |
| (c2) o mesmo zoom, um giro por quadro | — | 6,0 / 8,5 (165/s) | 6,0 / 7,1 (164/s) | sim |
| (d) pan a 14 % | 6,1 / 9,8 (156/s) | 6,1 / 9,5 (157/s) | 6,1 / 9,0 (159/s) | (informativo) |

¹ Em (c), o conteúdo trocou uma vez por giro, e o ritmo é o da entrada (~49 giros/s pelo CDP), não o do render. Do giro até a troca do SVG: mediana 0,2–0,4 ms, p95 13–19 ms. O (c2) satura a entrada e mostra o render acompanhando a cada quadro.

No pan, a atualização segue a entrada em mediana 0,4–1,6 ms e p95 ≤ 4,6 ms.

## Com iluminação (2026-12-09)

Cena de carga com 100 luzes, mesma máquina e mesmo protocolo (WebView2 158, Dioxus 0.7.11, 3 execuções por build, intercaladas, app reiniciado a cada uma). O arraste começa para dentro do mapa. "Sem luz" é o mesmo build com `enabled: false` na cena (os marcadores das luzes continuam desenhados). Troca de conteúdo do SVG, mediana / p95 em ms, uma execução por coluna.

| Cenário | Com luz | Sem luz | Régua (≤ 18,2 / ≤ 25) |
| ------- | ------- | ------- | --------------------- |
| pan a 100 % | 12,1/22,4 · 6,4/13,0 · 6,4/14,7 | 6,4/13,7 · 6,5/13,1 · 10,7/16,7 | passa |
| pan a 25 % | 18,8/31,9 · 16,5/26,4 · 14,5/22,9 | 17,3/27,5 · 14,8/22,9 · 18,3/29,2 | **não passa** (com e sem luz) |
| zoom, um giro por quadro | 29,3/73,3 · 7,5/32,5 · 7,2/24,9 | 6,4/16,1 · 6,6/32,4 · 21,9/55,3 | inconclusivo (12 a 32 trocas por execução) |
| zoom, giros pelo CDP | 24,1/32,6 · 24,4/32,1 · 24,3/32,4 | 24,9/30,6 · 24,6/31,6 · 23,9/33,9 | inconclusivo (ritmo da entrada, ~40/s) |
| pan a 14 % (informativo) | 39,4/58,9 · 32,0/47,7 · 35,0/53,0 | 27,2/45,4 · 29,3/43,1 · 36,3/53,9 | não passa |

Na tela (mediana): a 25 %, ~185 objetos e 9 luzes; a 14 %, ~550 e ~22.

Recalcular a cena de luz (`light_scene`, release nativo, 21 repetições): mediana 3,1 a 3,9 ms, máximo 4,7 ms (régua ≤ 100 ms). Não inclui clonar o documento nem o diff do SVG depois de uma edição. 500 chamadas de `nudge_off_walls` (a prévia da dispersão com objetos acesos): 48 ms. Para repetir: `cargo test --release -p daidalos-app --lib stress_scene -- --ignored --nocapture`.

O pan a 25 % já não passa sem a luz, então a reprovação não pode ser atribuída só a ela. Os objetos reais pesam mais que os `rect` do spike (ver [`cena-de-carga.md`](cena-de-carga.md)).

## Com chão pintado (2026-12-10): reprovado no pan a 25 %

Cena de carga com a pintura (300 traços, 4.000 células, 100 recortes) e a iluminação ligada, mesma máquina e protocolo (WebView2 158, Dioxus 0.7.11, 3 execuções por build, intercaladas, app reiniciado a cada uma, roteiro CDP em Node 26). "Sem pintura" é o mesmo código sem a linha do `MapLayers` da cena no `viewport.rs`. Troca de conteúdo do SVG, mediana / p95 em ms, uma execução por coluna.

| Cenário | Sem pintura | Com pintura | Régua (≤ 18,2 / ≤ 25) |
| ------- | ----------- | ----------- | --------------------- |
| pan a 100 % | 8,0/14,9 · 10,3/15,4 · 7,0/13,9 | 13,9/27,7 · 11,7/20,6 · 12,9/24,8 | no limite (1 execução com p95 acima) |
| pan a 25 % | 15,3/21,8 · 15,9/23,7 · 15,3/24,1 | 19,4/28,9 · 19,8/30,7 · 19,0/33,8 | **sem passa; com não passa** (3 de 3) |
| zoom, giros pelo CDP | 24,1/31,5 · 24,7/31,5 · 24,4/35,9 | 26,1/38,8 · 25,6/36,4 · 24,9/35,1 | inconclusivo (ritmo da entrada, ~40/s) |
| zoom, um giro por quadro | 6,6/20,6 · 7,8/25,6 · 6,8/25,7 | 12,7/37,2 · 18,8/45,7 · 19,8/356,5 | inconclusivo (12 a 25 trocas por execução) |
| pan a 14 % (informativo) | 28,9/42,2 · 32,6/46,0 · 31,4/46,4 | 42,9/59,7 · 39,8/62,9 · 80,7/1059,7 | não passa |

Atualizações por segundo no pan a 25 %: 62 a 64 sem, 49 com. A 25 % há 9 a 11 `<mask>` na tela e ~100 elementos a mais; a 14 %, ~50 máscaras, e o quadro do `requestAnimationFrame` vai de p95 ~24 para ~42 ms.

Causa provável, **não isolada**: as máscaras com `feGaussianBlur` (traço suave e recorte), que o WebView2 rasteriza de novo a cada passo de pan porque as coordenadas mudam. Nada foi otimizado. A terceira execução com pintura travou no pan a 14 % (p95 de 1 s), sem repetição nas outras duas.

Não medido no app: o custo da prévia enquanto se pinta (a cena não tem documento aberto). Fora do SVG, em release nativo, o `item()` de um traço de 600 pontos é desprezível e o `EraserStroke::preview` dele sobre os 400 itens leva 2,2 ms (`cargo test --release -p daidalos-app --lib stress_scene -- --ignored --nocapture`).

## Máquina

- Intel Core i5-12600K, 31,7 GB de RAM, NVIDIA GeForce RTX 4060 Ti (driver 32.0.16.1088), monitor 2560×1440 a 164 Hz, escala 100 %.
- Windows 11 Pro (build 26300), WebView2 158.0.4370.45.
- Dioxus 0.7.10 e Rust 1.99.1, com `dx build --release`.

## Armadilhas

- `cargo run -p daidalos-app --release` abre a janela **sem o `theme.css`**: o `asset!` só resolve no bundle do `dx`. Sem a grade da moldura, o viewport mede 1249×154 e o número não vale. Meça sempre o executável do `dx build --release`.
- Num monitor acima de 60 Hz, o contador do rodapé mostra a cadência do monitor (164 fps aqui). Ele mede o `requestAnimationFrame`, não a troca de conteúdo. Se o Rust atrasar o diff, os quadros continuam curtos e o SVG fica velho. Por isso o protocolo mede também o intervalo entre trocas do `d` do grid.
- Execução que começa onde a anterior parou (no zoom mínimo, por exemplo) mede os cenários no zoom errado. Reinicie o app antes de cada execução.
- Tela bloqueada ou janela encoberta pausam o `requestAnimationFrame`. Antes de medir, confira `document.visibilityState === "visible"` e o rodapé passando de "— fps".
- Compilação rodando na máquina (de qualquer projeto) derruba os números em várias vezes. Antes de medir, confira que não há `cargo` nem `rustc`.
- Entre execuções por CDP, espere a porta de depuração fechar (e alguns segundos): reabrir o app logo depois de fechá-lo pode não expor a página.
