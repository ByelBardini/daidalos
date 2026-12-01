# Interface do app

Hub: [`../app.md`](../app.md). Regras visuais em [`../design-system/interface.md`](../design-system/interface.md); aqui só o que existe no código.

## Componentes (`app/src/components/`)

| Componente | Props | HTML |
| ---------- | ----- | ---- |
| `Icon` | `name: IconName` | `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" … aria-hidden="true" focusable="false">` com um `<path>` por traço; traço preenchido sai `fill="currentColor" stroke="none"` |
| `IconButton` | `icon: IconName`, `aria_label: String` (obrigatório), `disabled: bool` (padrão `false`), `pressed: Option<bool>` (`aria-pressed`), `size: IconButtonSize` (padrão `Regular`), `onclick: Option<EventHandler<MouseEvent>>` | `<button class="icon-button…" type="button" aria-label="…" [aria-pressed] [disabled]>` + `Icon` |
| `PanelSection` | `title: String`, `action: Option<Element>`, `children` | `<section class="panel-section"><h2 class="panel-section__title"><span>título</span>[ação]</h2>filhos</section>` |

O texto chega pronto do `Translator` (nunca literal no RSX). `IconButtonSize`: `Regular` (36 × 36, barra de título), `Small` (28 × 28, ação no título do painel), `Tool` (52 × 44, barra de ferramentas; ícone de 20 px; ativo com `aria-pressed="true"` em ouro + traço de 2 px à esquerda).

## Moldura do editor (`app/src/editor/frame/`)

Comportamento e grade em [`../editor.md`](../editor.md). Todos leem o `Translator` do contexto.

| Componente | Props | HTML |
| ---------- | ----- | ---- |
| `TitleBar` | — | `<header class="title-bar">` com `img.title-bar__brand` (`app/assets/brand/daidalos-icon.svg` por `asset!`, `alt` "Daidalos"), `p.title-bar__path` (`span.title-bar__library` + `span.title-bar__map`; a barra "/" vem do CSS) e `div.title-bar__actions` com desfazer/refazer `IconButton` desabilitados |
| `ToolBar` | `active: EditorTool`, `show_tip: bool`, `on_select: EventHandler<EditorTool>` | `<div class="tool-bar" role="toolbar" aria-label="Ferramentas" aria-orientation="vertical">`; por ferramenta `div.tool-bar__item` com `IconButton` `Tool` (`aria-label` "Parede (W)", só a ativa com `aria-pressed="true"`) e `span.tool-tip` (`aria-hidden`, nome + `kbd` do atalho); `div.tool-bar__separator role="separator"` antes de Parede e de Objeto |
| `SidePanels` | `grid: GridSettings` | `<aside class="side-panels">` com dois `PanelSection`: Camadas (ação "+" desabilitada, `p.panel-empty`) e Grid (`dl.property-list` de `div.property-list__row` `dt`/`dd.mono`: interruptor `span.switch-indicator role="img"` com `data-on`, amostra `span.color-swatch` + hex, opacidade, espessura, estilo; `p.panel-note`) |
| `StatusBar` | `tool: EditorTool`, `cursor: Option<CellCoord>` (opcional), `zoom_percent: f32` (padrão 100), `frame_rate: FrameRateReadout` (padrão `Off`) | `<footer class="status-bar">` com `span.status-bar__cell` ("x −4 · y 7", vazio com o cursor fora), o zoom ("140 %", inteiro), "snap ligado", `span.status-bar__fps` só na cena de carga ("58 fps · 17,2 ms" pela mediana, "— fps" sem amostras) e `span.status-bar__hint` (a dica da ferramenta; na cena de carga, a dica de medir) |
| `Viewport` (`editor/viewport.rs`) | `camera: Camera`, `size: ViewportSize`, `grid: GridSettings`, `scene: Option<Rc<StressScene>>` (padrão `None`) | `<svg class="viewport-canvas" aria-hidden>`: `rect` de fundo `MAP_BACKGROUND_DEFAULT`, `g.stress-scene` só com `scene` (um `rect` por objeto visível e `path.stress-walls`), `path.viewport-grid` (um só; `stroke`/`stroke-opacity`/`stroke-width` do grid, `stroke-dasharray` no pontilhado) e `path.origin-cross` |

