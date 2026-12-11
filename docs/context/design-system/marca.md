# Marca

Hub: [`../design-system.md`](../design-system.md).

## O símbolo: a asa de Dédalo

Três penas cheias de ouro (`#C5A46D`), abertas em leque a partir de uma raiz comum embaixo à esquerda, dentro de um disco de tinta (`#0C0E11`). Cada pena é um losango alongado, cortado como lasca de cristal: é o parente do cristal do Lorkarium, no mesmo disco e no mesmo ouro.

Por que a asa: Dédalo construiu as asas da fuga do labirinto. O labirinto é o mapa que o mestre desenha; a asa é o mapa pronto saindo para a mesa (o Lorkarium).

Construção (viewBox `0 0 120 120`, a fonte é `app/assets/brand/daidalos-icon.svg`):

- disco: círculo de raio 60, tinta;
- penas: três polígonos de 4 pontos com a mesma raiz `(35.6, 103.3)`, pontas em `(52.1, 10)`, `(86.9, 37.6)` e `(96.2, 76.3)`;
- separação entre as penas: traço de 4 na cor do disco, junção redonda. É ele que deixa as três penas distintas em tamanho pequeno;
- as penas ocupam até ~50 de raio: a folga até a borda do disco é fixa, não diminuir.

## Variações permitidas

| Variação | Disco | Penas | Uso |
| -------- | ----- | ----- | --- |
| **Padrão** (`daidalos-icon.svg`) | tinta `#0C0E11` | ouro `#C5A46D` | ícone do app, favicon, barra de título, README, tudo por omissão |
| **Disco de ouro** (`daidalos-icon-gold.svg`) | ouro `#C5A46D` | tinta `#0C0E11` | avatar de conta, imagem de release, onde o padrão some em fundo escuro |

## Proibido

- **Símbolo sem o disco** (as penas soltas sobre o fundo): reprovado.
- **Tinta sobre pergaminho** (penas escuras em fundo claro): reprovado.
- Recolorir as penas (bronze, prata, gradiente), contornar em vez de preencher, voltar às linhas internas de faceta, girar, espelhar, esticar, juntar mais penas, pôr sombra ou brilho.
- Usar o cristal do Lorkarium no Daidalos ou a asa no Lorkarium.

## Assinatura

- `DAIDALOS` em **Cinzel 600**, caixa alta, `letter-spacing: 0.32em`, cor `--color-foreground`: a mesma regra do `LORKARIUM`.
- Ícone à esquerda, da altura de ~2× a altura das maiúsculas, espaço entre ícone e nome de ~0,45× o ícone.
- **Exceção: o instalador** (`app/installer/art/`) segue a tela aprovada dele: asa em cima e o nome em **ouro** embaixo, sobre `--color-panel`. Vale só ali.
- Quando as duas marcas aparecem juntas: lado a lado ou empilhadas, mesmo tamanho de ícone e de nome. Nenhuma é maior que a outra.
- A assinatura em PNG existe para README e divulgação; dentro do app ela é montada com a fonte (texto real, acessível como `role="img"` com `aria-label="DAIDALOS"`).

## Tamanhos

- Mínimo: **16 px** (favicon). O desenho é o mesmo em todo tamanho: não existe versão simplificada.
- Ícone do app no Windows: `daidalos.ico` (16, 24, 32, 48, 64 e 256 px dentro).
- Na interface: 24 px na barra de título, 20 px em menus.

## Arquivos (`app/assets/brand/`)

| Arquivo | O que é |
| ------- | ------- |
| `daidalos-icon.svg` | símbolo padrão, a fonte de tudo |
| `daidalos-icon-gold.svg` | variação disco de ouro |
| `daidalos.ico` | ícone do executável no Windows |
| `png/daidalos-icon-{16,24,32,48,64,128,256,512,1024}.png` | padrão rasterizado, fundo transparente fora do disco |
| `png/daidalos-icon-gold-{256,512,1024}.png` | disco de ouro rasterizado |
| `png/daidalos-lockup.png` | assinatura (ícone + DAIDALOS em pergaminho) para fundo escuro |
| `png/daidalos-lockup-ink.png` | assinatura com o nome em tinta, para fundo claro (o ícone continua o padrão) |

Mudou o desenho: edite o SVG e gere os PNG e o ICO de novo a partir dele (qualquer rasterizador que respeite transparência; a primeira geração usou o Edge headless com `--default-background-color=00000000`). O PNG nunca é editado à mão.
