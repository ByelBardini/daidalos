# Exportação (`daidalos_core::export`)

Hub: [`../core.md`](../core.md). O módulo responde **o que** vira imagem e **de que tamanho**, e gera o arquivo PNG, JPG ou WebP; o desenho em pixels é do [`render.md`](render.md) (spec §7).

| Arquivo | Tipos públicos |
| ------- | -------------- |
| `src/export/mod.rs` | `export_image(&MapDocument, &ExportOptions, &impl RenderAssets, &mut impl ExportProgress, &mut impl Write) -> Result<ExportReport, ExportError>`, `ExportReport { missing_objects }`, `ExportError` |
| `src/export/master.rs` (+ `master/`; testes em `master/tests.rs`) | `export_master_image` (assinatura de `export_image`), `master_image_size(&MapDocument, &ExportOptions) -> Result<ImageSize, ExportError>` |
| `src/export/preview.rs` (+ `preview/reduce.rs`; testes em `preview/tests.rs`) | `render_preview(&MapDocument, &PreviewRequest, &impl RenderAssets) -> Result<Preview, ExportError>`, `PreviewRequest { layers, grid, lighting, area: AreaChoice, max_side: u16 }`, `Preview { png, width, height, area: ExportArea }` |
| `src/export/inspection.rs` | `render_inspection(&MapDocument, &InspectionRequest, &impl RenderAssets) -> Result<Preview, ExportError>`, `InspectionRequest { region: Option<ExportArea>, rulers, grid, lighting, max_side: u16 }`: a imagem de conferência |
| `src/export/lorkarium/` (testes em `tests.rs`, `walls/tests.rs` e `tokens/tests.rs`) | `lorkarium_summary(&MapDocument, &ExportOptions) -> Result<LorkariumSummary, LorkariumError>`, `export_lorkarium` (assinatura de `export_image`, erro `LorkariumError`): o `.lkmap` |
| `src/export/progress.rs` | `ExportProgress::report(percent) -> Flow`, `Flow::{Continue, Cancel}` |
| `src/export/options.rs` | `ExportOptions { format, pixels_per_cell, layers, token_layers, grid, lighting, area }` (`token_layers` só vale no `.lkmap`), `ImageFormat::{Png, Jpeg { quality }, Webp { quality }, WebpLossless}`, `AreaChoice::{Content, Marked}`, `Quality` (`new`, `get`, `DEFAULT` 90), `QualityError::OutOfRange { value }` |
| `src/export/region.rs` | `export_region(&MapDocument, &ExportOptions) -> Result<ExportArea, RegionError>`, `RegionError::{Empty, NoMarkedArea, TooLarge { columns, rows }, OutOfCellRange(WorldError)}` |
| `src/export/size.rs` | `ImageSize { width, height }` (`of(area, pixels_per_cell)`, `memory_bytes`, `verdict(format)`), `SizeVerdict::{Fits, Large, OverFormat { max_side }}` |

## Região

- `Marked`: a área do documento, sem borda; sem ela, `NoMarkedArea`.
- `Content`: caixa das camadas de `options.layers` (a visibilidade do documento não conta), crescida até células inteiras (`ExportArea::covering`), mais 1 célula de cada lado.
- Entram na caixa: itens do Chão (com meio contorno e o que o desfoque do traço passa da largura, 3 desvios como no editor), pontos das paredes (com meia espessura), portas e janelas (a caixa de `opening_layout`, folha aberta incluída) e objetos (caixa girada). Luzes e áreas de luz nunca ampliam; recortes da borracha não encolhem.
- Sem nada disso, `Empty`. Mais de 1000 colunas ou linhas, contando a borda, `TooLarge`.

## Tamanho

- Lado = células × pixels por célula, arredondado ao pixel; `memory_bytes` = largura × altura × 4 (`u64`).
- `OverFormat`: lado acima de 16.383 (WebP) ou 65.535 (JPG); PNG nunca. Vence o `Large`.
- `Large`: lado acima de 16.384 px ou memória acima de 1 GiB (o valor exato ainda é `Fits`).

## Gerar o arquivo

