# Interface

Hub: [`../design-system.md`](../design-system.md). Cores em [`cores.md`](cores.md), fontes em [`tipografia.md`](tipografia.md).

## Forma

- `--radius: 4px`, uma escala só: botão, campo, diálogo, menu, tooltip e `<kbd>` com 4 px ou menos. Superfícies (painel, lista, miniatura, viewport) são **retas**.
- Nenhum elemento redondo, com três exceções onde o círculo é o significado: o **disco da marca**, o **rádio** ("escolha uma") e a **alça de giro** da seleção ("gire").
- Bordas de 1 px: `border` entre seções e painéis, `input` em campos, `divider` entre linhas de lista.
- Foco de teclado: `outline: 2px solid var(--color-primary); outline-offset: 2px`, só em `:focus-visible`. Campo de texto focado: borda `primary`.

## Componentes

| Componente | Medidas e estados |
| ---------- | ----------------- |
| Botão principal | 44 px de altura (alvo mínimo), Hanken 15/600, fundo `primary`, texto `primary-foreground`, hover `primary-hover`. Um por tela |
| Botão secundário | mesma altura, fundo transparente, borda `input`, texto `label`; hover: borda e texto em `primary` |
| Botão de ícone | 36–44 px, só ícone, `aria-label` obrigatório; hover `muted` |
| Campo | 44 px, fundo `card`, borda `input`, texto 15, rótulo acima (13/500 `label`) ligado por `for` |
| Controle deslizante (opacidade, tamanho do pincel) | trilho 6 px `input`, parte cheia `primary`, botão 16 px; valor ao lado em mono |
| Liga/desliga (grid visível, snap) | chave 42 × 24, ligada em `primary`; a pílula é a forma que diz "liga/desliga" (exceção) |
| Lista (mapas, camadas, assets) | linhas de largura total separadas por fio `divider`, sem caixa; hover: nome em `primary`, sem pintar fundo |
| Diálogo | `card`, borda `border`, fundo de trás `rgba(0,0,0,.7)`, sem sombra nem desfoque |
| Aviso em linha (erro ou neutro) | ícone de 16 px + texto 14, sem caixa nem fundo: filete de 2 px à esquerda. Erro: filete `destructive`, texto `destructive-text`, `role="alert"`. Neutro: filete `input`, texto `label`, `role="status"` |
| Caixa de seleção | 16 × 16, raio 2 px, **sem preenchimento**: vazia com borda `input`; marcada, borda e ✓ em `primary`. Rótulo à direita, 14 `muted-foreground`; o `input` real fica fora da vista e o foco se desenha na caixa |

Ícones de interface: conjunto **Lucide** em SVG inline, 16 px em painel e 20 px na barra de ferramentas, traço 1,5–2, `currentColor`. Ícone que não existe no Lucide (ferramenta de parede, porta/janela, dispersão) é desenhado no traço da marca: retas e facetas, junção redonda, viewBox 24.

## Moldura do editor (próprio)

- **Barra de título**: `panel`, 48 px; ícone de 24 px, caminho (Biblioteca / pasta / mapa) em `muted-foreground` com o mapa em `foreground`; à direita, desfazer/refazer e o estado de salvamento, a conta com o Sair e, colados à borda, os controles da janela.
- **Janela sem moldura** (como no Lorkarium): nada da barra do Windows. A barra do app é a barra da janela: o vazio arrasta (duplo clique maximiza), e minimizar, maximizar/restaurar e fechar são botões de 46 px na altura da barra, glifo de 10 px traço 1, hover `muted` e o fechar em `destructive`. Nas telas de entrada, uma barra de 38 px em `panel` com a asa e "Daidalos / <lugar>"; a marca não se repete em cima do mapa. Sem o menu de botão direito do navegador no release.
- **Barra de ferramentas** (vertical, à esquerda): `panel`, botões de 44 × 44 (36 em janela de até 760 px de altura, para caberem todos sem rolar). Ferramenta ativa: ícone em `primary` + **traço de 2 px em `primary` na borda esquerda**, sem caixa em volta. Tooltip mostra nome e atalho (`Parede · W`, spec §5).
- **Painéis** (direita: camadas, propriedades, exportar): `panel`, títulos em caixa alta espaçada. Camada ativa: nome em `primary` + o mesmo traço de 2 px; camada `Notes` com a etiqueta "não exporta" em `note`.
- **Rodapé**: 32 px, mono 12 `muted-foreground`: coordenada do cursor em células, snap, zoom; à direita, a dica da ferramenta ativa ("duplo clique encerra a parede").
- **Viewport**: fora do mapa, `panel`; grid e fundo vêm do documento (o que o mestre escolheu é o que se vê e o que se exporta).
- **Desenho auxiliar** no viewport (nunca exportado): seleção em `selection` com contorno tracejado de 1,5 px e alças quadradas de 8 px; snap como cruz em `guide`; prévia de parede em `primary` tracejado; prévia de porta encaixada em `primary` a 50 %; borda da área de exportação tracejada em `guide`; cotas em mono sobre `card`.

## Regras anti-template

Valem as do Lorkarium, adaptadas:

- Sem gradiente decorativo, sem glassmorphism, sem sombra, sem brilho em volta de botão.
- Sem card para itens iguais: mapas e assets são lista ou grade de miniaturas retas, separadas por espaço e fio.
- Sem pílula, chip ou badge redondo: papel e estado são texto em caixa alta espaçada.
- Sem emoji como ícone, sem ilustração genérica de herói, sem mascote, sem estrelinhas anunciando recurso de IA (spec §6: a geração de assets com IA aparece como qualquer outra ação).
- Sem tela de boas-vindas nem animação que atrase o trabalho; transição só quando explica algo (o painel que abre), até 150 ms.
- Tela usa a largura toda; limite de largura só em parágrafo (`max-width: 65ch`).
- Ponto de status só quando mapeia um estado definido, e dito também em texto.
- Erro nunca só por cor: texto ligado ao campo (`aria-describedby`) e `aria-invalid`.
- Aviso nunca em caixa: a caixa com fundo e borda parece campo (reprovado no login); o aviso é ícone + texto com filete à esquerda.
- Caixa de seleção nunca cheia de cor: só a borda e o ✓ mudam.

## Voz e textos

Fala como um colega de mesa que entende de mapa: frases curtas, verbo do ofício (traçar, abrir o vão, pintar a célula, exportar), sem exclamação, sem "Ops!", sem adjetivo de vendedor ("incrível", "mágico", "poderoso"). Todo texto passa pelo Fluent (`app/src/i18n/`), pt-BR por omissão.

| Situação | Texto |
| -------- | ----- |
| Salvo | Salvo |
| Erro ao salvar | Erro ao salvar: não deu para gravar neste computador. Tentamos de novo em 5 s; não feche o app até salvar. |
| Conflito de versão | Este mapa mudou em outra janela do Daidalos. O salvamento parou para não apagar o que foi feito lá; recarregue para continuar (as mudanças daqui se perdem). |
| Exportação grande | A imagem terá 18.200 px de lado. Reduza os pixels por célula ou exporte só a área marcada. |
| Lista vazia | Nenhum mapa ainda. Crie o primeiro ou importe um arquivo .daidalos. |
| Apagar | Mover "Cripta — térreo" para a lixeira? (botão: "Mover para a lixeira", nunca "OK") |

Botão diz a ação ("Exportar PNG", "Mover para a lixeira"), não "OK" nem "Confirmar". Mensagem de erro diz o que aconteceu e o que fazer.
