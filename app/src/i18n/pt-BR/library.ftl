## Biblioteca de mapas: textos exatos das telas aprovadas
## (docs/plans/2026-12-02-biblioteca-de-mapas, seção Telas).
## Número passa pelo formatador pt-BR do bundle; dia e ano vão como texto.

## Barra de título

library-version = versão { $version }
library-crumb-library = Biblioteca
library-crumb-trash = Lixeira
library-crumb-search = Busca “{ $text }”

## Aviso de atualização (routes/library/update_notice.rs; telas aprovadas em
## docs/plans/2026-12-10-app-local-instalador). "Tentar de novo" é o library-retry.

library-update-available = A versão { $version } está disponível.
library-update-available-detail = O app fecha, instala e abre de novo. Seus mapas ficam como estão.
library-update-later = Depois
library-update-now = Atualizar agora
library-update-downloading = Baixando a versão { $version }…
library-update-progress-label = Download da atualização
library-update-percent = { $percent }%
library-update-failed = Não deu para baixar a atualização. Confira sua internet e tente de novo.

## Painel de pastas, tags e lixeira

library-side-label = Pastas da biblioteca
library-side-folders = Pastas
library-side-tags = Tags
library-side-tags-empty = As tags aparecem aqui quando você marcar um mapa.
library-side-trash = Lixeira

## Cabeçalho da área

library-title-root = Biblioteca
library-title-search = Resultados para “{ $text }”
library-title-trash = Lixeira
library-meta-folder =
    { $maps ->
        [0] Nenhum mapa
        [one] { $maps } mapa
       *[other] { $maps } mapas
    }{ $folders ->
        [0] {""}
        [one] {" · "}{ $folders } pasta
       *[other] {" · "}{ $folders } pastas
    }
library-meta-search =
    { $count ->
        [0] Nenhum mapa
        [one] { $count } mapa em toda a biblioteca
       *[other] { $count } mapas em toda a biblioteca
    }
library-meta-tag =
    { $count ->
        [0] Nenhum mapa com esta tag
        [one] { $count } mapa com esta tag
       *[other] { $count } mapas com esta tag
    }
library-area-menu = Criar na biblioteca
library-new-map = Novo mapa
library-new-folder = Nova pasta
library-rename-tag = Renomear tag
library-delete-tag = Apagar tag

## Busca e ordem

library-search-label = Buscar mapas
library-search-placeholder = Buscar por nome ou tag…
library-search-clear = Limpar busca
library-sort-label = Ordenar por
library-sort-edited = Última edição
library-sort-name = Nome
library-sort-created = Criação

## Grade

library-map-actions = Ações de { $name }

## Data de edição (app/src/i18n/relative_time.rs)

library-edited-just-now = editado agora há pouco
library-edited-minutes =
    { $count ->
        [one] editado há { $count } minuto
       *[other] editado há { $count } minutos
    }
library-edited-hours =
    { $count ->
        [one] editado há { $count } hora
       *[other] editado há { $count } horas
    }
library-edited-yesterday = editado ontem
library-edited-days =
    { $count ->
        [one] editado há { $count } dia
       *[other] editado há { $count } dias
    }
library-edited-weeks =
    { $count ->
        [one] editado há { $count } semana
       *[other] editado há { $count } semanas
    }
library-edited-months =
    { $count ->
        [one] editado há { $count } mês
       *[other] editado há { $count } meses
    }
library-edited-years =
    { $count ->
        [one] editado há { $count } ano
       *[other] editado há { $count } anos
    }
library-full-date =
    { $day } de { $month ->
        [january] janeiro
        [february] fevereiro
        [march] março
        [april] abril
        [may] maio
        [june] junho
        [july] julho
        [august] agosto
        [september] setembro
        [october] outubro
        [november] novembro
       *[december] dezembro
    } de { $year }, { $time }

## Estados da área

library-loading = Abrindo a biblioteca…
library-empty-title = Nenhum mapa ainda
library-empty-text = Crie o primeiro mapa ou uma pasta para a campanha.
library-load-failed = Não deu para abrir sua biblioteca neste computador.
library-retry = Tentar de novo
library-search-empty = Nenhum mapa com “{ $text }” no nome ou nas tags.
library-tag-empty = Nenhum mapa com esta tag.

## Avisos de ação (LibraryNotice)

