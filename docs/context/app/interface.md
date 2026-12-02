# Interface do app

Hub: [`../app.md`](../app.md). Regras visuais em [`../design-system/interface.md`](../design-system/interface.md); aqui só o que existe no código.

## Componentes (`app/src/components/`)

| Componente | Props | HTML |
| ---------- | ----- | ---- |
| `Icon` | `name: IconName` | `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" … aria-hidden="true" focusable="false">` com um `<path>` por traço; traço preenchido sai `fill="currentColor" stroke="none"` |
| `IconButton` | `icon: IconName`, `aria_label: String` (obrigatório), `disabled: bool` (padrão `false`), `pressed: Option<bool>` (`aria-pressed`), `size: IconButtonSize` (padrão `Regular`), `onclick: Option<EventHandler<MouseEvent>>` | `<button class="icon-button…" type="button" aria-label="…" [aria-pressed] [disabled]>` + `Icon` |
| `PanelSection` | `title: String`, `action: Option<Element>`, `children` | `<section class="panel-section"><h2 class="panel-section__title"><span>título</span>[ação]</h2>filhos</section>` |
| `TextField` | `id`, `label`, `value`, `autocomplete` (`into String`), `placeholder: Option<String>`, `error: Option<String>`, `oninput: EventHandler<String>` | `div.form-field` > `label.form-field__label[for=id]` + `input.text-input#id[type=text]`; com erro `aria-invalid="true"`, `aria-describedby="<id>-error"` e `p.form-field__error#<id>-error` |
| `PasswordField` | `id`, `label`, `value`, `error: Option<String>`, `oninput: EventHandler<String>`, `show_label`, `hide_label` | como o `TextField`, o `input` (`type="password"`, `autocomplete="current-password"`) dentro de `div.password-input` com um `IconButton` `Eye`/`EyeOff` cujo `aria-label` é `show_label`/`hide_label`; o estado "à mostra" é um signal interno |
| `CheckboxField` | `checked: bool`, `label`, `onchange: EventHandler<bool>` | `label.checkbox-field` > `input.checkbox-field__input[type=checkbox]` (fora da vista, focável) + `span.checkbox-box[data-checked]` (com o `svg.checkbox-box__mark` ✓ só marcada) + o texto |
| `PrimaryButton` | `label`, `busy_label: Option<String>`, `busy: bool`, `kind: PrimaryButtonKind` (`Submit` padrão, `Button`), `inline: bool`, `onclick: Option<EventHandler<MouseEvent>>` | `button.primary-button[--inline]`; com `busy`, `disabled` e o texto `busy_label` |
| `FormMessage` | `tone: FormMessageTone` (`Error`, `Neutral`), `text` | `p.form-message[--error]` com `role="alert"` (erro) ou `"status"` (neutro), `Icon` `CircleAlert`/`Info` e `span` do texto |

O texto chega pronto do `Translator` (nunca literal no RSX). `IconButtonSize`: `Regular` (36 × 36, barra de título), `Small` (28 × 28, ação no título do painel), `Tool` (52 × 44, barra de ferramentas; ícone de 20 px; ativo com `aria-pressed="true"` em ouro + traço de 2 px à esquerda).

## Moldura do editor (`app/src/editor/frame/`)

Comportamento e grade em [`../editor.md`](../editor.md). Todos leem o `Translator` do contexto.

