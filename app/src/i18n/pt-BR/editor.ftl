## Moldura do editor: textos exatos das telas aprovadas
## (docs/plans/2026-12-01-base-do-repositorio/telas/index.html).
## Número passa pelo formatador pt-BR do bundle (app/src/i18n/number.rs).

app-name = Daidalos

## Barra de título

editor-breadcrumb-library = Biblioteca
editor-untitled-map = Mapa sem nome
editor-undo = Desfazer (Ctrl+Z)
editor-redo = Refazer (Ctrl+Y)
editor-sign-out = Sair da conta { $username }
editor-crumb-opening = Abrindo…
editor-crumb-not-found = Mapa não encontrado
editor-crumb-unavailable = Mapa indisponível

## Abrir o mapa (/maps/:id)

editor-map-opening = Abrindo o mapa…
editor-map-not-found-title = Este mapa não está mais aqui
editor-map-not-found-text = Ele foi apagado ou movido para a lixeira.
editor-back-to-library = Voltar à biblioteca
editor-map-offline = Sem conexão com o servidor. Confira sua internet e tente de novo.
editor-map-unexpected = Algo deu errado do nosso lado. Tente de novo em instantes.
editor-map-retry = Tentar de novo

## Barra de ferramentas: nome, dica do rodapé e o rótulo acessível com o atalho

editor-tools = Ferramentas
editor-tool-with-shortcut = { $name } ({ $shortcut })
editor-tool-select = Selecionar
editor-tool-select-hint = Clique para selecionar; arraste para selecionar em caixa
editor-tool-paint-cell = Pintar célula
editor-tool-paint-cell-hint = Clique ou arraste para pintar células
editor-tool-texture-brush = Pincel de textura
editor-tool-texture-brush-hint = Arraste para pintar um traço livre
editor-tool-fill = Preenchimento
editor-tool-fill-hint = Clique ponto a ponto; feche no primeiro ponto para preencher
editor-tool-eraser = Borracha
editor-tool-eraser-hint = Apaga célula, traço ou área da camada ativa
editor-tool-wall = Parede
editor-tool-wall-hint = Clique ponto a ponto; duplo clique encerra a parede
editor-tool-door = Porta ou janela
editor-tool-door-hint = Passe sobre uma parede e clique para abrir o vão
editor-tool-object = Objeto
editor-tool-object-hint = Escolha na biblioteca e clique para posicionar
editor-tool-scatter = Dispersão
editor-tool-scatter-hint = Arraste para espalhar objetos do conjunto
editor-tool-note = Nota do mestre
editor-tool-note-hint = Clique para anotar; notas nunca saem na imagem

## Painel Camadas

editor-panel-layers = Camadas
editor-layers-new = Nova camada (na fase 1)
editor-layers-empty = Nenhuma camada ainda.
editor-layers-empty-detail = Criar camadas chega com o documento do mapa.

## Painel Grid (só leitura nesta base)

editor-panel-grid = Grid
editor-grid-visible = Grid visível
editor-grid-on = Ligado
editor-grid-off = Desligado
editor-grid-color = Cor
editor-grid-opacity = Opacidade
editor-grid-opacity-value = { $percent } %
editor-grid-thickness = Espessura
editor-grid-thickness-value = { NUMBER($cells, minimumFractionDigits: 2, maximumFractionDigits: 2) } célula
editor-grid-style = Estilo
editor-grid-style-line = Linha
editor-grid-style-dotted = Pontilhado
editor-grid-read-only = Valores padrão do grid. A edição chega com o documento do mapa.

## Viewport e rodapé

editor-viewport = Viewport do mapa
editor-cursor-cell = x { $x } · y { $y }
editor-snap-on = snap ligado
editor-zoom-percent = { $value } %
editor-frame-rate = { $fps } fps · { NUMBER($frame-ms, minimumFractionDigits: 1, maximumFractionDigits: 1) } ms
editor-frame-rate-waiting = — fps
editor-stress-scene-hint = Cena de carga: arraste com o botão do meio e use a roda para medir
