# Render (`daidalos_core::render`)

Hub: [`../core.md`](../core.md). Desenha o mapa em pixels, ladrilho a ladrilho, igual ao viewport do editor ([`../editor/viewport.md`](../editor/viewport.md)). Único lugar do projeto com `tiny-skia`. Hoje saem o **fundo**, as camadas de **Chão**, de **Paredes** e de **Objetos**, a **iluminação** e o **grid**; quem monta a imagem inteira e a grava é o [`exportacao.md`](exportacao.md) (spec §3, §7).

## API

- `render_tile(&RenderView, &mut AssetCache, TileRect) -> Result<Tile, RenderError>`.
- `RenderView { document, area: ExportArea, pixels_per_cell, layers: &[LayerId], unstamped: &[LayerId], grid, lighting }`: só `layers` decide o que sai (os objetos das camadas em `unstamped` não são desenhados, mas a luz e a sombra deles continuam), só `grid` liga o grid; a visibilidade do documento (camada e grid) não conta. A luz sai com `lighting` **e** a iluminação ligada no mapa. A ordem é a do documento.
- `TileRect { x, y, width, height }`: pixels da imagem final. `Tile` (`width`, `height`, `rgba()`): RGBA opaco; esconde o `Pixmap`.
- `render_report(&RenderView, &mut AssetCache) -> RenderReport { missing_objects }`: objetos das camadas escolhidas, tocando a área, sem arquivo legível. É a conta da imagem inteira: chame uma vez, não por ladrilho.
- `RenderError::TileSize { rect }`: ladrilho vazio ou que não cabe num buffer.
- `trait RenderAssets { texture(&TextureRef), object(&ObjectRef), opening_sprite(OpeningSprite) -> Option<&[u8]> }` (`opening_sprite` tem padrão `None`): porta dos bytes dos arquivos. `AssetCache::new(&assets)` decodifica cada textura, objeto e sprite uma vez; use **um** cache por exportação.

## Arquivos (`src/render/`)

| Arquivo | Papel |
| ------- | ----- |
| `mod.rs` | tipos públicos, fundo, laço das camadas, composição do grupo com a opacidade da camada, `Surface` (preenche um caminho no ladrilho) e `render_report` |
| `walls.rs` | os trechos de `wall_pieces` de cada parede num caminho só |
| `openings.rs` | porta e janela no vão |
| `objects.rs` | a imagem do objeto na caixa girada, com espelhamento |
| `sprite.rs` | `pub(crate) object_sprite`: um objeto sozinho sobre fundo transparente (RGBA sem alfa multiplicado), para os tokens do `.lkmap` |
| `grid.rs` | as linhas e o pontilhado |
| `lighting.rs` (testes em `lighting/tests.rs`) | o mapa de luz, as luzes pontuais e o cache da cena |
| `glow.rs` | a área que é fonte de luz |
| `layer_filter.rs` | a cópia do documento só com as camadas escolhidas visíveis |
| `floor.rs` | um item: partes (tinta + cobertura), recorte da borracha |
| `path.rs` | geometria do mundo → caminhos do `tiny-skia` em pixels |
| `mask.rs` | `Coverage`: alfa de um caminho num retângulo, desfoque e recorte |
| `blur.rs` | três médias móveis, as janelas do `feGaussianBlur` |
| `paint.rs` | `Ink`: cor ou textura (amostra bilinear e reduções pela metade) |
| `canvas.rs` | `PixelRect`, `Projection` (mundo → pixel) e o "sobre" pré-multiplicado |
| `assets.rs` | `RenderAssets` e `AssetCache` |
| `rulers.rs` | `pub(crate) ruled`: faixas de 32 px (`RULER_BAND`) em cima e à esquerda do desenho, com o número de cada célula (de 5 em 5 ou mais, quando não cabe) |
| `contact_sheet.rs` | público: `render_contact_sheet(&[ContactItem { label, png }]) -> Result<Vec<u8>, ContactSheetError>` (`ItemCount { count }` fora de 1..=120, `Picture { reason }`): 6 colunas de 160 px, rótulo de 24 px embaixo (cortado com reticências), fundo `MAP_BACKGROUND_DEFAULT`; imagem menor não é ampliada e a ilegível deixa o quadro vazio |
| `marks.rs` | `pub(crate)`, para a imagem do mestre (as réguas e a folha reusam `blank_tile` e `stamp`): `Mark` (pino no mapa, pino da legenda, linha de texto), `stamp` num `Tile`, `blank_tile`, `paste` |
| `text.rs` | `pub(crate) Typeface`: a Hanken Grotesk embutida (`crates/core/assets/fonts/`, TTF) rasterizada pelo `ab_glyph`; o único lugar que o importa |