## Ícones (`IconName`)

`Select`, `PaintCell`, `TextureBrush`, `Fill`, `Eraser`, `Wall`, `Door`, `Object`, `Scatter`, `Note`, `Undo`, `Redo`, `Plus` (lista em `IconName::ALL`). Paths do mockup aprovado: Lucide simplificado para Selecionar, Preenchimento, Borracha, Objeto, Nota, Desfazer, Refazer e `plus`; traço da marca para Pintar célula, Pincel de textura, Parede, Porta/janela e Dispersão. Ícone novo: variante + `const` de traços em `icon.rs`, crédito em `app/assets/CREDITS.md` se vier de fora.

## Token → classe (`app/assets/theme.css`)

| Classe | Tokens |
| ------ | ------ |
| `body` | fundo `--color-background`, texto `--color-foreground`, `--font-sans` 15/1.5 |
| `:focus-visible` | contorno `--focus-ring-width` em `--color-primary`, afastado `--focus-ring-offset` |
| `.icon` | 16 × 16; cor herdada (`currentColor`) |
| `.icon-button` | texto `--color-muted-foreground`, raio `--radius`; hover fundo `--color-muted` e texto `--color-foreground`; desabilitado `--opacity-disabled`; transição de cor `--transition-fast` |
| `.icon-button--small` | 28 × 28 |
| `.icon-button--tool` | 52 × 44, reto; `[aria-pressed='true']` texto e traço `::before` de 2 px em `--color-primary` |
| `.panel-section` | fio inferior `--color-border`, sem raio |
| `.panel-section__title` | `--font-sans` 600 12, `letter-spacing: 0.12em`, caixa alta, `--color-muted-foreground`; ação empurrada à direita |
| `.editor-frame` | grade 52 px \| 1fr \| 272 px × 48 px / 1fr / 32 px, fundo `--color-panel`; sem contorno de foco (só segura o foco dos atalhos) |
| `.title-bar`, `.tool-bar`, `.side-panels`, `.status-bar` | fios `--color-border`; caminho do título 13 px `--color-muted-foreground` com o mapa em `--color-foreground`; rodapé `--font-mono` 12 `--color-muted-foreground`, dica em `--font-sans` |
| `.editor-viewport` (+ `--pan-ready`, `--panning`) | `user-select: none`; mão aberta (`grab`) com o espaço segurado, fechada (`grabbing`) no arraste |
| `.viewport-canvas`, `.origin-cross`, `.status-bar__cell` | SVG em bloco e `pointer-events: none` (os eventos ficam no `main`); cruz em `--color-guide` 1,5 px; célula do rodapé com `min-width: 17ch` (não pula) |
| `.tool-tip` | fundo `--color-card`, borda `--color-border`, raio `--radius`, 12 px; aparece no hover, com `:has(:focus-visible)` e com `.tool-tip--shown` |
| `.property-list__row` | 13 px 500 `--color-label`, fio `--color-divider` entre linhas; valor mono 12 `--color-muted-foreground` |
| `.switch-indicator` | 42 × 24, `--color-input` desligado e `--color-primary` com `data-on='true'`; bolinha `--color-primary-foreground` |
| `.panel-empty`, `.panel-note`, `.color-swatch` | 13 px `--color-muted-foreground` (detalhe e nota 12 px `--color-placeholder`); amostra 12 × 12 com borda `--color-input` |
| `.type-brand` / `.type-display` / `.mono`, `kbd`, `code` | `--font-brand` (0.32em, caixa alta) / `--font-display` 32/600 / `--font-mono` sem ligaduras; `kbd` com borda `--color-input` e `--radius` |

## Lente de interface (skill `refatorar`)

Acusa em `app/src/`: cor crua (`#…`, `rgb(`), `transition: all`, botão de ícone sem `aria-label` (o `IconButton` exige o prop), texto de UI literal no RSX (use `tr`), espaço ou raio fora das variáveis do tema. Cor nova é pergunta: entra primeiro em `design-system/cores.md`, depois no `:root`.
