# Exportação no editor

Hub: [`../editor.md`](../editor.md). Regras do que vira imagem e do tamanho: [`../core/exportacao.md`](../core/exportacao.md). O mesmo diálogo exporta o `.lkmap` do Lorkarium. O botão "Exportar" da barra de título e o Ctrl+E abrem o diálogo, a imagem é gerada em segundo plano ([`../app.md`](../app.md), "Exportação em segundo plano") e a faixa acompanha no editor e na biblioteca. "Marcar área" e "Ajustar área" levam ao mapa ("Marcar a área", abaixo); "Remover área" a tira.

| Arquivo | O quê |
| ------- | ----- |
| `src/editor/export_options.rs` | Modelo sem UI: `FormatChoice`, `ExportMemory` (formato, qualidade, sem perdas, pixels, iluminação; `remember` e `remember_lorkarium`), `ExportForm` (`summary`, `options`, `grid`/`set_grid`, `master`/`set_master`, `makes_tokens`/`set_tokens`), `ExportSummary` (com `legend`), `visible_note_count`, `is_master_image`, `ExportRefusal`, `PIXEL_PRESETS`; fábricas de teste em `export_options/fixtures.rs`; `export_options/lorkarium.rs`: `ExportForm::lorkarium_summary`, `LorkariumRefusal` |
| `src/editor/frame/export_dialog/` | `ExportDialog { map, memory, busy, locked, on_event }` e `ExportDialogEvent::{Export(ExportOptions), ExportLorkarium(ExportOptions), MarkArea, ClearArea, Close}`; `fields.rs` (campos, inclusive `MasterField`), `summary.rs` (tamanho, aviso, erro da imagem), `lorkarium.rs` (o mesmo para o `.lkmap`) |
| `src/routes/editor/export_events.rs` | `ExportLink`: liga o botão, o Ctrl+E e o diálogo ao mapa e ao `ExportDriver` |
| `src/editor/export_area_gesture.rs` | `ExportAreaDraft`: o gesto sem UI (arraste cria, 8 alças ajustam, `cancel_drag`) |
| `src/editor/viewport/export_area_outline.rs` | A borda tracejada da área (`.export-area-outline`) e, no modo, as alças |
| `src/editor/frame/export_area_bar.rs` | `ExportAreaBar { area, on_action }`: tamanho, "Cancelar", "Usar esta área" |
| `src/routes/editor/viewport_pane/export_area_gesture.rs` | `AreaMarking`: o modo ligado ao mouse do viewport; vai no contexto |
| `src/components/export_strip.rs` | `ExportStrip` (lê os contextos do `ExportHost`; sem eles não desenha) e `ExportStripView { status, on_action }` |
| `src/i18n/pt-BR/export.ftl` | Textos (`export-*`, a faixa em `export-strip-*`) |

## Regras

- A região, o tamanho e o veredito saem de `export_region`, `ImageSize::of` e `verdict` do core; o app não refaz a conta.
- Camadas começam marcadas se visíveis. Com área marcada no mapa, "Área marcada" já vem escolhida; sem área ela fica desligada (e uma área removida volta para o conteúdo).
- A caixa "Grid" abre como o mapa (`map.grid().visible`): o que se vê é o que se exporta. Mudá-la vale só para aquela imagem, não altera o documento e fica **fora da `ExportMemory`** (ao voltar de "Marcar área", segue o mapa de novo).
- "outro" aceita inteiro de 10 a 400 e recusa o resto no próprio campo; enquanto tem texto, nenhum valor pronto fica marcado.
- "Exportar…" fica desligado sem região, acima do limite do formato, com "outro" recusado e com `busy` (exportação rodando). Imagem grande só avisa.
- "Escuridão e luzes" só aparece com a iluminação do mapa ligada; a escolha lembrada vai nas opções mesmo assim (o core ignora com a luz desligada).
- `ExportMemory` é atualizada pelas opções exportadas (`remember`): o que o formato não usa fica como estava. Escolhas de um diálogo fechado sem exportar se perdem.
- O diálogo é o `Dialog` compartilhado alargado por `.dialog:has(.export)` (640 px, rola quando não cabe).

## Formato Lorkarium

- Quarta opção de "Formato". Somem qualidade, "Sem perdas", "Imagem do mestre" e "Escuridão e luzes"; a seção vira "No Lorkarium" com "Mostrar o grid".
- Cada camada de Objetos marcada ganha, na própria linha, o botão "Token" (`.tag-chip`, `aria-pressed`) (`ExportForm::makes_tokens`/`set_tokens`), que vai em `ExportOptions::token_layers` só neste formato. A escolha não fica na memória da sessão.
- Contagens, redução de resolução, áreas que não vão e recusas vêm de `lorkarium_summary` do core; o app não refaz tetos. "Exportar…" fica desligado quando ele recusa.
- As camadas de Notas nunca entram, mesmo com a "Imagem do mestre" marcada antes de trocar de formato. O nome sugerido é o do mapa.