- Ordem: região → tamanho (`OverFormat` recusa antes de reservar) → buffer RGB com `try_reserve_exact` (`OutOfMemory { bytes }`) → faixas de 512 px por `render_tile` (`compose.rs`) → codificação (`encode.rs`). Um `AssetCache` por exportação; sem thread nem arquivo no core.
- Andamento: de 0 a 90 depois de cada faixa, 100 depois de escrito. `Flow::Cancel` só é ouvido nas faixas (`Cancelled`, nada escrito): quem pede para parar durante a codificação confere a própria bandeira antes de aproveitar o arquivo.
- `ExportError::{Region, OverFormat { width, height, max_side }, OutOfMemory, Render, Cancelled, Encode { reason }, Write(io::Error)}`. `Write` leva o erro original do destino, com o `ErrorKind`.
- PNG e JPG pelo `image`; WebP pelo `webp` (pronto na memória, depois escrito). PNG e WebP sem perdas guardam os pixels do render.

## Arquivo do Lorkarium (`.lkmap`)

JSON que o Lorkarium importa. O formato é um **contrato com o outro projeto**: mudar um campo aqui exige mudar o importador de lá. `tests/lorkarium_export.rs` confere os campos contra o exemplo de referência.

- Raiz: `format: "lorkarium-map"`, `formatVersion: 1`, `name`, `grid { widthCells, heightCells, visible, opacity 0..100 }`, `vision` (`dark` com a iluminação ligada, senão `daylight`), `background { type: "image/webp", data: base64 }`, `walls`, `lights`, `tokenImages` (até 100 WebP com transparência, base64), `tokens` (até 500 de `{ name, col, row, width, height, image }`).
- `walls[]`: `{ kind: wall|grate|door, shape: line|freehand, x, y, width, height, points, doorState }`. Caixa em casas a partir do canto da área, 2 casas decimais; `points` relativos a ela. Parede = `wall_pieces` (sem os vãos); porta e janela = o segmento do vão (`opening_gap`), janela como `grate`. `doorState` é `closed`/`open` na porta e `null` no resto.
- `lights[]`: `{ x, y, bright, dim, color }`; `bright = raio × (1 − suavidade)`, `dim = raio × suavidade`. Entram os pontos de luz (camada de Iluminação com opacidade > 0) e os objetos acesos, dentro da área.
- Contam as camadas de `options.layers`; `options.grid` só vira `grid.visible`; `options.format`, `lighting` e as notas não entram.
- O recorte é o de `export_region`; parede que sai da área é cortada na borda (pode virar várias), trecho menor que 0,01 some, mais de 500 pontos vira itens emendados.
- Tetos (`limits.rs`): 100 × 100 casas, 500 itens de parede, 4000 segmentos, 100 luzes; fundo até 20 MiB. Pixels por célula = o pedido, reduzido para o maior lado caber em 4096 px.
- Fundo: WebP 90, `grid: false` e `lighting: true` (a iluminação sai desenhada quando o mapa a tem ligada; o Lorkarium ainda calcula a dele pelas luzes do arquivo). `Flow::Cancel` nas faixas não escreve nada.
- Tokens (`lorkarium/tokens.rs`): objetos das camadas em `ExportOptions::token_layers` com o centro na área. Saem do desenho do fundo (`RenderView::unstamped`), mas a luz e a sombra deles continuam. A imagem leva giro, espelho, tinta e a opacidade da camada, e dois objetos iguais dividem a mesma. O lado é o menor múltiplo de meia casa que cobre a caixa girada (0,5 a 10, e dentro da grade); `col`/`row` é a casa mais próxima. Nome: o da camada e um número. Objeto sem imagem não vira token e conta em `missing_objects`. Passou de 500 tokens ou 100 imagens: `LorkariumError::{TooManyTokens, TooManyTokenImages}`. A imagem sai de `object_sprite` ([`render.md`](render.md)) e é gravada por `encode_rgba_webp` (`encode.rs`).
- `LorkariumSummary`: casas, pixels efetivos, `size`, contagens (`walls`, `doors`, `windows`, `lights`, `tokens`) e o que fica de fora (`light_areas`, `magic_darkness`). Não desenha.

## Imagem pequena

