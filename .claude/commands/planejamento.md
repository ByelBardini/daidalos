---
description: Transforma um pedido em plano de implementação em pasta pela skill planejar — pesquisa o mercado, entrevista pela árvore de decisões com recomendação, confere docs/context e o docs/spec.md para não repetir código, publica as telas renderizadas com os componentes reais quando há UI e escreve README + um arquivo por fase TDD, para aprovação manual.
argument-hint: [descrição do que se quer planejar]
allowed-tools: Skill, Read, Grep, Glob, WebSearch, WebFetch, AskUserQuestion, Write, Edit, Bash(date:*), Bash(ls:*), Bash(find:*), Bash(mkdir:*), Bash(cargo:*), mcp__plugin_context7_context7__resolve-library-id, mcp__plugin_context7_context7__query-docs, mcp__claude-artifacts__publish_files, mcp__claude-artifacts__get_artifact
---

# /planejamento — Plano em pasta, fases TDD

1. Sem pedido em `$ARGUMENTS`: pergunte o que planejar antes de qualquer outra coisa.
2. Invoque a skill com o pedido: `Skill(planejar, args: "$ARGUMENTS")` e siga o passo a passo dela, do grill à conferência do plano sem `erro`.
3. Termina com a pasta `docs/plans/<data>-<slug>/` aguardando aprovação: nada de código, nem "só a fase 1". O plano roda num chat novo com `/executar-plano docs/plans/<data>-<slug>`.
