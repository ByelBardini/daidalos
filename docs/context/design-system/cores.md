# Cores

Hub: [`../design-system.md`](../design-system.md).

Paleta da família Lorkarium (tinta, pergaminho, ouro, brasa, musgo), mais os papéis próprios do editor. Tema único, escuro (`color-scheme: dark`). Nenhuma cor fica escrita direto num componente: tudo passa por uma variável.

## Tokens

Bloco-fonte do `:root` de `app/assets/theme.css`:

```css
:root {
  color-scheme: dark;

  /* Superfícies, da mais funda à mais clara: elevação é tom, nunca sombra */
  --color-panel: #0c0e11;            /* moldura do editor, trilho, área fora do mapa */
  --color-background: #101216;       /* fundo das telas */
  --color-card: #15181d;             /* superfície elevada, campo, diálogo */
  --color-muted: #1b1f25;            /* hover, item interativo, ferramenta sob o cursor */

  /* Texto */
  --color-foreground: #eae5da;       /* texto principal, assinatura */
  --color-label: #d5d0c4;            /* rótulo de campo */
  --color-muted-foreground: #a9a497; /* texto secundário, "Salvo" */
  --color-placeholder: #8a8f99;

  /* Acento único */
  --color-primary: #c5a46d;          /* ação principal, foco, ativo, seleção */
  --color-primary-hover: #d4b57e;
  --color-primary-foreground: #15130f;

  /* Linhas */
  --color-input: #303640;            /* borda de campo */
  --color-border: #23272e;           /* borda de seção, painel */
  --color-divider: #262b33;          /* fio entre linhas de lista */

  /* Erro */
  --color-destructive: #b5654f;      /* borda e decoração de erro */
  --color-destructive-text: #d0806a; /* texto de erro */

  /* Próprios do editor: musgo = auxiliar, nunca exportado */
  --color-guide: #8fb39a;            /* snap, guias, cotas, borda da área de exportação */
  --color-note: #a9d1b4;             /* notas do mestre */
  --color-note-ink: #15120d;         /* contorno, ícone e selo do pino de nota */
  --color-note-number: #f1eadb;      /* número do pino, sobre o selo */
  --color-selection: var(--color-primary);
  --color-map-paper: #d9cfb8;        /* papel claro sob a miniatura de um objeto */

  --radius: 4px;
}
```

## Papéis

| Papel | Token | Regra |
| ----- | ----- | ----- |
| Moldura do editor (barra de título, ferramentas, painéis) | `panel` | recua: o mapa é o que acende |
| Fundo de tela (biblioteca, configurações) | `background` | |
| Campo, diálogo, menu, popover | `card` | elevação por tom, sem sombra |
| Hover, ferramenta sob o cursor | `muted` | |
| Ação principal da tela (Exportar, Entrar, Criar mapa) | `primary` + `primary-foreground` | uma por tela |
| Ferramenta ativa, camada ativa | `primary` | ícone e nome em ouro + traço de 2 px (ver `interface.md`) |
| Seleção no viewport | `selection` | contorno tracejado + alças quadradas: forma além da cor |
| Snap, guias, cotas, área de exportação | `guide` | tudo que é ajuda de desenho |
| Nota do mestre | `note` | marcador + texto; a camada Notes nunca exporta (spec §4) |
| Erro (salvar, upload, validação) | `destructive` / `destructive-text` | sempre com texto que explica |

## Salvamento (spec §5)

| Estado | Cor | Texto |
| ------ | --- | ----- |
| Salvo | `muted-foreground` | "Salvo" — o estado normal não chama atenção |
| Salvando | `muted-foreground` | "Salvando…" |
| Erro ao salvar | `destructive-text` + ícone de alerta | "Não foi possível salvar" + o motivo |
| Conflito de versão (`409`) | `primary` | aviso com as duas saídas, nunca sobrescreve em silêncio |

## Contraste medido (WCAG)

| Cor | sobre `background` | sobre `card` | sobre `panel` |
| --- | ---: | ---: | ---: |
| `foreground` | 14,9 | 14,2 | 15,4 |
| `label` | 12,2 | 11,6 | 12,6 |
| `muted-foreground` | 7,5 | 7,2 | 7,8 |
| `placeholder` | 5,8 | 5,5 | 6,0 |
| `primary` | 7,9 | 7,5 | 8,2 |
| `guide` | 8,1 | 7,7 | 8,4 |
| `note` | 11,1 | 10,6 | 11,5 |
| `destructive-text` | 6,2 | 5,9 | 6,4 |
| `destructive` | 4,4 | 4,2 | 4,5 |

- `primary-foreground` sobre `primary`: 7,9.
- `destructive` não passa 4,5 para texto: só borda e ícone. Texto de erro usa `destructive-text`.
- `primary` e `guide` têm a mesma luminosidade e diferem só no matiz: no viewport, seleção (tracejado + alças) e snap (cruz) se distinguem pela **forma**, nunca só pela cor.

## Proporção

Numa tela típica do editor: superfícies ~80 %, texto ~15 %, ouro ~4 %, musgo e erro ~1 %. Se o ouro passa disso, algo virou decoração.
