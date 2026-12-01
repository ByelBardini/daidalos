---
description: Planeja a construção de uma tela do app a partir de um HTML de exemplo pela skill planejar — classifica o tipo de tela, pesquisa o mercado, leva cada divergência ao grill com recomendação, publica as telas renderizadas com os componentes reais e escreve o plano em pasta em que o HTML é base, nunca lei.
argument-hint: [caminho do HTML de exemplo] [descrição breve da tela]
allowed-tools: Skill, Read, Grep, Glob, WebSearch, WebFetch, AskUserQuestion, Write, Edit, Bash(date:*), Bash(ls:*), Bash(find:*), Bash(mkdir:*), Bash(cargo:*), mcp__plugin_context7_context7__resolve-library-id, mcp__plugin_context7_context7__query-docs, mcp__claude-artifacts__publish_files, mcp__claude-artifacts__get_artifact
---

# /construir-tela — Plano de tela a partir de um HTML de exemplo

1. Sem o caminho do HTML em `$ARGUMENTS` nem na conversa: pergunte por ele antes de qualquer outra coisa.
2. Invoque a skill com a entrada: `Skill(planejar, args: "a partir deste HTML: $ARGUMENTS")` e siga o passo a passo dela com a seção "A partir de um HTML": o exemplo é base, nunca lei, e o código dele nunca é transcrito.
3. Termina com a pasta `docs/plans/<data>-tela-<slug>/` aguardando aprovação, as telas publicadas e a conferência do plano sem `erro`.
