---
name: planejar
description: Transforma um pedido em plano de implementação em pasta (README + um arquivo por fase, lido pelo /executar-plano). Pesquisa o mercado, entrevista pela árvore de decisões (uma pergunta por vez quando a resposta abre galho, sempre com recomendação), confere docs/context e o docs/spec.md para não repetir código, publica as telas renderizadas com os componentes reais quando o pedido mexe em interface e entrega fases TDD para aprovação manual. Use quando o usuário pedir para planejar uma feature, planejar uma tela, montar um plano, ou planejar "a partir deste HTML".
argument-hint: [pedido] ou [caminho do HTML de exemplo] [descrição da tela]
allowed-tools: Read, Grep, Glob, WebSearch, WebFetch, AskUserQuestion, Write, Edit, Bash(date:*), Bash(ls:*), Bash(find:*), Bash(mkdir:*), Bash(cargo:*), mcp__plugin_context7_context7__resolve-library-id, mcp__plugin_context7_context7__query-docs, mcp__claude-artifacts__publish_files, mcp__claude-artifacts__get_artifact
---

# planejar — Do pedido ao plano em pasta

O produto é uma pasta `docs/plans/<data>-<slug>/`: `README.md` (status, contexto, decisões, telas, índice das fases, fora do escopo) e um `fase-NN-<área>-<slug>.md` por fase, que é a sessão do `/executar-plano`. Quem executa a fase lê o README e o arquivo dela, e nada mais: tudo o que a fase precisa saber está num dos dois. Caminhos relativos à raiz do repositório.

Referências, carregadas só quando o galho pede:

- [`grill.md`](grill.md): a entrevista. **Sempre.**
- [`telas.md`](telas.md) e `docs/context/app/interface.md` (quando existir): só se o pedido toca `app/`.
- [`modelo/`](modelo/): o README e duas fases de exemplo, no formato que o `/executar-plano` lê. Copie a forma, nunca o conteúdo.

## Regras invioláveis

1. **Não implementa.** Nenhum código de produção, teste ou config. Escreve só a pasta do plano (as telas de mockup moram nela).
2. **Pergunta antes de escrever.** Nenhuma fase sai com decisão em aberto, e a pasta só é escrita depois do "ok" no resumo da árvore (`grill.md`).
3. **Toda pergunta traz recomendação**: primeira opção com "(Recomendado)", e o porquê vem da pesquisa, da spec ou do projeto, nunca "porque sim".
4. **Termina aguardando aprovação.** Escrita a pasta, pare. Nem "só a fase 1".
5. **Todo teste nasce pelo `/testar`.** O passo 1 de cada fase é a chamada dele com os cenários do contrato. Fatia nova do server vai pelo `/desenvolver-server`; refatoração prevista, pelo `/refatorar-server` ou `/refatorar-app`.

## Passo a passo

1. **Entender.** O pedido chega nos argumentos; vazio, pergunte o que planejar. Reformule em 2–3 frases (o quê, para quem, qual problema) e ache no `docs/spec.md` a seção do escopo (§1, §5–§8), a fase (§10) e o que está fora do escopo. Veio um HTML de exemplo: siga também a seção "A partir de um HTML".
2. **Pesquisar.** 2–4 `WebSearch` sobre como o mercado resolve (para um editor de mapas: Dungeondraft, Inkarnate, Dungeon Painter Studio, os editores de mapa do Foundry e do Owlbear Rodeo; para o resto, a boa prática do tema); `context7` ou docs.rs para lib do projeto (Dioxus, Axum, SQLx e tiny-skia mudam de API entre versões). Anote fontes: entram no Contexto.
3. **Grill**, pelo `grill.md`, até o resumo da árvore receber "ok".
4. **Explorar `docs/context`.** `AGENTS.md`, o hub da área e só o sub-arquivo que o pedido precisa; confirme no código (Glob/Grep/Read) que o documentado existe. Duas listas para o README: **o que será reaproveitado** (com caminho) e **o que será criado do zero**. Área sem doc: a fase cria o hub (nome pela regra do `/atualizar-contexto`).
5. **Telas**, se houver UI: pelo `telas.md`, antes das fases. A reação do usuário à tela pode reabrir um galho do grill; reabra.
6. **Fases.** Pequenas, uma sessão cada, na ordem natural core → api → server → app. Cada uma declara `**Depende de:**` (a dependência real, nunca a ordem do texto) e `**Arquivos:**` (o que cria ou edita, com caminho inteiro; pasta com `/` no fim cobre tudo abaixo) e segue os 5 passos do modelo: `/testar` com os cenários → ver falhar → implementar o mínimo → ver passar, Clippy limpo, `cargo fmt --all --check` → atualizar `docs/context/`.
7. **Escrever a pasta.** `date +%Y-%m-%d`; `mkdir -p docs/plans/<data>-<slug>`; o README e os arquivos de fase a partir do `modelo/`. Nome de fase: `fase-NN-<área>-<slug>.md`, com a área do crate (`core`, `api`, `server`, `app`, `xtask`).
8. **Conferir** pela lista de "Conferência do plano" abaixo: nenhum `erro`; `aviso` se resolve dando o caminho inteiro ou declarando a dependência.
9. **Encerrar.** Mostre o caminho da pasta, uma linha por fase, as decisões e o link das telas. Diga que o plano roda num chat novo com `/executar-plano docs/plans/<data>-<slug>`.

