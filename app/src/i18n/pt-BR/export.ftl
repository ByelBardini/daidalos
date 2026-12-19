# Exportação do mapa em imagem (editor/frame/export_dialog/)
export-title = Exportar mapa
export-format = Formato
export-format-png = PNG
export-format-jpg = JPG
export-format-webp = WebP
export-quality = Qualidade
export-lossless = Sem perdas
export-pixels = Pixels por célula
export-pixels-other = outro
export-pixels-other-label = Outro valor de pixels por célula
export-pixels-refused = Pixels por célula vai de 10 a 400.
export-area = Área
export-area-content = Todo o conteúdo
export-area-marked = Área marcada
export-area-mark = Marcar área
export-area-adjust = Ajustar área
export-area-remove = Remover área
export-layers = Camadas
export-in-image = Na imagem
export-grid = Grid
export-lighting = Escuridão e luzes
export-size = { $columns } × { $rows } células · { $width } × { $height } px
export-size-legend = { $columns } × { $rows } células · { $width } × { $height } px, com a legenda
export-master = Imagem do mestre
export-master-hint = { $count ->
    [1] Sai com o pino numerado e o texto da nota numa legenda. Não mande este arquivo para os jogadores.
   *[other] Sai com os pinos numerados e o texto das { $count } notas numa legenda. Não mande este arquivo para os jogadores.
}
# Nome sugerido no "Salvar como" da imagem do mestre.
export-master-file = { $map } (mestre)
export-large = A imagem terá { $side } px de lado e vai usar cerca de { $gigabytes } GB de memória. Reduza os pixels por célula ou exporte só a área marcada.
export-over-webp = O WebP vai até { $side } px de lado. Use PNG ou JPG, ou reduza os pixels por célula.
export-over-jpg = O JPG vai até { $side } px de lado. Use PNG, ou reduza os pixels por célula.
export-empty = Não há nada para exportar. Escolha uma camada com desenho.
export-no-marked-area = Marque uma área no mapa para exportar só ela.
export-too-large = O desenho ocupa { $columns } × { $rows } células, e a imagem vai até 1.000 de lado. Marque uma área no mapa.
export-out-of-range = Há desenho longe demais para virar imagem. Marque uma área no mapa.
export-busy = Já há uma exportação em andamento.
export-cancel = Cancelar
export-confirm = Exportar…

# Barra do modo de marcar a área (editor/frame/export_area_bar.rs)
export-bar-title = Área de exportação
export-bar-size = { $columns } × { $rows } células
export-bar-empty = arraste no mapa para marcar
export-bar-cancel = Cancelar
export-bar-confirm = Usar esta área

# Botão da barra de título (editor/frame/title_bar.rs)
export-button = Exportar
export-button-label = Exportar (Ctrl+E)

# Faixa da exportação (components/export_strip.rs)
export-strip-running = Exportando { $file }…
export-strip-percent = { $percent } %
export-strip-progress = Progresso da exportação
export-strip-done = { $file } exportado.
export-strip-missing = { $count ->
    [1] 1 objeto sem imagem ficou de fora.
   *[other] { $count } objetos sem imagem ficaram de fora.
}
export-strip-failed = Não deu para salvar { $file }: { $reason }.
export-strip-disk-full = não há espaço no disco
export-strip-denied = sem permissão para gravar nessa pasta
export-strip-out-of-memory = faltou memória; reduza os pixels por célula
export-strip-other = erro inesperado ao gerar a imagem
export-strip-cancel = Cancelar
export-strip-reveal = Mostrar na pasta
export-strip-retry = Tentar de novo
export-strip-close = Fechar