| Componente | Props | HTML |
| ---------- | ----- | ---- |
| `TitleBar` | — | `<header class="title-bar">` com `img.title-bar__brand` (`app/assets/brand/daidalos-icon.svg` por `asset!`, `alt` "Daidalos"), `p.title-bar__path` (`span.title-bar__library` + `span.title-bar__map`; a barra "/" vem do CSS) e `div.title-bar__actions` com desfazer/refazer `IconButton` desabilitados; `account: Option<TitleBarAccount>` (padrão `None`) acrescenta `div.title-bar__account` com `span.title-bar__user` e o `IconButton` `LogOut` ("Sair da conta <usuário>") |
| `ToolBar` | `active: EditorTool`, `show_tip: bool`, `on_select: EventHandler<EditorTool>` | `<div class="tool-bar" role="toolbar" aria-label="Ferramentas" aria-orientation="vertical">`; por ferramenta `div.tool-bar__item` com `IconButton` `Tool` (`aria-label` "Parede (W)", só a ativa com `aria-pressed="true"`) e `span.tool-tip` (`aria-hidden`, nome + `kbd` do atalho); `div.tool-bar__separator role="separator"` antes de Parede e de Objeto |
| `SidePanels` | `grid: GridSettings` | `<aside class="side-panels">` com dois `PanelSection`: Camadas (ação "+" desabilitada, `p.panel-empty`) e Grid (`dl.property-list` de `div.property-list__row` `dt`/`dd.mono`: interruptor `span.switch-indicator role="img"` com `data-on`, amostra `span.color-swatch` + hex, opacidade, espessura, estilo; `p.panel-note`) |
| `StatusBar` | `tool: EditorTool`, `cursor: Option<CellCoord>` (opcional), `zoom_percent: f32` (padrão 100), `frame_rate: FrameRateReadout` (padrão `Off`) | `<footer class="status-bar">` com `span.status-bar__cell` ("x −4 · y 7", vazio com o cursor fora), o zoom ("140 %", inteiro), "snap ligado", `span.status-bar__fps` só na cena de carga ("58 fps · 17,2 ms" pela mediana, "— fps" sem amostras) e `span.status-bar__hint` (a dica da ferramenta; na cena de carga, a dica de medir) |
| `Viewport` (`editor/viewport.rs`) | `camera: Camera`, `size: ViewportSize`, `grid: GridSettings`, `scene: Option<Rc<StressScene>>` (padrão `None`) | `<svg class="viewport-canvas" aria-hidden>`: `rect` de fundo `MAP_BACKGROUND_DEFAULT`, `g.stress-scene` só com `scene` (um `rect` por objeto visível e `path.stress-walls`), `path.viewport-grid` (um só; `stroke`/`stroke-opacity`/`stroke-width` do grid, `stroke-dasharray` no pontilhado) e `path.origin-cross` |

## Ícones (`IconName`)

`Select`, `PaintCell`, `TextureBrush`, `Fill`, `Eraser`, `Wall`, `Door`, `Object`, `Scatter`, `Note`, `Undo`, `Redo`, `Plus`, `Eye`, `EyeOff`, `LogOut`, `CircleAlert`, `Info` (lista em `IconName::ALL`). Os cinco do login são Lucide sem mudança; círculo do Lucide vira `path` de dois arcos (o `Icon` só desenha `path`). Paths do mockup aprovado: Lucide simplificado para Selecionar, Preenchimento, Borracha, Objeto, Nota, Desfazer, Refazer e `plus`; traço da marca para Pintar célula, Pincel de textura, Parede, Porta/janela e Dispersão. Ícone novo: variante + `const` de traços em `icon.rs`, crédito em `app/assets/CREDITS.md` se vier de fora.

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
| `.auth-screen`, `.auth-art*`, `.auth-column*`, `.brand-lockup*` | tela de entrada: grade 7fr \| 5fr em `--color-background`; mapa em `--color-panel` com fios `--color-border`; assinatura `--font-brand`; frase `--font-display` itálico 26; título `--font-display` 32/600; coluna do formulário até 360 px |
| `.map-*` | a ilustração `painel-mapa.svg` pintada por classe: `--color-panel`, `--color-input`, `--color-card`, `--color-selection` e `color-mix` de `--color-primary`/`--color-destructive`/`--color-muted-foreground` com `--color-card` |
| `.form-field*`, `.text-input`, `.password-input` | rótulo 13/500 `--color-label`; campo 44 px `--color-card`, borda `--color-input` (foco `--color-primary`, `aria-invalid` `--color-destructive`); exemplo `--color-placeholder`; erro 13 `--color-destructive-text` |
| `.form-message` (+ `--error`) | filete 2 px `--color-input`, texto `--color-label` 14; erro: filete `--color-destructive`, texto `--color-destructive-text` |
| `.checkbox-field`, `.checkbox-box`, `.checkbox-field__input` | rótulo 14 `--color-muted-foreground`; caixa 16 × 16 borda `--color-input`, marcada borda `--color-primary` e ✓ `--color-primary`; `:focus-visible + .checkbox-box` desenha o anel de foco |
| `.primary-button` (+ `--inline`) | 44 px, `--color-primary` / `--color-primary-foreground` 15/600, hover `--color-primary-hover`, desabilitado `--opacity-disabled` |
| `.boot-status*`, `.title-bar__account`, `.title-bar__user` | abertura: linha `--color-label`, detalhe `--color-muted-foreground`; conta na barra de título separada por fio `--color-border`, usuário 13 `--color-muted-foreground` |
