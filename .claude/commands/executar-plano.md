---
description: Executa um plano do /planejamento como orquestrador pela skill executar-plano — reparte as fases em ondas de até 4 sessões paralelas no mesmo checkout (cada uma dona dos seus arquivos, com trava na migração, no Cargo.toml e nos docs), cada onda passa por um portão (fmt, clippy, testes) e o fim abre o /atualizar-contexto em esforço alto e o /commit em esforço baixo. Chame num chat novo, com o plano aprovado.
argument-hint: <docs/plans/<data>-<slug>/ ou docs/plans/<data>-<slug>.md>
allowed-tools: Skill, Read, Grep, Glob, Edit, Write, AskUserQuestion, Monitor, ToolSearch, SendMessage, Bash(cargo:*), Bash(docker:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(git branch:*), Bash(git switch:*), Bash(git rev-parse:*), Bash(ls:*), Bash(mkdir:*), Bash(rm:*)
---

# /executar-plano — Executar um plano aprovado em sessões paralelas

1. Sem plano em `$ARGUMENTS`: liste os planos de `docs/plans/` com `> **Status:** aguardando aprovação` — as pastas pelo `README.md` delas e os arquivos únicos — e pergunte qual deles executar.
2. Invoque a skill com o plano: `Skill(executar-plano, args: "$ARGUMENTS")` e siga o pré-voo, as ondas, o portão e o fechamento dela.
3. O orquestrador vai até o fim do plano sem esperar "continue" do usuário: só para em `parado`, pergunta ao usuário ou plano executado.
4. O esforço deste chat é o teto das sessões: as fases herdam o esforço daqui, e o `/atualizar-contexto` só roda em high se este chat estiver em high ou acima.