O decode da imagem mora em `src/texture/decode.rs` (`decode_rgba -> Option<Bitmap>`, pré-multiplicado, interno do crate): `image` não entra em `render/`.

## Regras da tela repetidas

- Forma: preenchimento par-ímpar, depois o contorno (miter 4, mínimo 0,5 px). Pincel e células **não** têm contorno.
- Pincel: linha de pontas e juntas redondas com o `core_width`; um ponto (ou todos iguais) é um disco. Borda suave: o desvio de `Softness::edge`.
- Células: um caminho só, sem emenda.
- Borracha: recorta o próprio item (preenchimento e contorno juntos), com o desfoque dela; não apaga o de baixo.
- Textura: ladrilho de `escala` células ancorado na origem do mundo, deslocado por `offset` e girado por `rotation` em torno dessa origem (`TextureTile::on_tile`: o pixel menos o deslocamento, com o giro desfeito). Ausente ou ilegível: a cor de reserva. Imagem de referência da textura girada: `tests/golden/textura-girada.png`.
- Camada: composta num grupo e só então levada à imagem com a opacidade.

- Parede: junta em miter, ponta reta, mínimo 0,5 px; por cima de cada uma, as portas e janelas dela. Parede **fechada e sem vãos** fecha o caminho, com junta também no canto de fechamento (a `polyline` da tela deixa um dente ali).
- Porta e janela com sprite: as fatias de `opening_layout` ([`paredes.md`](paredes.md)) num caminho só (sem emenda), cada pixel amostrado pela fatia em que cai (bilinear, como no objeto), e os batentes por cima, na cor de reserva da parede.
- Sem a imagem do sprite: porta `#8b6a46`, janela `#9fc4cf` com a linha central (constantes em `render/openings.rs`; o tema do app não tem cor de porta nem de janela); contorno na cor de reserva da parede, 1,5 px a 70 px por célula, proporcional nas outras. Esse retângulo ignora `open` e os espelhos.
- Objeto: `translate · rotate · scale(±largura, ±altura)`, amostra bilinear presa à borda da imagem, redução pela metade quando muito menor. Sem imagem, não sai (o marcador "?" é do editor). Objeto com `tint`: o RGB de cada amostra passa por `Tint::apply` (`Tint::factors`), o alfa fica; a conta é linear, então vale com o alfa pré-multiplicado.
- Grid: por cima de tudo, cor, opacidade, estilo e espessura do documento (mínimo 0,5 px); um caminho só, para o cruzamento não somar. Pontilhado "largura, 2 × largura" contado do canto da área.

## Iluminação

- A cena é a de `light_scene` ([`iluminacao.md`](iluminacao.md)) sobre a cópia filtrada: luz, área e sombra de camada desmarcada somem juntas. `AssetCache` a guarda, então a visibilidade é calculada uma vez por exportação.
- Mapa de luz: `base` → `areas` (par-ímpar) → `lights` (gradiente radial no polígono) e `glows` em *screen* → `darkness`. Multiplica o mapa **antes** do grid, sem o teto de 0,85 do editor.
- Área acesa: forma com traço `2 × raio × (1 − suavidade/2)`, desfoque `raio × suavidade / 4`, recorte pela união de `reach`. Desvio acima de 16 px: a máscara é desfocada numa grade `⌈desvio/16⌉` vezes menor, presa à origem da imagem, e interpolada (o buffer no tamanho cheio passaria de centenas de MB por ladrilho).

## O mesmo pixel em qualquer ladrilho

- O `tiny-skia` recorta o caminho na borda do buffer e o anti-serrilhado muda em frações: `Coverage` rasteriza sempre em **blocos fixos de 256 px** da imagem.
- O desfoque usa a vizinhança do retângulo até 3 desvios (`export::BLUR_REACH`) e nunca menos que o alcance das janelas.
- Textura e objeto são amostrados pela posição do pixel na imagem, não pelo `Pattern`/`draw_pixmap` do `tiny-skia`.

## Armadilhas

- O `PxScale` do `ab_glyph` é a altura de ascendente a descendente, não o em: `text.rs` converte o `size` (em, como no CSS) por `height_unscaled / units_per_em`. Não há kerning, e letra fora da fonte (emoji, CJK) sai como o `.notdef`.

- `Pixmap::fill_path` não preenche caminho de largura ou altura zero: o ponto único do pincel vira `push_circle`.
- Fora do buffer do desfoque vale zero: teste de área chapada precisa de buffer com altura também.