## Camadas dos cenários

Cenário vem do contrato (doc da área, spec, assinatura, `return Err` e `if` da fonte), nunca de "linha não coberta"; valor esperado escrito à mão; I/O externo por fake nomeado. Cada cenário diz a camada:

- **core**: unit puro (valor recusa citando o valor; a mesma entrada dá o mesmo resultado); **golden** para render e exportação.
- **api**: unit só para tipo com validação própria.
- **server**: unit para domínio e serviço com fakes nomeados (sem banco, sem Axum); **integração** (`server/tests/`, `#[sqlx::test]`, Router real) para rotas, repositório, autenticação e **isolamento por dono** — "o usuário B não vê o mapa do A (404)" é cenário obrigatório de todo dado de usuário.
- **app**: sem UI para estado, câmera e ferramentas do editor; componente por `dioxus-ssr`, cobrindo os estados obrigatórios da tela.

## Conferência do plano

Até existir um verificador automático, confira à mão cada item; `erro` impede de encerrar, `aviso` vai citado no README:

| achado                  | nível | o que é                                                                                                     |
| ----------------------- | ----- | ----------------------------------------------------------------------------------------------------------- |
| `fase-sem-arquivo`      | erro  | linha do índice `## Fases` que aponta para arquivo que não existe                                           |
| `fase-fora-do-indice`   | erro  | `fase-NN-*.md` na pasta sem linha no índice                                                                 |
| `dependencia-inexistente` | erro | `**Depende de:**` cita fase que não existe                                                                  |
| `ciclo`                 | erro  | fases que dependem uma da outra, direta ou indiretamente                                                    |
| `decisao-em-aberto`     | erro  | "a decidir", "talvez", "ou X ou Y" numa fase                                                                |
| `caminho-impreciso`     | aviso | `**Arquivos:**` com nome solto (`domain.rs`) ou placeholder (`<caminho>`): a fase roda sozinha              |
| `fase-sem-arquivos`     | aviso | fase sem `**Arquivos:**`: roda sozinha, sem paralelismo                                                     |
| `arquivo-disputado`     | aviso | o mesmo arquivo em duas fases sem dependência entre elas: as duas não podem rodar juntas                    |
| `fase-sem-testar`       | aviso | passo 1 da fase não chama o `/testar` com cenários                                                          |

## Armadilhas do formato

- **Doc não é arquivo de dono.** Em `**Arquivos:**`, todo caminho sob `docs/context/` vira trava de doc e sai da lista de dono, mesmo quando a fase cria o doc. O doc entra só no passo 5.
- **Arquivo de configuração da raiz é trava, não dono.** `Cargo.toml`, `Cargo.lock`, `clippy.toml`, `rustfmt.toml` e `server/migrations/` são compartilhados: a fase que mexe neles os cita em `**Arquivos:**` e o `/executar-plano` a coloca sob a trava correspondente (só uma fase por vez).
- **Placeholder não é caminho.** `<caminho>` sobrando na fase vira `caminho-impreciso`, e a fase roda sozinha.

## A partir de um HTML

O `/construir-tela` chega aqui com um HTML de exemplo e uma descrição. **O HTML é base, nunca lei**: comunica o que a tela faz e mostra; quando diverge da boa prática ou do `interface.md`, vira pergunta do grill, com "Manter como no exemplo" entre as opções. O código nunca é transcrito: estilo inline, `onclick` e markup dão lugar aos componentes de `app/src/components/` e às variáveis do tema. O que o exemplo desenha como mapa, grid ou objeto vai para o viewport do editor (`app/src/editor/`, SVG a partir do documento), não para um componente de painel.

Antes do grill, leia o HTML inteiro e tire a intenção:

- **Tipo de tela** (editor, painel lateral, paleta de assets, biblioteca, formulário, configuração, exportação): é ele que guia a pesquisa do passo 2.
- **Blocos e hierarquia**: o que é primário, o que é secundário, o que é painel e o que é viewport.
- **Ações**: para cada uma, se é comando do core (entra no undo/redo e no autosave), chamada ao servidor (salvar, listar, enviar asset) ou estado local (selecionar, dar zoom).
- **Dados e de quem são.** Dado, rota ou campo que o servidor ou o documento não têm é galho de escopo no grill: só o app contra um tipo do plano, ou fases de core/server.
- **Estados ausentes**: HTML estático quase nunca mostra vazio, carregando, erro, salvando e sem conexão. São obrigatórios; viram telas próprias no `telas.md`.

Compare o exemplo com o mercado e com o `interface.md`: cada divergência relevante entra no grill com o que o exemplo faz, o que o mercado faz e a recomendação. No README, o cabeçalho ganha `> **Exemplo de base:** <caminho do HTML>` e as decisões vindas do exemplo levam a coluna "No exemplo".
