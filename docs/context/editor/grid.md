# Grid: botão, popover, prévia e `#`

Como o mestre muda o grid do mapa (`GridSettings`: visível, cor, opacidade, espessura em células, linha ou pontilhado). Hub: [`../editor.md`](../editor.md). Props e HTML de `GridControl`, `GridPopover` e `StatusBar`: [`../app/interface-moldura.md`](../app/interface-moldura.md). Como o viewport desenha as linhas: [`viewport.md`](viewport.md). Comando: [`../core.md`](../core.md). Exportação com o grid oculto: [`exportacao.md`](exportacao.md).

## Onde mora

- `app/src/editor/frame/grid_control.rs`: `GridControl`, o botão do rodapé ("grid", ou "grid oculto"), que abre o popover.
- `app/src/editor/frame/grid_popover.rs`: `GridPopover`: "Mostrar", cor, opacidade, espessura (% da célula, 1 a 10, de 0,5 em 0,5), traço e "Restaurar padrão" (não mexe no mostrar/ocultar).
- `app/src/routes/editor/grid_events.rs`: `use_grid_link(editing, stopped)` → `GridLink`: `control(saved)` (o `Element` que vai à `StatusBar`), `shown(saved)` (o grid do viewport) e `takes_key` (o `#`).

## Regras

- Toda mudança é um `EditCommand::SetGrid` (um passo de undo, sobe a `revision()`, entra no autosave); a recusa do core só loga.
- O arraste de opacidade e espessura é **prévia**: vai só ao `look.grid` do `ViewportPane`, sem mexer no documento; soltar cria o passo de undo. A cor muda ao escolher.
- O `GridControl` recebe sempre o grid do **documento**, nunca o da prévia: com a prévia, soltar não emitiria `on_change`.
- Salvamento parado: `#` e popover não mudam nada (controles desabilitados; o botão abre mesmo assim) e a prévia deixa de valer.
- Sem mapa (abrindo): botão desabilitado e `#` sem efeito.

## Teclas

- `#` (`Key::Character("#")`, com ou sem Shift; com Ctrl, Alt ou Meta não) mostra ou oculta. No `onkeydown` da moldura vem depois da exportação (com o diálogo aberto ou marcando a área, não chega) e antes da navegação.
- Com o popover aberto, `Esc` o fecha; `#`, Ctrl+Z, Ctrl+Y e Ctrl+Shift+Z seguem ao editor; o resto para no popover.

## Testes

- `cargo test -p daidalos-app routes::editor::tests::grid`: a moldura inteira (`#`, popover, prévia, salvamento parado, sem mapa).
- `cargo test -p daidalos-app grid_control grid_popover`: os componentes. `cargo test -p daidalos-core grid`: o comando.
