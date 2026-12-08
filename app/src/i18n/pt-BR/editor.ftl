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

## Salvamento (barra de título, aviso no topo do viewport e saída)

editor-save-saved = Salvo
editor-save-saving = Salvando…
editor-save-failed = Não salvo
editor-save-stopped = Salvamento parado
editor-save-server = Não foi possível salvar: o servidor não respondeu. Tentamos de novo em { $seconds } s; não feche o app até salvar.
editor-save-offline = Sem conexão com o servidor. As mudanças seguem só neste app aberto até a conexão voltar; não feche o app.
editor-save-too-large = O mapa passou do limite de 8 MB do servidor. Desfaça as últimas mudanças para salvar de novo.
editor-save-conflict = Este mapa mudou em outro computador. O salvamento parou para não apagar o que foi feito lá; recarregue para continuar (as mudanças daqui se perdem).
editor-save-gone = Este mapa não está mais aqui. Ele foi apagado ou movido para a lixeira em outro lugar.
editor-save-retry = Tentar agora
editor-save-reload = Recarregar o mapa
editor-save-stopped-hint = Edição parada: recarregue o mapa para continuar.
editor-leave-title = Sair sem salvar?
editor-leave-text = As últimas mudanças em “{ $name }” não chegaram ao servidor. Se sair agora, elas se perdem.
editor-leave-stay = Ficar no mapa
editor-leave-confirm = Sair sem salvar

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
editor-tool-select-hint = Clique numa forma para selecionar · arraste para selecionar em caixa
editor-tool-hand = Mão
editor-tool-hand-hint = Arraste para mover a vista
editor-tool-rectangle = Retângulo
editor-tool-rectangle-hint = Arraste para traçar o retângulo · Shift faz um quadrado · Alt inverte o snap
editor-tool-ellipse = Elipse
editor-tool-ellipse-hint = Arraste para traçar a elipse · Shift faz um círculo · Alt inverte o snap
editor-tool-polygon = Polígono
editor-tool-polygon-hint = Clique ponto a ponto · clique no primeiro ponto, dê duplo clique ou Enter para fechar · Backspace tira o último ponto · Esc desiste
editor-tool-wall = Parede
editor-tool-wall-hint = Clique para pôr pontos · duplo clique ou Enter termina · clique no primeiro ponto fecha · Backspace tira o último ponto · Esc desiste
editor-tool-opening = Porta/Janela
editor-tool-opening-hint = Passe o mouse sobre uma parede para encaixar · clique para colocar · arraste para escolher a largura

## Camada ativa que recusa desenho e seleção (dica do rodapé)

editor-layer-blocked-none = Crie uma camada para desenhar.
editor-layer-blocked-locked = A camada “{ $name }” está travada: destrave para desenhar ou selecionar.
editor-layer-blocked-hidden = A camada “{ $name }” está oculta: mostre para desenhar ou selecionar.
editor-layer-blocked-walls-only = Paredes só vão numa camada de paredes. Escolha a camada Paredes ou crie uma com o +.
editor-layer-blocked-floor-only = Formas só vão numa camada de chão. Escolha uma camada de chão ou crie uma com o +.

## Painel Camadas

editor-panel-layers = Camadas
editor-layers-new = Nova camada
editor-layers-new-base = Camada
editor-layers-new-base-walls = Paredes
editor-layers-new-base-objects = Objetos
editor-layers-new-menu = Tipo da nova camada
editor-layers-new-floor = Camada de chão
editor-layers-new-walls = Camada de paredes
editor-layers-new-objects = Camada de objetos
editor-layers-kind-floor = Chão
editor-layers-kind-walls = Paredes
editor-layers-kind-objects = Objetos
editor-layers-delete = Apagar a camada “{ $name }”
editor-layers-delete-none = Apagar a camada
editor-layers-list = Camadas, de cima para baixo
editor-layers-grip = Arraste para reordenar
editor-layers-name = Nome da camada
editor-layers-hide = Ocultar “{ $name }”
editor-layers-show = Mostrar “{ $name }”
editor-layers-lock = Travar “{ $name }”
editor-layers-unlock = Destravar “{ $name }”
editor-layers-opacity = Opacidade
editor-layers-opacity-of = Opacidade da camada “{ $name }”
editor-layers-opacity-value = { $percent } %
editor-layers-empty = Nenhuma camada.
editor-layers-empty-detail = Crie uma camada para desenhar.

## Barra de estilo (próxima forma e seleção)

editor-style-bar = Estilo da forma
editor-shape-fill = Preenchimento
editor-shape-stroke = Contorno
editor-shape-fill-color = Cor do preenchimento: { $hex }
editor-shape-stroke-color = Cor do contorno: { $hex }
editor-shape-color-mixed = várias
editor-shape-fill-picker = Cor do preenchimento
editor-shape-stroke-picker = Cor do contorno
editor-shape-stroke-width = Espessura do contorno
editor-stroke-thin = Fina
editor-stroke-medium = Média
editor-stroke-thick = Grossa
editor-stroke-heavy = Muito grossa

## Barra da parede (próxima parede)

editor-wall-bar = Estilo da parede
editor-wall-next = Próxima parede
editor-wall-thickness = Espessura
editor-wall-thickness-group = Espessura da parede
editor-wall-color-label = Cor
editor-wall-color = Cor da parede: { $hex }
editor-wall-texture = Textura da parede: { $name }
editor-wall-picker = Cor da parede

