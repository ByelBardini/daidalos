---
description: Atualiza os arquivos de docs/context com o que foi entregue na fase atual e sincroniza o AGENTS.md (tabela de áreas, stack, layout); usado como último passo de cada fase do /planejamento ou quando o usuário pedir para atualizar o contexto.
argument-hint: [opcional: resumo do que foi feito na fase]
allowed-tools: Read, Grep, Glob, Write, Edit, Bash(ls:*), Bash(find:*), Bash(mkdir:*), Bash(wc:*), Bash(git diff:*), Bash(git log:*), Bash(git status:*)
---

# /atualizar-contexto — Registrar o que a fase entregou em docs/context

Os arquivos de `docs/context/` existem para que um agente de IA planeje e codifique **sem precisar explorar a codebase inteira**. Eles são a memória do projeto: enxutos, diretos, e sempre atualizados ao fim de cada fase. O `docs/spec.md` é o plano do produto (o que se quer construir); o `docs/context/` é o retrato do que **existe**.

## Regras invioláveis

1. **Este comando só escreve em `docs/context/` e no `AGENTS.md`.** Nenhum código, teste ou config é alterado aqui.
2. **Registre o que EXISTE, não o que foi feito.** Os arquivos descrevem o estado atual do projeto, nunca histórico ("adicionamos X na fase 2" é proibido; "existe X em `<caminho>`" é o formato).
3. **Enxuto é requisito, não estilo.** Cada linha custa contexto do agente que vai ler. Se a informação é derivável em segundos abrindo o próprio arquivo de código, ela não entra.
4. **Confirme no código antes de escrever.** Nada entra no contexto sem você ter verificado (Read/Grep) que existe de fato e onde está.
5. **Teto de 200 linhas e 25 KB por arquivo.** Nenhum arquivo de `docs/context/` sai desta execução acima disso. Estourou, divide na subpasta da área e registra no índice do hub — arquivo gordo obriga o próximo agente a carregar o domínio inteiro para mexer numa tela.
6. **Plano não se cita.** `docs/plans/` é temporário e fica fora do git. Nenhum arquivo de contexto leva link, caminho ou nome de plano, "Plano de origem", número de fase de plano, "o plano previa" ou "desvio do plano". O que valer de um plano entra como regra do que existe, com o porquê.

## Nome dos arquivos (as skills dependem disto)

O `/refatorar`, o `/testar` e o `/desenvolver-server` montam o `leia antes:` pelo caminho do alvo, sem tabela de apelidos:

- **Hub de crate** = nome da pasta do crate: `docs/context/core.md`, `api.md`, `app.md`, `server.md`.
- **Área** = nome da pasta ou do módulo dela no código, em inglês como o código (`server/src/modules/maps` → `docs/context/maps.md`; `app/src/editor` → `editor.md`; `crates/core/src/render` → `render.md`). Área grande vira hub com subpasta (`editor.md` + `editor/`), e um assunto de um crate pode morar em `docs/context/<crate>/<área>.md`.
- O **conteúdo** é em pt-BR. Nome fora dessa regra faz a skill não achar o doc e o agente abrir fonte sem contexto.

## O que entra nos arquivos

- **Funções, tipos e utilitários existentes** — nome, caminho, uma linha sobre o que faz (para não reimplementar). No `crates/core` e no `crates/api`, isto é o mais valioso: é o que o app e o servidor deveriam reusar.
- **Componentes/módulos existentes** — o que são e onde estão.
- **Contrato** — endpoints (método, rota, tipo de entrada e saída, quem pode), tabelas, campos do `MapDocument` e do pacote `.daidalos`, a `schema_version` atual.
- **Regras de negócio** — decisões de produto que o código sozinho não explica.
- **Regras de arquitetura** — padrões que todo código novo deve seguir (onde vai cada coisa, convenções do projeto).
- **Armadilhas** — pegadinhas que quebram silenciosamente ou de forma não óbvia (exceção à regra 3: armadilha vale a pena documentar mesmo que seja derivável do código, porque quem cai nela não sabia que precisava olhar).

## O que NÃO entra

- Histórico de mudanças, datas, nomes de fases ou de branches.
- O que é óbvio lendo o próprio arquivo (assinaturas completas, corpo de função).
- Documentação de bibliotecas de terceiros.
- Planos, nem por referência (regra 6), e trabalho futuro (mora no `docs/spec.md`).

## Passo a passo

### 1. Levantar o que foi feito na fase

Se o usuário passou um resumo em "Entrada" abaixo, parta dele. Senão, descubra pelo estado do repositório:

```bash
git status
git diff main --stat
git log main..HEAD --oneline
```

Se estiver na `main` (diff vazio), use os commits recentes (`git log --oneline -10`) e o que aconteceu nesta conversa como fonte.

Considere apenas o **delta desde a última atualização de `docs/context/`**: o que já está documentado lá não precisa ser re-levantado, só conferido no passo 3.

Liste concretamente: arquivos criados/alterados, funções, tipos e módulos novos, decisões tomadas.

### 2. Mapear os arquivos de contexto existentes

Leia o **índice** de cada área (`docs/context/<area>.md`) e abra só os sub-arquivos que a fase tocou — área grande é hub + subpasta, e carregar a pasta inteira desperdiça o contexto que estes arquivos existem para poupar. Para cada item do passo 1, decida:

- **Encaixa em um arquivo existente** → atualiza aquele arquivo (o sub-arquivo do assunto, não o hub).
- **Não encaixa em nenhum** → cria um arquivo novo, nomeado pela regra de "Nome dos arquivos" acima, nunca pelo nome da fase ou da feature pontual.