library-notice-version-conflict = Este mapa mudou em outra janela do Daidalos. A biblioteca foi atualizada: confira o nome e renomeie de novo.
library-notice-restored-to-root = “{ $name }” voltou para Biblioteca: a pasta “{ $origin }” está na lixeira.
library-notice-restored-to-root-plain = “{ $name }” voltou para Biblioteca.
library-notice-failed =
    Não deu para { $action ->
        [create-map] criar o mapa
        [rename-map] renomear o mapa
        [move-item] mover
        [duplicate-map] duplicar o mapa
        [trash-item] mandar para a lixeira
        [create-folder] criar a pasta
        [rename-folder] renomear a pasta
        [set-tags] salvar as tags
        [rename-tag] renomear a tag
        [delete-tag] apagar a tag
        [restore] restaurar
        [purge] apagar de vez
       *[empty-trash] esvaziar a lixeira
    }. { $failure ->
        [storage] Não deu para ler ou gravar neste computador. Tente de novo.
        [not-found] O item não está mais aqui: foi apagado ou movido para a lixeira.
        [tag-exists] Já existe uma tag com esse nome.
        [folder-into-itself] Uma pasta não vai para dentro dela mesma.
        [folder-too-deep] As pastas vão até 16 níveis; escolha um destino mais acima.
       *[unexpected] Algo deu errado. Tente de novo.
    }

## Ações de um item (routes/library/item_menu.rs)

library-action-open = Abrir
library-action-rename = Renomear
library-action-move = Mover para…
library-action-tags = Tags…
library-action-duplicate = Duplicar como modelo
library-action-trash = Mover para a lixeira
library-key-open = Enter
library-key-rename = F2
library-key-trash = Del

## Nomes: renomear no lugar e os diálogos de um campo

library-rename-map-label = Novo nome do mapa
library-rename-folder-label = Novo nome da pasta
library-rename-hint = Enter salva · Esc desiste
library-name-label = Nome
library-name-empty =
    { $kind ->
        [map] Dê um nome ao mapa.
        [folder] Dê um nome à pasta.
       *[tag] Dê um nome à tag.
    }
library-name-too-long = Esse nome é longo demais: até { $max } caracteres.
library-cancel = Cancelar
library-creating = Criando…
library-new-map-text = Em { $place }. Grid quadrado, fundo pergaminho; dá para mudar no editor.
library-new-map-submit = Criar e abrir
library-new-folder-text = Em { $place }.
library-new-folder-submit = Criar pasta
library-rename-tag-submit = Salvar

## Mover para…

library-move-title = Mover “{ $name }”
library-move-tree = Pasta de destino
library-move-here = aqui
library-move-submit = Mover para { $place }
library-move-submit-none = Mover

## Tags de um mapa

library-tags-title = Tags de “{ $name }”
library-tags-filter = Buscar ou criar
library-tags-create = Enter cria a tag
library-tags-create-name = “{ $name }”
library-tags-count = { $count } de { $max } tags neste mapa.
library-tags-submit = Salvar tags

## Confirmações: pasta na lixeira e apagar tag

library-trash-folder-title = Mover “{ $name }” para a lixeira?
library-trash-folder-text =
    { $maps ->
        [0] Vão junto 0 mapas
        [one] Vai junto { $maps } mapa
       *[other] Vão junto { $maps } mapas
    }{ $folders ->
        [0] {""}
        [one] {" e "}{ $folders } pasta
       *[other] {" e "}{ $folders } pastas
    }. Tudo volta junto se você restaurar a pasta; depois de 30 dias na lixeira, some de vez.
library-trash-folder-empty = A pasta está vazia. Ela volta se você restaurar; depois de 30 dias na lixeira, some de vez.
library-trash-folder-submit = Mover para a lixeira
library-delete-tag-title = Apagar a tag “{ $name }”?
library-delete-tag-text =
    { $count ->
        [0] Nenhum mapa usa esta tag.
        [one] Ela sai de { $count } mapa; o mapa continua onde está.
       *[other] Ela sai de { $count } mapas; os mapas continuam onde estão.
    }

## Lixeira (routes/library/trash_view.rs; prazos em app/src/i18n/relative_time.rs)