## Imagem do mestre

- A caixa "Imagem do mestre" só existe com nota em camada de Notas **visível** (`visible_note_count`). Começa desmarcada a cada diálogo (inclusive ao voltar de "Marcar área") e **fora da `ExportMemory`**: lembrada, levaria as notas aos jogadores na exportação seguinte.
- Marcada, o aviso conta as notas das camadas visíveis (inclusive as de fora da área marcada, que o core deixa fora da legenda) e `options.layers` ganha os ids dessas camadas. Desmarcada, nenhuma camada de Notas entra.
- Não há campo "tipo de imagem" no pedido: `is_master_image(mapa, options)` diz que é do mestre quando `options.layers` tem uma camada de Notas. O trabalho chama `export_master_image` em vez de `export_image`, e o "Tentar de novo" repete o mesmo tipo.
- Tamanho e veredito vêm de `master_image_size`; com coluna de legenda o resumo termina em ", com a legenda" e o limite do formato vale para a largura somada.
- O nome sugerido é "<mapa> (mestre)" (`export-master-file`), montado em `export_events.rs` e passado a `ExportDriver::start`.

## Imagens do trabalho

- `services/export/assets.rs`: `PackRenderAssets::load(mapa, texturas, objetos)` lê antes o que o mapa usa, porque o trabalho roda em outra thread. Entrega textura, objeto e `opening_sprite` (os PNGs embutidos do `OpeningPack`, só dos sprites que alguma porta ou janela do mapa usa). Sem o sprite o core desenharia o retângulo liso, que ignora porta aberta e espelho.

## Marcar a área

- Sempre em células inteiras (o snap e o Alt não valem), de 1 a 1000 de lado. O arraste cobre as células tocadas; a alça vai à linha do grid mais perto e para a 1 célula do lado oposto. Clique sem arrastar (até 3 px) não cria nem troca o retângulo.
- No modo, o botão esquerdo é só do retângulo; meio, direito, espaço, roda, setas e os atalhos de zoom continuam navegando. As outras teclas não chegam às ferramentas, e a barra de estilo, a prévia e a seleção somem do viewport. O "Exportar" da barra de título fica desligado.
- Enter ou "Usar esta área" grava um `SetExportArea` (um passo de undo; área igual não muda o mapa) e reabre o diálogo com "Área marcada". Esc no meio do arraste volta ao retângulo anterior; sem arraste (ou "Cancelar") reabre o diálogo sem mudar nada.
- A borda aparece sempre que o mapa tem área, também fora do modo, e nunca sai no arquivo.
- Salvamento parado: `locked` desliga "Marcar área" e "Remover área".
- O diálogo é desmontado durante o modo: ao voltar, vale a `ExportMemory`; camadas e escolhas não exportadas se perdem.

## Ligação na tela

- Ctrl+E é só Ctrl (com Shift ou Alt não vale); campos de texto param a tecla antes da moldura. Com o diálogo aberto a moldura não age em tecla nenhuma; ao fechar, o foco volta para `.editor-frame`.
- Confirmar fecha o diálogo e depois chama `ExportDriver::start` com uma cópia do documento, numa tarefa do app (`spawn_forever`): o "Salvar como" é assíncrono e, enquanto não responde, um segundo pedido não abre outro.
- Faixa: andamento com `role="progressbar"` e "Cancelar"; pronto com "Mostrar na pasta" e "Fechar" (e quantos objetos sem imagem ficaram de fora); falha (`role="alert"`) com o motivo, "Tentar de novo" e "Fechar".

## Medida: 200 × 200 células a 70 px (14.000 × 14.000)

Release, `export_image` direto no core, Windows, em 2026-12-14: mapa com chão texturizado, 100 paredes e 100 luzes, grid e escuridão. A interface não foi medida no app aberto.

| Formato | Tempo | Arquivo |
| ------- | ----- | ------- |
| PNG | 31 s | 17 MB |
| JPG 90 | 36 s | 17 MB |
| WebP sem perdas | 93 s | 2 MB |
| WebP 90 | 118 s | 16 MB |

- O WebP 90 falhava nesse tamanho (`PARTITION0_OVERFLOW`); corrigido no core ([`../core/exportacao.md`](../core/exportacao.md), "WebP grande"). A linha dele foi medida depois da correção, com um mapa refeito nos mesmos moldes.