Um domínio = um hub. Crie **hub novo** apenas quando o domínio tem stack ou responsabilidade próprias (um crate, um módulo do server, uma área do app) — uma feature dentro de um domínio existente entra no arquivo daquele domínio.

**Teto por arquivo: 200 linhas e 25 KB.** Estourou, divide: o assunto vira `docs/context/<area>/<assunto>.md`, o hub fica com a intro, o que vale para a área inteira e a **tabela de índice** apontando para os filhos. Linha é métrica enganosa aqui — um parágrafo denso pesa 3 KB sozinho, então confira os dois números (`wc -lc`).

### 3. Atualizar (não só acrescentar)

Ao editar um arquivo existente:

- Se algo documentado mudou ou foi removido no código, **corrija ou apague a entrada** — contexto desatualizado é pior que contexto ausente.
- Não duplique: se a função já está listada, atualize a linha dela.
- Achou citação a plano no arquivo, apague (regra 6); se ela carregava uma regra, fica só a regra.
- Mantenha o formato do arquivo (template abaixo).

### 4. Sincronizar o `AGENTS.md`

O `AGENTS.md` é o índice que aponta para `docs/context/` — desatualizado, ele esconde contexto que existe. Depois de mexer nos arquivos de contexto, confira:

- **Tabela de áreas**: uma linha por **hub** (não por sub-arquivo — quem lista os filhos é o índice do hub). Criou hub → adiciona linha; renomeou/removeu → corrige/apaga; a descrição ainda bate com o conteúdo. A descrição é **uma linha curta**: o detalhe mora no arquivo, e repeti-lo aqui custa contexto em toda sessão.
- **Stack, layout, grafo de crates e comandos**: se a fase mudou o que essas seções descrevem (dependência nova relevante, pasta nova, comando novo), atualize-as também. Enquanto o `AGENTS.md` disser que o workspace é só alvo, troque o aviso de "Estado do repositório" assim que a primeira pasta existir.

### 5. Conferir e reportar

Releia cada arquivo tocado perguntando: "um agente que só leu isto consegue codificar nesse domínio sem explorar a codebase?" Corte o que não ajuda nessa pergunta. Em área com subpasta, some a pergunta do hub: "quem só leu o índice sabe qual filho abrir?"

Confira o teto antes de reportar — tem de sair vazio:

```bash
find docs/context -name '*.md' | while read f; do
  l=$(wc -l < "$f"); c=$(wc -c < "$f")
  [ "$l" -gt 200 ] || [ "$c" -gt 25600 ] && echo "ESTOUROU: $f ($l linhas, $c bytes)"
done
```

Confira também que nenhum plano foi citado — tem de sair vazio:

```bash
grep -rnE 'docs/plans|plans/20[0-9]{2}|[Pp]lanos? de origem|plano (previa|dizia|chamava)|[Dd]esvio do plano' docs/context
```

Termine mostrando ao usuário: quais arquivos foram criados/atualizados e um resumo de uma linha por arquivo do que mudou.

## Template de arquivo de contexto

```markdown
# <Domínio> (ex.: Mapas)

<1–2 frases: o que este domínio cobre e onde vive no repositório.>

## Estrutura

- `<caminho>` — <o que fica aqui>

## Contrato

- `<MÉTODO /rota>` — <tipo de entrada e de saída em crates/api, quem pode, status de erro>

## Funções e utilitários

- `<nome>` (`<caminho>`) — <o que faz, em uma linha>

## Componentes/Módulos

- `<nome>` (`<caminho>`) — <o que é>

## Regras de negócio

- <regra, direta ao ponto>

## Regras de arquitetura

- <padrão que código novo deve seguir>

## Armadilhas

- <pegadinha real e como evitar>
```

Seções vazias são removidas, não deixadas em branco.

## Template de hub (área com subpasta)

Quando a área passa do teto, o `docs/context/<area>.md` deixa de ser o conteúdo e vira o índice. Ele **mantém o nome do arquivo** — é o que faz os links cruzados de outras áreas continuarem resolvendo e o `leia antes:` das skills seguir achando o doc.

```markdown
# <Domínio>

<a mesma 1–2 frases de sempre: o que cobre e onde vive.>

> **Detalhe por assunto em [`<area>/`](<area>/) — abra só o arquivo da tarefa.** Este hub guarda <o que ficou aqui>.

| Assunto                       | Arquivo                               |
| ----------------------------- | ------------------------------------- |
| <do que trata, em meia linha> | [`<assunto>.md`](<area>/<assunto>.md) |

<as seções cross-cutting que valem para a área inteira>
```

Ao dividir:

- **Corte por assunto, não por tamanho.** Um filho é o que um agente abriria para uma tarefa: uma tela, um módulo, uma ferramenta do editor. Cortar no meio de uma seção para bater o número gera dois arquivos que só servem juntos.
- **É recorte, não reescrita.** Nada de reescrever a prosa ao mover — a única linha nova é a do índice.
- **Armadilhas viram `<area>/armadilhas.md`**, mesmo pequeno: destino previsível vale mais que economizar arquivo. Passou do teto, quebra por tema (`armadilhas-do-viewport.md`, `armadilhas-de-testes.md`).
- **Link de filho para outra área leva `../`** (`](../maps.md)`). Confira que todo link resolve antes de reportar.
- Link que cita seção pelo nome aponta direto para o filho, não para o hub.

## Entrada

$ARGUMENTS