- `render_preview` é a imagem das miniaturas e do minimapa: o recorte é o de `export_region`, o desenho o do `render_tile`, o arquivo sempre PNG. Nunca leva nota.
- Escala = `max_side` / maior lado da área, presa em 10..=400 px por célula; área pequena para no teto e sai menor que `max_side`.
- O que ainda passa de `max_side` é reduzido por média de bloco (`preview/reduce.rs`): ladrilhos de 512 px somados direto no destino, sem a imagem grande na memória. O lado menor nunca é 0; `max_side` 0 vale 1.
- Sem andamento nem cancelamento; o tempo cresce com as células da área (o mínimo é 10 px por célula).

## Imagem de inspeção

- É `render_preview` numa cópia do mapa com o recorte como área marcada, sempre PNG. Saem as camadas visíveis no documento, menos as de Notas.
- Sem `region`: o recorte do conteúdo dessas camadas (borda de 1 célula, como em `export_region`); sem desenho nelas, 20 × 15 células a partir da origem. `TooLarge` e `OutOfCellRange` continuam sendo erro.
- `max_side` limita o desenho do mapa; com `rulers`, `width` e `height` somam os 32 px da faixa ([`render.md`](render.md)) e `area` continua sendo o pedaço do mundo. Célula em pixels = (`width` − 32) / `area.columns()`.
- `export::opaque_png` (`pub(crate)`) codifica o RGBA que o `render` monta (réguas e folha de contatos).

## Imagem do mestre

- `export_master_image` é a de `export_image` mais os pinos numerados sobre o mapa (acima da escuridão e do grid) e uma legenda numa coluna à direita. `export_image` nunca desenha nota.
- Entram as notas das camadas de Notas **presentes em `options.layers`** com a posição dentro de `export_region` (borda inclusive); o número é o de `numbered_notes`, sem renumerar. Nota não amplia a região. Nenhuma nota: o arquivo é o de `export_image`, byte a byte, sem coluna.
- Coluna de 8 células, fundo `#f1eadb`, texto `#2a241a`, fonte de 0,28 célula (mínimo 12 px): nome do mapa no alto e, por nota, o pino com o número e o texto quebrado por palavra (por caractere a que não cabe; `\n` mantido). Legenda mais alta que o mapa: a imagem cresce para baixo, com o pergaminho sob o mapa.
- `master_image_size` não recusa `OverFormat` (o diálogo lê o `verdict`); `export_master_image` recusa pelo tamanho **com a legenda**, antes de reservar o buffer.
- `master/legend.rs` mede e posiciona (`Mark`s em pixels da imagem final); `master/compose.rs` monta as faixas. Os pinos do mapa são desenhados no ladrilho do mapa, então o que passa da borda dele é cortado.
- Referência: `tests/golden/imagem-do-mestre.png`, no mesmo `export_golden.rs`.

## WebP grande

- A partição 0 do VP8 para em 512 KiB, e o mapa de segmentos da libwebp entra nela sem ser bem estimado: acima de ~13.000 px de lado o WebP com perdas falhava com `VP8_ENC_ERROR_PARTITION0_OVERFLOW`. Acima de 262.144 macroblocos (8192 × 8192 px), `encode.rs` usa `segments = 1`; abaixo, os ajustes são os do `encode_simple`. Com um segmento passa até ruído a 16.383 px e qualidade 100.
- `partition_limit` (menos blocos 4 × 4) sozinho não resolve.
- A imagem real de 14.000 px é um teste `#[ignore]` (minutos): `cargo test -p daidalos-core --release --lib export::encode -- --ignored`.

## Imagem de referência

- `crates/core/tests/export_golden.rs` exporta um mapa pequeno (chão texturizado, traço suave, parede com porta e janela, objeto girado, luz com sombra, grid) a 50 px por célula e compara com `tests/golden/mapa-de-referencia.png`, tolerância de 2 por canal. Falhou: grava `*.actual.png` ao lado (fora do git). Regravar: `DAIDALOS_BLESS_GOLDEN=1`, lida só no teste.
- No mesmo arquivo: `textura-girada.png` e `aberturas-com-sprite.png` (porta espelhada, porta aberta e janela).
- Texturas, objeto e sprite são sintéticos no teste, para a referência não depender dos arquivos do app.

## Armadilhas

- O codificador de PNG do `image` troca o `ErrorKind` do destino por `Other`: por isso `encode.rs` guarda o erro original (`Kept`). Não escreva direto no destino por fora dele.
