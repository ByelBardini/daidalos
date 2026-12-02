# Design system

Identidade visual do Daidalos e as regras que toda tela do app segue. O Daidalos é **irmão do Lorkarium**: usa a mesma paleta (tinta, pergaminho, ouro), as mesmas fontes e as mesmas regras anti-template. Só a marca é própria: a **asa de Dédalo**, no lugar do cristal. Tema único, escuro; todo valor sai de uma variável CSS em `app/assets/` (tema claro continua possível sem refazer telas, spec §9).

Referência visual: o canvas [Daidalos — Identidade visual](https://claude.ai/artifact/XBUE9MBU7ZbW7RQfd9xC2C), prancha **02E · Ícone: asa de Dédalo**. As pranchas 01 e 03 a 06 do canvas são a primeira rodada (ferro e bronze) e **não valem mais**: o que vale é este documento.

## Índice

| Arquivo | O que cobre |
| ------- | ----------- |
| [`design-system/marca.md`](design-system/marca.md) | Ícone (asa), assinatura em Cinzel, variações permitidas e proibidas, tamanhos, arquivos em `app/assets/brand/` |
| [`design-system/cores.md`](design-system/cores.md) | Tokens de cor (`--color-*`), papéis, contraste medido, cores próprias do editor (seleção, snap, notas, salvamento) |
| [`design-system/tipografia.md`](design-system/tipografia.md) | As quatro famílias, onde cada uma entra, escala, fontes embutidas |
| [`design-system/interface.md`](design-system/interface.md) | Forma, foco, componentes, moldura do editor, regras anti-template, voz e textos |

## Regras que valem para tudo

1. **Um acento só: o ouro** (`--color-primary`). Ação principal, foco, item ativo, seleção. Nunca decoração espalhada.
2. **Verde-musgo é o que não sai na imagem**: snap, guias, área de exportação, notas do mestre. Se aparece em musgo, não entra na exportação.
3. **Sem sombra, sem gradiente, sem vidro**. Elevação é superfície mais clara (`panel` → `background` → `card` → `muted`).
4. **Raio de 4 px no máximo** em controles; superfícies (painéis, listas, viewport) são retas. Nada de pílula.
5. **Serifa só em título e marca**; interface e texto em Hanken Grotesk; medida e coordenada em JetBrains Mono.
6. **O mapa é o protagonista**: a moldura do editor recua para `panel` e não disputa atenção com o desenho.
7. **Cor nunca diz sozinha**: estado e erro também têm texto ou forma (spec §9, acessibilidade básica).

## Onde mora cada coisa

- Tokens: `app/assets/theme.css` (variáveis no `:root`), copiados de [`cores.md`](design-system/cores.md) e [`tipografia.md`](design-system/tipografia.md); valor novo entra primeiro aqui, depois no tema. Classes e componentes: [`app/interface.md`](app/interface.md).
- Marca: `app/assets/brand/` (SVG é a fonte; PNG e ICO são gerados dele).
- Fontes: `app/assets/fonts/`, WOFF2 variáveis embutidas no app (OFL); origem e licenças em `app/assets/CREDITS.md`.
- Componentes compartilhados por 2+ telas: `app/src/components/` (AGENTS.md).

## Relação com o Lorkarium

Os valores de cor e as regras anti-template vêm de `lorkarium/docs/context/client/design-system.md` e `lorkarium/packages/brand/tokens.css`. Se o Lorkarium mudar um valor da paleta, o Daidalos acompanha: a família tem de continuar parecendo família lado a lado. O que é só do Daidalos (cores do editor, moldura, asa) fica marcado como **próprio** nos arquivos.
