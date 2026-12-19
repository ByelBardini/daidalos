# Créditos dos assets do app

O que vem de fora e está embutido no app, com origem e licença. Asset novo de terceiro entra nesta lista junto com o arquivo.

## Fontes (`fonts/`)

Todas do repositório [`google/fonts`](https://github.com/google/fonts), commit `3be84ecb1cb6f259e6766badc72d86fcb28f5232` (baixadas em 2026-12-01), pasta `ofl/<família>/`. O original é TTF variável (eixo `wght`); a única mudança é o empacotamento em WOFF2 (`fontTools`, sem subconjunto nem alteração de glifo). Licença: [SIL Open Font License 1.1](https://openfontlicense.org), texto ao lado de cada fonte.

| Arquivo | Família | Origem | Pesos | Licença |
| ------- | ------- | ------ | ----- | ------- |
| `Cinzel-Variable.woff2` | Cinzel | `ofl/cinzel/Cinzel[wght].ttf` | 400–900 | `Cinzel-OFL.txt` (The Cinzel Project Authors) |
| `CormorantGaramond-Variable.woff2` | Cormorant Garamond | `ofl/cormorantgaramond/CormorantGaramond[wght].ttf` | 300–700 | `CormorantGaramond-OFL.txt` (The Cormorant Project Authors) |
| `CormorantGaramond-Italic-Variable.woff2` | Cormorant Garamond itálico | `ofl/cormorantgaramond/CormorantGaramond-Italic[wght].ttf` | 300–700 | `CormorantGaramond-OFL.txt` |
| `HankenGrotesk-Variable.woff2` | Hanken Grotesk | `ofl/hankengrotesk/HankenGrotesk[wght].ttf` | 100–900 | `HankenGrotesk-OFL.txt` (The Hanken Grotesk Project Authors) |
| `JetBrainsMono-Variable.woff2` | JetBrains Mono | `ofl/jetbrainsmono/JetBrainsMono[wght].ttf` | 100–800 | `JetBrainsMono-OFL.txt` (The JetBrains Mono Project Authors) |

### Fonte da exportação (`crates/core/assets/fonts/`)

O core desenha o texto da imagem do mestre com o TTF variável original, sem nenhuma mudança (a instância padrão dele é o peso 400), e não com o WOFF2 acima, que o rasterizador não lê.

| Arquivo | Família | Origem | Licença |
| ------- | ------- | ------ | ------- |
| `HankenGrotesk[wght].ttf` | Hanken Grotesk | `google/fonts`, branch `main`, `ofl/hankengrotesk/HankenGrotesk[wght].ttf` (baixada em 2026-12-15) | `OFL.txt` ao lado (The Hanken Grotesk Project Authors) |

## Ícones (`app/src/components/icon.rs`)

Paths inline derivados de [Lucide](https://lucide.dev) (simplificados no mockup aprovado do plano da base): `mouse-pointer-2` (Selecionar), `paint-bucket` (Preenchimento), `eraser` (Borracha), `box` (Objeto), `sticky-note` (Nota do mestre), `undo-2` (Desfazer), `redo-2` (Refazer) e `plus`; do login, sem mudança de traço (os `circle` viram `path` de dois arcos): `eye` (Mostrar senha), `eye-off` (Ocultar senha), `log-out` (Sair), `circle-alert` (aviso de erro), `info` (aviso neutro) e `check` (✓ da caixa de seleção, em `checkbox_field.rs`). Da biblioteca, com os traços do mockup aprovado do plano da biblioteca (os `circle` viram `path`): `folder` (Pasta), `map` (Biblioteca), `search` (Buscar), `ellipsis` (menu de ações), `trash` (Lixeira), `tag` (Tag), `chevron-right` e `chevron-down` (árvore de pastas), `rotate-ccw` (Restaurar), `check` (Marcado) e `x` (Fechar, limpar a busca). Do editor com formas e camadas, com os traços do mockup aprovado do plano do editor (os `circle` viram `path` de arcos; os pontos do `grip-vertical` viram traços de comprimento 0,01 com ponta redonda): `hand` (Mão), `rectangle-horizontal` (Retângulo), `circle` achatado (Elipse), `pentagon` (Polígono), `lock` e `lock-open` (travar e destravar camada), `grip-vertical` (arrastar a camada), `minus` (Afastar), `scan` (Enquadrar tudo) e `locate` (Ir para a origem). `grid-3x3` (botão do grid no rodapé, `GridLines`; os `rect` viram `path`). Parede, porta/janela, dispersão, pintar célula e pincel de textura são desenho próprio do Daidalos, no traço da marca.

## Texturas (`textures/`)

Texturas do pacote inicial (`app/assets/textures/`): geradas proceduralmente para o Daidalos; sem material de terceiros.

## Objetos (`objects/`)

Objetos do set inicial (`app/assets/objects/`): gerados proceduralmente para o Daidalos; sem material de terceiros.

## Portas e janelas (`openings/`)

Sprites de porta e janela (`app/assets/openings/`): gerados por código para o Daidalos (`cargo xtask opening-art`); sem material de terceiros.

Licença do Lucide (ISC):

```
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

O `plus` vem do Feather pelo Lucide, sob MIT:

```
The MIT License (MIT)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