## Barra e prévia da porta e da janela

editor-opening-bar = Abertura
editor-opening-next = Próxima abertura
editor-opening-kind = Tipo da abertura
editor-opening-door = Porta
editor-opening-window = Janela
editor-opening-width = { $cells ->
    [1] 1 célula
   *[other] { $cells } células
}
editor-opening-hint-none-door = Passe o mouse sobre uma parede para encaixar a porta.
editor-opening-hint-none-window = Passe o mouse sobre uma parede para encaixar a janela.
editor-opening-hint-door = Clique para colocar a porta · clique e arraste para escolher a largura
editor-opening-hint-window = Clique para colocar a janela · clique e arraste para escolher a largura
editor-opening-hint-dragging = Solte para colocar · de 0,5 a 4 células, de meia em meia · Esc desiste

## Seletor de cor

editor-color-square = Saturação e brilho
editor-color-hue = Matiz
editor-color-hex = Cor em hexadecimal
editor-shape-hex-invalid = Use #rrggbb, como #8a8273.
editor-color-stone = Pedra
editor-color-dark-stone = Pedra escura
editor-color-wood = Madeira
editor-color-earth = Terra
editor-color-grass = Grama
editor-color-water = Água
editor-color-sand = Areia
editor-color-brick = Tijolo

## Seleção (ferramenta Selecionar)

editor-selection-count = { $count ->
    [one] 1 forma selecionada
   *[other] { $count } formas selecionadas
}
editor-selection-hint = Arraste uma alça para redimensionar · Shift soma à seleção · Del apaga

editor-wall-selection-count = { $count ->
    [one] 1 parede selecionada
   *[other] { $count } paredes selecionadas
}
editor-wall-selection-hint = Arraste um ponto para mover · duplo clique no segmento divide · Del apaga o ponto ou a parede
editor-opening-selection-count = { $count ->
    [one] 1 abertura selecionada
   *[other] { $count } aberturas selecionadas
}
editor-opening-selection-hint = Arraste uma ponta para mudar a largura · arraste o meio para deslizar · Del apaga
editor-vertex-does-not-fit = Esse ponto não vai até lá: { $kind ->
    [window] a janela
   *[door] a porta
} precisa de { $needed } { $needed ->
    [1] célula
   *[other] células
} no segmento e ficaria com { $length }.
editor-vertex-crosses = Não dá para dividir aí: { $kind ->
    [window] a janela
   *[door] a porta
} atravessa esse ponto.
editor-vertex-holds = Esse ponto não sai: { $kind ->
    [window] a janela
   *[door] a porta
} ficaria sem segmento.
editor-vertex-too-few = A parede precisa de { $needed } pontos; para apagá-la, use Del na parede.
editor-vertex-invalid = Esse ponto não vai até lá: a parede ficaria inválida.

## Viewport e rodapé

editor-viewport = Viewport do mapa
editor-cursor-cell = x { $x } · y { $y }
editor-snap = snap
editor-snap-on = Snap ligado
editor-snap-off = Snap desligado
editor-zoom-out = Afastar (Ctrl+−)
editor-zoom-in = Aproximar (Ctrl+=)
editor-fit-all = Enquadrar tudo (Shift+1)
editor-go-to-origin = Ir para a origem (Shift+0)
editor-zoom-percent = { $value } %
editor-frame-rate = { $fps } fps · { NUMBER($frame-ms, minimumFractionDigits: 1, maximumFractionDigits: 1) } ms
editor-frame-rate-waiting = — fps
editor-stress-scene-hint = Cena de carga: arraste com o botão do meio e use a roda para medir

texture-pedra-lisa = Pedra lisa
texture-pedra-musgosa = Pedra musgosa
texture-laje-escura = Laje escura
texture-tabua-de-carvalho = Tábua de carvalho
texture-terra-batida = Terra batida
texture-grama-curta = Grama curta
texture-areia-fina = Areia fina
texture-agua-rasa = Água rasa
texture-tijolo-velho = Tijolo velho
texture-cascalho = Cascalho

## Aba Textura do seletor de pintura

editor-paint-tabs = Tipo de pintura
editor-paint-tab-color = Cor
editor-paint-tab-texture = Textura
editor-shape-fill-texture = Textura do preenchimento: { $name }
editor-shape-stroke-texture = Textura do contorno: { $name }
texture-pack-title = Pacote inicial
texture-pack-grid = Texturas do pacote
texture-uploads-title = Suas texturas
texture-uploads-grid = Texturas importadas
texture-uploads-empty = Nenhuma textura importada. Aceita PNG, WebP e JPG até 4 MB.
texture-upload-unnamed = Textura importada
texture-import = Importar textura…
texture-importing = Importando…
texture-scale-label = Escala
texture-scale-one = 1 célula
texture-scale-many = { $cells } células
texture-missing = A textura “{ $name }” não está neste computador. A forma usa a cor média até você importar o arquivo de novo.
texture-error-too-large = A imagem tem { $width } × { $height } px; use até { $max } × { $max } px.
texture-error-too-heavy = O arquivo tem { $size } MB; use até 4 MB.
texture-error-format = Use um arquivo PNG, WebP ou JPG.
texture-error-decode = Não foi possível ler a imagem. Tente outro arquivo.
texture-error-read = Não foi possível ler o arquivo escolhido.
texture-error-store = Não foi possível guardar a textura neste computador.
