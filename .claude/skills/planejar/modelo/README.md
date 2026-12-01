# Plano: duplicar camada

> **Status:** aguardando aprovação
> **Data:** 2026-12-01
> **Pedido original:** um botão no painel de camadas que duplica a camada selecionada, com tudo o que ela tem.
> **Na spec:** §5 (camadas livres), fase 1 do §10

## Contexto

Reformulação do pedido em 2–3 frases (o quê, para quem, qual problema) e o que a pesquisa mostrou: como os editores de referência resolvem, trade-offs, boa prática de hoje, com o link de cada fonte.

## Decisões tomadas

| Pergunta            | Escolha                                | Por quê                                                                  |
| ------------------- | -------------------------------------- | ------------------------------------------------------------------------ |
| Onde entra a cópia  | Logo acima da original                 | É onde os editores de referência põem, e o usuário já está olhando ali   |
| Nome da cópia       | "<nome> (cópia)", "<nome> (cópia 2)"…  | Nome repetido deixa o painel ambíguo                                      |
| Desfazer            | Um passo de undo desfaz a duplicação   | Duplicar é uma ação só para quem clicou                                   |

## O que já existe e será reaproveitado

- `crates/core/src/commands/` — a pilha de undo/redo e o comando de criar camada

## O que será criado do zero

- O comando de duplicar camada — nenhum comando copia o conteúdo de uma camada hoje

## Telas

Artifact: https://claude.ai/code/artifact/<slug> · slug `<slug>`

- `#painel-camadas` — o painel com o botão "Duplicar" ao lado de cada camada. Reação: aprovada.
- `#painel-camadas-travada` — camada travada: o botão continua ativo (duplicar não altera a original). Reação: aprovada.

## Fases

- [Fase 1 — Comando de duplicar camada](fase-01-core-exemplo.md)
- [Fase 2 — Botão no painel de camadas](fase-02-app-exemplo.md)

## Fora do escopo

- Duplicar várias camadas de uma vez — volta se o uso pedir.
