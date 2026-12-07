---
name: executar-plano
description: Executa um plano do /planejamento como orquestrador — lê o plano (fases, arquivos de dono, dependências), monta ondas de até 4 fases, abre uma sessão do app por fase no mesmo checkout, passa por um portão de qualidade a cada onda (fmt, clippy, testes da onda) e, no fim, abre uma sessão com o /atualizar-contexto (esforço alto) e outra com o /commit (esforço baixo). Não implementa nada sozinho. Use quando o usuário pedir para executar, implementar, rodar ou tocar um plano de docs/plans/.
argument-hint: <docs/plans/<data>-<slug>/ ou docs/plans/<data>-<slug>.md>
allowed-tools: Read, Grep, Glob, Edit, Write, AskUserQuestion, Monitor, ToolSearch, SendMessage, Bash(cargo:*), Bash(docker:*), Bash(git status:*), Bash(git diff:*), Bash(git log:*), Bash(git branch:*), Bash(git switch:*), Bash(git rev-parse:*), Bash(ls:*), Bash(mkdir:*), Bash(rm:*)
---

# /executar-plano — Orquestrar um plano em sessões paralelas

O plano chega em `$ARGUMENTS`: a pasta `docs/plans/<data>-<slug>/` (`README.md` com o status, as decisões e o índice `## Fases`, e um `fase-NN-<área>-<slug>.md` por fase) ou o arquivo único do `/refatorar`. A leitura do plano e a divisão em ondas são suas, pelas regras de [Ler o plano](#ler-o-plano): de que arquivos cada fase é dona, de quem ela depende, em que onda roda e que travas pega. Todo caminho abaixo é relativo à **raiz do repositório**.

Você é o **orquestrador**: abre as sessões, confere o que elas entregam e decide se a próxima onda sai. Quem escreve código são as sessões das fases.

> Um driver (`cargo xtask plano <pasta>`) pode fazer a leitura e o brief quando o volume de planos pedir. Até lá, as regras abaixo são o driver: siga-as ao pé da letra, porque o portão depende delas.

## Regras invioláveis

1. **O orquestrador não implementa.** Você não escreve código, teste nem doc de contexto. Só edita o status do plano, as notas da execução e os briefs. Fase vermelha volta para a sessão dela, e não para você.
2. **Uma sessão por fase, no máximo 4 ao mesmo tempo.** Duas sessões da mesma onda nunca são donas do mesmo arquivo.
3. **Nenhuma onda sai com o portão da anterior vermelho.** Vermelho volta uma vez para a sessão dona, com a saída crua. Se ficar vermelho de novo, pare e relate (é a regra do CLAUDE.md: correção que falha duas vezes para).
4. **Nunca faça push, nem commit pelas fases.** O único commit é o da sessão do `/commit`, no fim, e ele não faz push.
5. **Achado `erro` na leitura para tudo.** Um ciclo, uma dependência inexistente ou um plano sem fase: mostre o achado e pergunte. Não tente adivinhar a ordem.
6. **Nunca termine o turno com onda aberta ou portão pendente.** Só `parado`, pergunta ao usuário ou fim do plano encerram o turno. O aviso `<side-sessions-event>` do app é atalho, não requisito: ele fica retido em vários casos (muitos avisos seguidos sem mensagem do usuário, turno parado ou falho, usuário mexendo numa sessão da onda), e quem depende só dele trava até o usuário escrever.

## Ler o plano

1. **Fases**: na pasta, a ordem é a do índice `## Fases` do README; o texto, a dependência e os arquivos vêm do arquivo de cada fase (se o índice disser outra coisa, vale o arquivo: aviso `indice-divergente`). No arquivo único, cada `### Fase N` é uma fase.
2. **Arquivos de dono**: os caminhos de `**Arquivos:**`. Pasta com `/` no fim cobre tudo abaixo dela. Saem da lista de dono e viram **trava**:
   - `docs/context/…` e `AGENTS.md` → trava `docs`;
   - `Cargo.toml` (qualquer um), `Cargo.lock`, `clippy.toml`, `rustfmt.toml` → trava `cargo`;
   - `server/migrations/` → trava `migracao`.
   Nome solto (`domain.rs`) ou placeholder (`<caminho>`) é `caminho-impreciso`: a fase roda sozinha numa onda.
3. **Dependências**: as de `**Depende de:**`. Sem a linha, infira de forma conservadora: depende de toda fase anterior que divide arquivo com ela, e de toda fase anterior em `crates/core` ou `crates/api` quando ela é de `server/` ou `app/`. Fase sem `**Arquivos:**` (`fase-sem-arquivos`) depende de todas as anteriores e roda sozinha.
4. **Ondas**: a onda N tem as fases cujas dependências já estão em ondas anteriores, sem arquivo de dono em comum entre si, até 4. Sobrou fase pronta além do teto ou em conflito de arquivo, ela vai para a próxima onda.
5. **Achados**: `erro` — `ciclo`, `dependencia-inexistente`, `indice-sem-arquivo`, `fase-fora-do-indice`, plano sem fase; `aviso` — `caminho-impreciso`, `fase-sem-arquivos`, `arquivo-disputado`, `indice-divergente`.
6. **Testes da fase**: os caminhos de teste citados nos passos (o `mod tests` dos arquivos de dono, os arquivos de `tests/`) e os crates que ela toca, para o portão. **Portas**: a fase toca `server/tests/`, `repository.rs` ou `server/migrations/` → precisa do Postgres descartável no portão.

Mostre a tabela das ondas (onda, fase, título, arquivos de dono, travas, avisos) antes de abrir a primeira sessão.

## Pré-voo

0. **Retomada.** Se `<pasta da execução>/estado.md` já existe, leia-o e retome do passo gravado: não refaça branch, build nem `git status`, não reabra sessão cuja `local_…` ainda está viva em `list_sessions {"linked": true}` e não repita o pré-voo. `esperando` rearma o `Monitor` da onda gravada; `portao` roda o portão; `fechamento` segue do passo em que parou; `parado` pergunta ao usuário. O plano é relido (dá o contexto para julgar as notas), mas as ondas já verdes não rodam de novo.
1. Leia o plano inteiro (na pasta, o README e todos os arquivos de fase), o `AGENTS.md` e o hub de `docs/context/` de cada área que ele toca: é o que você vai precisar para julgar as notas.
2. Leia o plano pelas regras acima. Com achado `erro`, pare (regra 5). Com `aviso`, siga e cite o aviso na tabela das ondas.
3. `git status --short` e `git branch --show-current`:
   - Na `main`: `git switch -c feature/<slug-do-plano>` antes de abrir qualquer sessão.
   - Com arquivos já alterados antes da execução: grave a lista em `antes.txt` na pasta da execução (`docs/plans/<data>-<slug>/.execucao/` no plano em pasta, `docs/plans/.execucao/<slug>/` no arquivo único; o brief a cita). O portão e o `/commit` vão precisar separar o que é do plano do que já estava aí.
4. `mcp__ccd_session_mgmt__list_sessions` (carregue pelo `ToolSearch`): se outra sessão ocupada edita este checkout, pergunte se é para esperar. O padrão é esperar, porque ela divide os arquivos, o `target/` e o Postgres.
5. Se alguma fase tem portas, o Docker Desktop precisa estar aberto: `docker info` responde.
6. `cargo build --workspace --all-targets` uma vez, antes da primeira onda: as sessões dividem o `target/`, e compilar do zero em 4 sessões ao mesmo tempo só gera fila.
7. No plano (na pasta, o status mora no `README.md`), troque `> **Status:** aguardando aprovação` por `> **Status:** em execução`. Chamar o `/executar-plano` já é a aprovação.

## Travas

A trava é uma pasta: `mkdir` é atômico, então quem cria primeiro é o dono.

- Pegar: `mkdir <pasta da execução>/travas/<nome>` (`docs`, `cargo`, `migracao`). Se já existe, outra fase está com ela: espere e tente de novo depois de terminar o que não depende dela.
- Dono: grave `fase-<N>` em `<pasta da execução>/travas/<nome>/dono`.
- Soltar: só o dono, com `rm -rf <pasta da execução>/travas/<nome>`, logo depois da última escrita no arquivo travado (e, na trava `cargo`, depois do `cargo check` que atualiza o `Cargo.lock`).

## Brief de uma fase

O `prompt` da sessão é este brief, preenchido; não resuma o plano dentro dele:

```markdown
Você executa a **Fase <N> — <título>** do plano em `<pasta do plano>`.

Leia primeiro: `<pasta do plano>/README.md` (contexto, decisões e telas) e `<pasta do plano>/<arquivo da fase>` (os 5 passos). Depois o `AGENTS.md` e o `docs/context/` das áreas que a fase toca.

**Você é dono destes arquivos (e só deles):** <lista>
**Travas que esta fase usa:** <docs | cargo | migracao | nenhuma> — pegue com `mkdir <pasta da execução>/travas/<nome>` antes de escrever no arquivo travado, grave `fase-<N>` em `dono` e solte com `rm -rf` logo depois.
**Outras fases rodando agora:** <fase, título, arquivos de dono> — não edite os arquivos delas. Erro de compilação num arquivo delas é a outra sessão no meio da edição: filtre a saída pelos seus arquivos e siga.
**Arquivos já alterados antes da execução:** <`antes.txt` ou "nenhum"> — não são seus.

Proibido: commit, push, mudar arquivo fora da sua lista sem registrar na nota, mudar decisão do README.

Ao terminar, grave `<pasta da execução>/notas/fase-<N>.md`:

- **Feito:** o que existe agora, por arquivo.
- **Testes:** os comandos que rodaram e o resultado (`cargo test -p … <filtro>`, Clippy, fmt).
- **Fora da lista:** arquivo que precisou mudar sem ser seu, e por quê.
- **Desvios:** nome, assinatura ou decisão diferente do plano, e qual fase seguinte isso afeta.
- **Pendências:** o que não terminou.
```

Antes de mandar, leia o brief: se a fase depende de algo que o texto do plano não diz (um nome criado por uma fase anterior que ficou diferente do que o plano previa, por exemplo), acrescente uma linha **depois** do brief, com o fato e a nota de onde ele veio.

## Ondas

Para cada onda, na ordem da tabela:

1. Monte o brief de cada fase.
   - Onda com fase dona de arquivo em `app/src/`: antes de abrir as sessões, grave a linha de base da lente de interface (as receitas da categoria `interface` da skill `refatorar`, nas pastas desses arquivos) em `<pasta da execução>/interface-antes-onda-<N>.txt`. Pasta que ainda não existe tem linha de base vazia.
2. Abra as sessões da onda **numa única mensagem**, uma chamada de `mcp__ccd_session__start_session` por fase:
   - `initiation: "user_asked"` (o usuário pediu a execução), `context: "fresh"`, `use_worktree: false` (o mesmo checkout), `wake_when_done: true`;
   - `name: "fase-<N>"` e `title: "Fase <N> — <título>"`;
   - `prompt`: o brief inteiro, sem resumir;
   - `background`: o objetivo do plano, as decisões tomadas e onde esta fase entra no todo, em 3 a 6 frases;
   - sem `effort`, `model` nem `permission_mode`: a fase herda os do orquestrador.
3. Mostre a tabela da onda (fase, título, sessão linkada, arquivos de dono) , grave o estado e **espere no mesmo turno** (regra 6):
   - `<pasta da execução>/estado.md`: plano, onda atual, fases da onda com o id `local_…` de cada sessão, `passo: esperando` (os outros são `portao`, `fechamento`, `parado`) e a hora. Reescreva a cada mudança de passo ou de onda.
   - Carregue o `Monitor` pelo `ToolSearch` e arme um until-loop que sai quando todos os `<pasta da execução>/notas/fase-<N>.md` da onda existem, ou quando passam 45 min (a saída diz `timeout`).
   - Chegando o `<side-sessions-event>` antes do `Monitor`, vá ao portão e pare o `Monitor` (`TaskStop`).
   - Saída do `Monitor` por notas completas: vá ao portão no mesmo turno.
4. Saída por `timeout`: `mcp__ccd_session_mgmt__list_sessions` com `{"linked": true}` (carregue pelo `ToolSearch`). Sessão da onda **parada sem nota** é vermelho (regra 3 e passo 6 do portão). Sessão **ocupada** (ou esperando o usuário) rearma o `Monitor` por mais 45 min. Todas paradas com nota: portão.
5. Se a sessão parar para perguntar algo ao usuário, a resposta é dele, lá: o `Monitor` continua armado e o timeout cobre a demora.

## Portão (a cada onda)

Ao acordar com a onda terminada:

1. Leia `<pasta da execução>/notas/fase-<N>.md` de cada fase da onda. Fase sem nota, com pendência ou com desvio que muda uma fase seguinte conta como vermelho, e o desvio vai para você decidir com o usuário.
2. `git diff --name-only` (e `git status --short` para os novos): todo arquivo mudado tem que ser de dono de uma fase da onda, estar listado como "fora da lista" numa nota ou constar em `antes.txt`. Arquivo de ninguém é vermelho. Nenhuma trava pode ter sobrado em `travas/`.
3. Da raiz, **todo `cargo` e `docker` com `run_in_background: true`**, um por vez, na ordem `cargo fmt --all --check` → `cargo clippy --workspace --all-targets -- -D warnings` → `cargo test -p <crate>` de cada crate que a onda tocou. Dispare o próximo só quando a notificação de saída do anterior chegar; nunca `sleep`, nunca `cargo` em primeiro plano (o clippy passa de 2 min) e nunca dois ao mesmo tempo (lock do `target/`). Os testes de `server/tests/` rodam num Postgres descartável **seu**, na porta 5470 (receita do `/testar`), com o container novo a cada portão.
4. Onda com fase dona de arquivo em `app/src/`: rode de novo a lente de interface nas mesmas pastas e compare com `interface-antes-onda-<N>.txt` pela chave `arquivo · regra · trecho` (sem o número da linha, que anda com a edição). Achado novo é vermelho da fase dona do arquivo; o que já estava na linha de base não é.
5. Se tudo der verde, mostre uma linha por fase (verde, testes que rodaram) e **abra a próxima onda nesta mesma mensagem**, sem perguntar e sem esperar "continue": reescreva o `estado.md` (onda nova, `passo: esperando`) e siga o passo 1 de "Ondas". Era a última onda: vá ao "Fechamento".
6. Se der vermelho, carregue o `SendMessage` pelo `ToolSearch` e mande para a sessão dona (`to`: o id `local_…` do `start_session`) a saída crua e o que falta. Reescreva o `estado.md` e, no mesmo turno, rearme o `Monitor` na nota nova (o until-loop de "Ondas" passo 3, esperando a nota que a sessão regrava, com os 45 min de `timeout`), sem depender do aviso. Ao sair, rode o portão de novo. Se o mesmo portão ficar vermelho de novo, pare: marque no plano (ou no README) `> **Status:** parado na fase <N>` e relate o que passou, o que falhou (com a saída) e o que não começou.

## Fechamento

Depois da última onda verde:

1. Rode o portão final da raiz, com `run_in_background: true`, um comando por vez e sem `sleep` (como no passo 3 do portão): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (com o `DATABASE_URL` de um Postgres descartável novo, para a integração entrar) e `cargo machete` se estiver instalado. Se der vermelho, volte à regra 3 com a fase dona do arquivo.
2. Abra a sessão do contexto e espere que ela termine: `start_session` com `name: "contexto"`, `use_worktree: false`, `wake_when_done: true`, `effort: "high"` e `prompt`: `/atualizar-contexto <resumo do que o plano entregou, com os caminhos das notas>`. O `effort` não sobe acima do seu: se você está abaixo de high, tire o campo e diga isso em uma linha. Peça no prompt: "ao terminar, grave `<pasta da execução>/notas/contexto.md` com o que mudou". Grave `passo: fechamento` no `estado.md` e arme o `Monitor` até `notas/contexto.md` existir (timeout de 45 min e fallback por `list_sessions`, como nas fases).
3. Ao acordar (nota ou aviso), confira no `git diff --name-only` que ela só mexeu em `docs/context/` e no `AGENTS.md`.
4. Abra a sessão do commit: `start_session` com `name: "commit"`, `use_worktree: false`, `wake_when_done: true`, `effort: "low"` e `prompt`: `/commit <uma frase do que o plano entregou>` mais "ao terminar, grave `<pasta da execução>/notas/commit.md` com os commits feitos". Arme o `Monitor` até `notas/commit.md` existir (mesmas regras). Se houver `antes.txt`, acrescente: "estes arquivos já estavam alterados antes da execução e não são deste plano: não os inclua sem perguntar", com a lista.
5. Ao acordar: `git log --oneline -<n>` mostra os commits. No plano (ou no README), `> **Status:** executado`. Rode `rm -rf <pasta da execução>/travas` e `docker rm -f` nos containers `daidalos-exec-*` e no seu.
6. Relatório final: as sessões linkadas (`[título](#local_<id>)`), os commits, o que ficou de fora e os avisos da leitura que viraram realidade. Ofereça arquivar as sessões (só com o sim do usuário).

## Armadilhas

- **O `target/` é um só.** Sessões paralelas compilando ao mesmo tempo ficam em `Blocking waiting for file lock on build directory`: é fila, não erro. O `cargo build` do pré-voo deixa a fila curta; não dê `cargo clean` no meio da execução.
- **Worktree nasce da `main`, não da branch**, e compila o workspace inteiro do zero num `target/` próprio. Por isso as fases dividem o checkout e não usam `use_worktree: true`.
- **Clippy vermelho em arquivo de outra fase** no meio da onda é a outra sessão no meio da edição. O brief manda filtrar; no portão, com a onda parada, o vermelho é real.
- **`Cargo.lock` muda sozinho.** Qualquer `cargo` que resolve dependência nova reescreve o lock; por isso dependência nova é trava `cargo`, e a fase que adiciona crate roda o `cargo check` antes de soltar a trava.
- **Migração tem ordem.** Duas fases criando migração na mesma onda geram timestamps que dependem de quem rodou primeiro; a trava `migracao` serializa e o `#[sqlx::test]` aplica na ordem do nome.
- **Vermelho falso por carga:** 4 sessões rodando testes mais o `dx serve` do usuário deixam o portão lento e os testes de tempo frágeis. O portão roda com as sessões paradas.
- **Plano antigo sai serial:** fases sem `**Arquivos:**` com caminho inteiro rodam uma por onda. Para ganhar paralelismo, acrescente `**Depende de:**` e `**Arquivos:**` às fases antes de executar e releia o plano.
- **O `.execucao/` mora dentro da pasta do plano** (`docs/plans/<data>-<slug>/.execucao/`), e não em `docs/plans/.execucao/<slug>/` como no arquivo único. Notas, travas e `antes.txt` seguem a pasta da execução do brief; não monte o caminho à mão.
- **O `<side-sessions-event>` não é confiável.** Ele fica retido depois de vários avisos seguidos sem mensagem do usuário, depois de turno parado ou falho e quando o usuário mexe numa sessão da onda: por isso nunca é o único mecanismo de espera; o `Monitor` nas notas é.
- **`cargo` em primeiro plano estoura o limite de 2 min** do comando e o turno morre sem saída. Clippy e testes do workspace vão sempre com `run_in_background: true`, e a saída chega pela notificação, não por `sleep`.