library-trash-meta = Cada item some de vez 30 dias depois de apagado.
library-trash-empty-action = Esvaziar lixeira
library-trash-empty-state = A lixeira está vazia. O que você apagar fica aqui por 30 dias.
library-trash-restore = Restaurar
library-trash-purge = Apagar de vez
library-trash-deleted =
    { $kind ->
        [folder] apagada
       *[map] apagado
    } { $days ->
        [0] hoje
        [1] ontem
       *[other] há { $days } dias
    }
library-trash-purge-in =
    { $days ->
        [1] some amanhã
       *[other] some em { $days } dias
    }
library-trash-folder-contents =
    { $maps ->
        [0]
            { $folders ->
                [0] Pasta vazia
                [one] Pasta com { $folders } pasta
               *[other] Pasta com { $folders } pastas
            }
        [one]
            Pasta com { $maps } mapa{ $folders ->
                [0] {""}
                [one] {" e "}{ $folders } pasta
               *[other] {" e "}{ $folders } pastas
            }
       *[other]
            Pasta com { $maps } mapas{ $folders ->
                [0] {""}
                [one] {" e "}{ $folders } pasta
               *[other] {" e "}{ $folders } pastas
            }
    }
library-trash-map-detail = de { $origin } · { $deleted } · { $purge }
library-trash-folder-detail = { $contents } · de { $origin } · { $deleted } · { $purge }

## Confirmações da lixeira: não têm volta

library-purge-title = Apagar “{ $name }” de vez?
library-purge-text = Isso não tem volta.
library-purge-folder-text =
    { $maps ->
        [0] A pasta será apagada de vez. Isso não tem volta.
        [one] A pasta e o { $maps } mapa dentro dela serão apagados de vez. Isso não tem volta.
       *[other] A pasta e os { $maps } mapas dentro dela serão apagados de vez. Isso não tem volta.
    }
library-empty-trash-title = Esvaziar a lixeira?
library-empty-trash-text =
    { $maps ->
        [0]
            { $folders ->
                [one] { $folders } pasta será apagada
               *[other] { $folders } pastas serão apagadas
            }
        [one]
            { $maps } mapa{ $folders ->
                [0] {" será apagado"}
                [one] {" e "}{ $folders } pasta serão apagados
               *[other] {" e "}{ $folders } pastas serão apagados
            }
       *[other]
            { $maps } mapas{ $folders ->
                [0] {" serão apagados"}
                [one] {" e "}{ $folders } pasta serão apagados
               *[other] {" e "}{ $folders } pastas serão apagados
            }
    } de vez. Isso não tem volta.

## Diálogo "Conectar uma IA" (routes/library/connect_dialog.rs e connect_clients.rs)

connect-side-panel = Conectar uma IA
connect-title = Conectar uma IA
connect-description = Com o Daidalos ligado, a IA cria e edita mapas na sua biblioteca. Ela precisa estar instalada neste computador.
connect-client-label = Qual IA você usa?
connect-client-claude-code = Claude Code
connect-client-claude-desktop = Claude Desktop
connect-client-chatgpt-codex = ChatGPT e Codex
connect-client-gemini-cli = Gemini CLI
connect-client-cursor = Cursor
connect-client-vs-code = VS Code
connect-client-other = Outra
connect-step-claude-code = Cole no terminal e rode uma vez.
connect-step-claude-desktop = Em Configurações → Desenvolvedor → Editar configuração, cole no arquivo e reabra o Claude.
connect-step-chatgpt-codex = Cole no fim de .codex\config.toml, na sua pasta de usuário, e reabra o app. No ChatGPT para computador dá para preencher os mesmos dados em Configurações → Servidores MCP → STDIO.
connect-step-gemini-cli = Cole em .gemini\settings.json, na sua pasta de usuário, e reabra o Gemini.
connect-step-cursor = Cole em .cursor\mcp.json, na sua pasta de usuário, e reabra o Cursor.
connect-step-vs-code = Rode o comando “MCP: Open User Configuration” e cole no arquivo.
connect-step-other = Qualquer IA que abra um servidor MCP local serve. Informe o programa e o argumento abaixo.
connect-other-program = Programa:
connect-other-argument = Argumento:
connect-copy = Copiar
connect-copied = Copiado. Agora cole onde o passo acima indica.
connect-copy-failed = Não deu para copiar. Selecione o texto e use Ctrl+C.
connect-program-missing = Não achei o programa do Daidalos neste computador. Feche o app, abra de novo e tente outra vez.
connect-close = Fechar
