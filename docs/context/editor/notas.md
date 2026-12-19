# Notas do mestre no editor

Hub: [`../editor.md`](../editor.md). Documento, numeração e comandos: [`../core.md`](../core.md). Desenho dos pinos: [`viewport.md`](viewport.md).

## Ferramenta Nota (N) e a Selecionar

- As duas só agem com uma camada de Notas ativa, visível e destravada e o salvamento andando; fora disso, o rodapé diz o motivo.
- Apertar num pino **da camada ativa** o seleciona (sobrepostos, o de cima) e arma o arraste; pino de outra camada de Notas não é pego. Até 3 px é clique e não gera comando; passando disso o pino segue o cursor (deslocamento com snap XOR Alt) e soltar é um `ReplaceNotes`.
- Apertar no vazio: a Nota faz um `AddNotes` no ponto (snap XOR Alt), com texto vazio, ícone `Note` e cor `#d8b25a`, e a nota nasce selecionada; a Selecionar limpa a seleção.
- Del e Backspace → `RemoveNotes`; o desfazer devolve a nota na mesma posição da camada, então com o mesmo número. Esc limpa.
- Desfazer no meio do arraste desiste dele (o gesto guarda a `revision()` do aperto); o cursor sair do viewport também.
- A seleção é de **uma** nota. Cai ao trocar de camada e em qualquer troca de ferramenta, inclusive entre Nota e Selecionar (`keeps_selection`, lida pelo efeito `use_cancel_gestures_on_change`).
- Rodapé com nota selecionada: `editor-note-selection-hint`. Não há barra de estilo para nota.

## Cartão da nota

- Aberto ⇔ há nota selecionada (na Selecionar ou na Nota, com a camada aceitando edição). Criar abre com o foco no texto; clicar num pino abre **sem** foco, para Del continuar apagando a nota. Some enquanto o botão está apertado num pino e durante o modo de marcar a área de exportação.
- Fica à direita do pino; sem caber, à esquerda; sem caber para baixo, sobe (`card_corner`). A posição sai da câmera a cada render, então acompanha pan e zoom. A altura é medida por `onresize` (300 px de estimativa antes).
- Título "Nota N" (`numbered_notes`), texto, 6 ícones, 6 amostras de cor + "Outra cor" (`ColorPopover` sem a aba Textura), "Apagar nota" (sem confirmação) e o contador. Ícone e cor valem na hora, um passo cada, depois de gravar o rascunho.

## Rascunho do texto

- O digitado fica em `NoteDraft` e vira **um** `ReplaceNotes` ao sair do campo, em Ctrl+Enter, em "Fechar", no clique no mapa (antes do gesto, para o arraste nascer com a revisão nova), quando a nota deixa de ser a selecionada (efeito: ferramenta, camada, lista) e antes de sair do mapa ou fechar a janela ([`salvamento.md`](salvamento.md)). Texto igual não gera passo; nota que já não existe descarta o rascunho.
- Esc (no campo ou na moldura) descarta o rascunho.
- Acima de 2.000 caracteres: aviso, contador e `aria-invalid`, nenhum comando; "Fechar", Ctrl+Enter e o clique no mapa não fecham. Trocar de ferramenta ou camada fecha o cartão, mas o rascunho fica e volta se a mesma nota for reaberta (até outra nota ser digitada).
- O campo para a propagação das teclas; o cartão, a de `resize` ([`armadilhas.md`](armadilhas.md)), `mousedown`, `mousemove`, duplo clique, roda e menu de contexto. O `mouseup` sobe, para soltar um pan começado no mapa.

## Seção Notas do painel

- Aparece abaixo de "Iluminação do mapa" quando o documento tem camada de Notas. Uma linha por nota das camadas **visíveis**, em ordem de número (os números contam as ocultas): selo na cor da nota e a primeira linha escrita do texto (com "…" quando há mais; o CSS corta a comprida), ou "Sem texto". Sem linhas, o texto vazio.
- Clicar centra a câmera no pino (zoom mantido), ativa a camada, seleciona e abre o cartão **sem** foco no texto; fora da Selecionar e da Nota, passa à Selecionar. Camada travada ou salvamento parado: só centra.
- Arrastar uma linha sobre outra **da mesma camada** é um `MoveNote` (renumera; um Ctrl+Z). Outra camada, camada travada ou salvamento parado: nada.
- A troca de ferramenta derruba a seleção de nota num efeito, que rodaria depois do clique: a lista avisa antes por `NoteLink::keep_through_the_tool_switch`, e `use_cancel_gestures_on_change` mantém aquela nota.

## Onde mora

- `editor/note_gesture.rs` (sem UI): acerto no pino, `NoteGesture`, `new_note`, `remove_note`, `keeps_selection` e o lado do pino (`PIN_SIZE_PX`, o mesmo do desenho). O alcance é o quadrado do pino em pixels de tela: não muda com o zoom; o selo do número não conta.
- `editor/map_editing/note_pick.rs`: `note_selection`, `select_note`, `active_notes`.
- `routes/editor/viewport_pane/note_gesture.rs` (`NotePointer`): vive dentro do `SelectionState`, que atende a Selecionar e, com o prop `notes` do `ViewportPane`, a ferramenta Nota. A prévia do arraste é o documento desenhado com o `ReplaceNotes` aplicado numa cópia.
- A moldura tracejada de 40 px do pino selecionado sai do `SelectionOverlay` (`SelectionView::note`, `.note-selection`).
- Lista: `editor/frame/notes_panel.rs` (só apresentação) e `routes/editor/note_list.rs` (linhas a partir do documento, clique e arraste).
- Id novo por `IdSource::note_id()`.
- Cartão: `editor/note_draft.rs` (rascunho, `restyle`, posição), `editor/frame/note_card.rs` (só apresentação), `routes/editor/note_events.rs` (`NoteLink`, por contexto: rascunho, foco e a volta do foco à moldura quando o cartão fecha, sem o que os atalhos morrem).

## Testes

- `cargo test -p daidalos-app note`: gesto, seleção, rascunho e a moldura por `dioxus-ssr` (`routes::editor::tests::note_tool`, `note_card`, `note_leaving`, `notes_panel`).
- O teste do cartão precisa de `settle` depois da tecla N: o efeito da troca de ferramenta, se rodar depois da criação, limpa a seleção.
- **Não verificado no app real:** foco no campo ao criar, `blur`, posição e altura do cartão, o seletor de cor dentro dele e a volta do foco à moldura só têm testes (SSR não dispara `onmounted` nem `onresize`).
- No SSR o viewport tem 0 × 0 e o culling tira os pinos: para conferir posição na tela, leia a moldura `.note-selection`.
- A seleção que cai na troca de ferramenta cai num efeito: o teste precisa do `settle`, antes e depois.

## Exportação

A nota só sai do app na "Imagem do mestre" do diálogo de exportar (pinos numerados e legenda); a imagem dos jogadores nunca a leva. Regras em [`exportacao.md`](exportacao.md), "Imagem do mestre".
