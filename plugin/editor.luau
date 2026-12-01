--!nonstrict
-- Editores de nota e de tarefa, usados pelo painel de detalhe (lateral) e pela
-- janela grande. Cada um guarda o próprio estado e devolve a árvore ui.* da
-- área de edição; quem usa decide a moldura.
--
--   local ed = editor.nota(ctx)   -- ctx: { render, avisar(texto, glyph, desfazer), voltar(), aoTrocar(tipo, id) }
--   ed.abrir(arquivo, novo); ed.arvore(opcoes); ed.tique(); ed.salvar(); ed.tecla(chord)

local store = require("./store.luau")
local tema = require("./tema.luau")
local datas = require("./datas.luau")
local anim = require("./anim.luau")
local kit = require("./kit.luau")
local quickadd = require("./quickadd.luau")
local formatar = require("./formatar.luau")
local arquivos = require("./arquivos.luau")

local M = {}

local OCIOSO_SALVAR = 2 -- segundos sem digitar até salvar

-- O renderizador de markdown do Noctalia descarta o texto de um item de lista
-- que tem sub-itens; uma linha em branco antes do sub-item contorna.
local function itemLista(linha)
  return linha:match("^%s*[-*+]%s") ~= nil or linha:match("^%s*%d+[.)]%s") ~= nil
end

function M.prepararMarkdown(texto)
  local linhas = {}
  for linha in (texto .. "\n"):gmatch("(.-)\n") do
    table.insert(linhas, linha)
  end
  local out = {}
  for i, linha in ipairs(linhas) do
    table.insert(out, linha)
    local prox = linhas[i + 1]
    if prox ~= nil and itemLista(linha) and itemLista(prox) and #prox:match("^%s*") > #linha:match("^%s*") then
      table.insert(out, "")
    end
  end
  return table.concat(out, "\n")
end

local function contar(texto)
  return select(2, texto:gsub("%S+", ""))
end

-- O Noctalia rola a caixa de texto de várias linhas ao contrário (input.cpp:
-- o passo da rodinha é positivo para baixo, mas ele subtrai). Contorno: a caixa
-- fica da altura do texto (com folga), sem rolagem própria, dentro de um
-- ui.scroll, que rola no sentido certo. A estimativa erra para mais de
-- propósito: sobrar espaço embaixo é melhor que a caixa voltar a rolar sozinha.
local LINHA_PX = 21 -- a caixa usa 1,4 × a fonte (14 → 19,6)
local FOLGA_LINHAS = 3

local function linhasVisuais(texto, largura, fonte)
  local porLinha = math.max(10, math.floor(largura / (fonte * 0.53)))
  local n = 0
  for linha in (texto .. "\n"):gmatch("([^\n]*)\n") do
    n += math.max(1, math.ceil((utf8.len(linha) or #linha) / porLinha))
  end
  return n
end

local function alturaTexto(linhas, fonte, minimo)
  return math.max(minimo or 0, (linhas + FOLGA_LINHAS) * math.ceil(fonte * 1.5) + 16)
end

-- Barra de formatação (inspirada na do Obsidian): ações de trecho e de linha.
-- Ver formatar.luau para como elas chegam na caixa de texto.
local FERRAMENTAS = {
  { "bold", "Negrito (Ctrl+B)", function(f) f.envolver("**", "**", true) end },
  { "italic", "Itálico (Ctrl+I)", function(f) f.envolver("*", "*", true) end },
  { "strikethrough", "Riscado", function(f) f.envolver("~~", "~~", true) end },
  { "code", "Código", function(f) f.envolver("`", "`", true) end },
  "|",
  { "heading", "Título", function(f) f.prefixar("## ", true) end },
  { "list", "Lista", function(f) f.prefixar("- ", true) end },
  { "list-numbers", "Lista numerada", function(f) f.prefixar("1. ", true) end },
  { "list-check", "Lista de tarefas", function(f) f.prefixar("- [ ] ", true) end },
  { "quote", "Citação", function(f) f.prefixar("> ", true) end },
  "|",
  { "link", "Link (Ctrl+K)", function(f) f.envolver("[", "](https://)", true) end },
}

local function barraFormatacao(fmt)
  local filhos = {}
  for i, ferramenta in ipairs(FERRAMENTAS) do
    if ferramenta == "|" then
      table.insert(filhos, ui.box({ key = "ed-f-sep" .. i, width = 1, height = 18, fill = "outline/0.3" }))
    else
      local glyph, dica, acao = ferramenta[1], ferramenta[2], ferramenta[3]
      table.insert(filhos, kit.icone("ed-f-" .. glyph, glyph, function()
        acao(fmt)
      end, dica, "ghost"))
    end
  end
  return ui.row({ key = "ed-ferramentas", gap = 2, align = "center", paddingH = 4, paddingV = 2, radius = 10, fill = "on_surface/0.04" }, filhos)
end

local function barraTopo(key, esquerda, direita)
  local filhos = {}
  for _, n in ipairs(esquerda) do
    table.insert(filhos, n)
  end
  table.insert(filhos, ui.spacer({ key = key .. "-esp", flexGrow = 1 }))
  for _, n in ipairs(direita) do
    table.insert(filhos, n)
  end
  return ui.row({ key = key, gap = 2, align = "center" }, filhos)
end

local function migalha(key, glyph, texto, onClick)
  return ui.row({ key = key, gap = 6, align = "center", paddingH = 8, paddingV = 6, radius = 10, fill = "on_surface/0.05", onClick = onClick, tooltip = "Voltar (Esc)" }, {
    ui.glyph({ key = key .. "-g", name = glyph, size = 15, color = "on_surface_variant" }),
    ui.label({ key = key .. "-t", text = texto, fontSize = 13, fontWeight = "medium", color = "on_surface_variant" }),
  })
end

-- ── editor de nota ────────────────────────────────────────────

function M.nota(ctx)
  local ed = {
    arquivo = nil,
    sessao = 0, -- muda ao abrir outra nota: recria os campos (e o foco)
    corpoRev = 0,
    titulo = "",
    tituloOriginal = "",
    tituloSujo = false,
    buffer = "",
    carregado = "",
    sujo = false,
    ocioso = 0,
    previa = false,
    novo = false,
    linhas = nil, -- linhas visuais do texto (altura da caixa)
    rolarRev = 0, -- sobe para a rolagem descer até o fim (escrevendo no fim do texto)
    exportando = false, -- gaveta "Exportar como" aberta
  }
  local fmt = formatar.novo(function()
    return ed.buffer
  end)

  -- Fecha o painel (a janela de salvar ficaria por baixo dele) e exporta
  function ed.exportar(formato)
    ed.salvar()
    ed.exportando = false
    local titulo = store.aparar(ed.titulo)
    if titulo == "" then
      titulo = store.nomeBase(ed.arquivo)
    end
    local nota = ed.arquivo
    if panel and panel.close then
      panel.close()
    end
    arquivos.exportar(nota, titulo, formato)
  end

  function ed.salvar()
    if ed.arquivo == nil then
      return
    end
    if ed.sujo then
      if store.salvarConteudo(ed.arquivo, ed.buffer) then
        ed.carregado = ed.buffer
        ed.sujo = false
        store.bump()
      end
    end
    if ed.tituloSujo then
      ed.tituloSujo = false
      local titulo = store.aparar(ed.titulo)
      if titulo ~= "" and titulo ~= ed.tituloOriginal then
        local novo = store.renomearNota(ed.arquivo, titulo)
        if novo ~= ed.arquivo then
          ed.arquivo = novo
          ed.tituloOriginal = store.nomeBase(novo)
          if ctx.aoRenomear then
            ctx.aoRenomear(novo)
          end
        end
      end
    end
  end

  function ed.abrir(arquivo, novo)
    ed.salvar()
    store.carregar()
    ed.arquivo = arquivo
    ed.sessao += 1
    ed.linhas = nil
    ed.rolarRev = 0
    ed.buffer = store.lerNota(arquivo)
    ed.carregado = ed.buffer
    ed.sujo = false
    ed.ocioso = 0
    ed.novo = novo == true
    -- Nome automático (data e hora) não aparece como título: o campo fica vazio
    if store.nomePadrao(arquivo) then
      ed.titulo = ""
      ed.tituloOriginal = ""
    else
      ed.titulo = store.nomeBase(arquivo)
      ed.tituloOriginal = ed.titulo
    end
    ed.tituloSujo = false
    ed.previa = (not ed.novo) and store.config("abrir_em_previa", false) and store.aparar(ed.buffer) ~= ""
  end

  function ed.fechar()
    ed.salvar()
    ed.arquivo = nil
  end

  function ed.tique()
    if ed.sujo or ed.tituloSujo then
      ed.ocioso += 1
      if ed.ocioso >= OCIOSO_SALVAR then
        ed.salvar()
        ctx.render()
      end
    end
  end

  -- Outro lugar mudou o arquivo (lançador, outro editor…): recarrega se não há edição pendente
  function ed.recarregarDeFora()
    if ed.arquivo == nil or ed.sujo then
      return
    end
    if not noctalia.fileExists(store.dir .. "/" .. ed.arquivo) then
      return
    end
    local texto = store.lerNota(ed.arquivo)
    if texto ~= ed.carregado then
      ed.buffer = texto
      ed.carregado = texto
      ed.corpoRev += 1
    end
  end

  function ed.alternarPrevia()
    ed.previa = not ed.previa
    if not ed.previa then
      ed.corpoRev += 1
    end
    anim.para("previa", 1, 200, 0)
    ctx.render()
  end

  function ed.alternarFixada()
    local fixada = store.alternarFixada(ed.arquivo)
    ctx.avisar(fixada and "Fixada no topo" or "Desafixada", fixada and "pinned" or "pinned-off")
    ctx.render()
  end

  function ed.definirCor(cor)
    store.definirCor(ed.arquivo, cor)
    local c = tema.cor(cor)
    ctx.avisar(c and ("Cor: " .. store.rotulo(cor)) or "Sem cor", "palette")
    ctx.render()
  end

  function ed.apagar()
    ed.salvar()
    local tipo, desfazer = store.apagarNota(ed.arquivo)
    if tipo then
      ed.arquivo = nil
      ctx.avisar(tipo == "arquivada" and "Nota movida para o Arquivo" or "Nota vazia apagada", tipo == "arquivada" and "archive" or "trash", desfazer)
      ctx.voltar()
    end
  end

  function ed.paraTarefa()
    ed.salvar()
    local t, desfazer = store.notaParaTarefa(ed.arquivo)
    if t then
      ed.arquivo = nil
      ctx.avisar("Convertida em tarefa (está em Tarefas → Todas)", "arrows-exchange", desfazer)
      if ctx.aoTrocar then
        ctx.aoTrocar("tarefa", t.id)
      end
    end
  end

  function ed.tecla(chord)
    if chord == "ctrl+e" then
      ed.alternarPrevia()
    elseif chord == "ctrl+p" then
      ed.alternarFixada()
    elseif chord == "ctrl+s" then
      ed.sujo = ed.sujo or ed.buffer ~= ed.carregado
      ed.salvar()
      ctx.avisar("Salvo", "check")
      ctx.render()
    elseif chord == "F2" then
      ed.sessao += 1
      ed.novo = true -- foco no título
      ctx.render()
    elseif chord == "ctrl+b" and not ed.previa then
      fmt.envolver("**", "**", false)
    elseif chord == "ctrl+i" and not ed.previa then
      fmt.envolver("*", "*", false)
    elseif chord == "ctrl+k" and not ed.previa then
      fmt.envolver("[", "](https://)", false)
    else
      return false
    end
    return true
  end

  function ed.arvore(opcoes)
    opcoes = opcoes or {}
    if ed.arquivo == nil then
      return kit.vazio("ed-vazio", "notes", "Escolha uma nota", "Ou crie uma nova com Ctrl+N.")
    end
    local i = store.infoNota(ed.arquivo)
    local hex = tema.hex(i.cor)
    local s = "ed" .. ed.sessao

    local esquerda = {}
    if opcoes.voltar then
      table.insert(esquerda, migalha("ed-voltar", "arrow-left", "Notas", ctx.voltar))
    end
    local direita = {
      kit.icone("ed-previa", ed.previa and "edit" or "eye", ed.alternarPrevia, ed.previa and "Editar (Ctrl+E)" or "Ver formatado (Ctrl+E)", ed.previa and "primary" or "ghost"),
      kit.icone("ed-fixar", i.fixada and "pinned-off" or "pin", ed.alternarFixada, i.fixada and "Desafixar (Ctrl+P)" or "Fixar no topo (Ctrl+P)"),
      kit.icone("ed-tarefa", "arrows-exchange", ed.paraTarefa, "Converter em tarefa (o título vira a tarefa e o texto, a descrição)"),
      kit.icone("ed-exportar", "file-export", function()
        ed.exportando = not ed.exportando
        ctx.render()
      end, "Exportar (.md, .txt ou PDF)", ed.exportando and "primary" or "ghost"),
      kit.icone("ed-apagar", "archive", ed.apagar, "Apagar — vai para o Arquivo se tiver texto"),
    }
    if opcoes.janela then
      table.insert(direita, 1, kit.icone("ed-janela", "arrows-maximize", opcoes.janela, "Abrir na janela grande"))
    end

    local corpo
    if ed.previa then
      local texto = store.aparar(ed.buffer) ~= "" and M.prepararMarkdown(ed.buffer) or "*Nota vazia — aperte Ctrl+E para escrever.*"
      corpo = ui.scroll({ key = s .. "-previa", flexGrow = 1, opacity = anim.valor("previa", 1) }, {
        ui.markdown({ key = s .. "-md", text = texto, width = opcoes.largura or 372 }),
      })
    else
      local largura = opcoes.largura or 372
      ed.linhas = ed.linhas or linhasVisuais(ed.buffer, largura, 14)
      local caixa = ui.input({
        key = s .. "-corpo-" .. ed.corpoRev,
        value = ed.buffer,
        multiline = true,
        frameVisible = false,
        fontSize = 14,
        focus = not ed.novo,
        height = alturaTexto(ed.linhas, 14, opcoes.alturaMinima or 480),
        placeholder = "Comece a escrever…  (markdown: # título, - lista, **ênfase**)",
        onChange = function(v)
          local antes = ed.buffer
          ed.buffer = v
          ed.sujo = v ~= ed.carregado
          ed.ocioso = 0
          local n = linhasVisuais(v, largura, 14)
          if n ~= ed.linhas then
            -- Escrevendo no fim do texto: a rolagem acompanha a linha nova
            if n > ed.linhas and #v > #antes and v:sub(1, #antes) == antes then
              ed.rolarRev += 1
            end
            ed.linhas = n
            ctx.render()
          end
        end,
        onSubmit = function(v)
          ed.buffer = v
          ed.sujo = true
          ed.salvar()
          ctx.avisar("Salvo", "check")
          ctx.render()
        end,
      })
      corpo = ui.scroll({
        key = s .. "-rolagem-" .. ed.corpoRev,
        flexGrow = 1,
        -- Só depois da primeira linha nova no fim: com o número presente desde
        -- o início, a nota abriria rolada até o fim
        scrollToBottomRev = ed.rolarRev > 0 and ed.rolarRev or nil,
      }, { caixa })
    end

    local r = store.resumo(ed.arquivo)
    local status = (ed.sujo or ed.tituloSujo) and "Salvando…" or "Salvo"
    local meta = status .. "  ·  " .. contar(ed.buffer) .. " palavras"
    if r then
      meta = meta .. "  ·  editada " .. datas.relativo(r.mtime)
    end
    local placeholderTitulo = "Sem título"
    if store.nomePadrao(ed.arquivo) and r and r.titulo ~= "Nova nota" then
      placeholderTitulo = r.titulo
    end

    local gavetaExportar = nil
    if ed.exportando then
      local opcoesExportar = {
        ui.label({ key = "ed-ex-t", text = "Exportar como", fontSize = 12, fontWeight = "semibold", color = "on_surface_variant", flexGrow = 1 }),
      }
      for _, f in ipairs(arquivos.FORMATOS) do
        if f.id ~= "pdf" or arquivos.temPdf() then
          table.insert(opcoesExportar, kit.chip("ed-ex-" .. f.id, { glyph = f.glyph, texto = f.texto, onClick = function()
            ed.exportar(f.id)
          end }))
        end
      end
      if not arquivos.disponivel() then
        opcoesExportar = { ui.label({ key = "ed-ex-sem", text = "Precisa do zenity (sudo apt install zenity)", fontSize = 12, color = "on_surface_variant" }) }
      end
      gavetaExportar = ui.row({ key = "ed-exportar", gap = 6, align = "center", paddingH = 12, paddingV = 8, radius = 12, fill = "on_surface/0.05", border = "outline/0.2", borderWidth = 1 }, opcoesExportar)
    end
    -- Barra de formatação só editando (e com o ydotool, que leva as teclas); vem
    -- logo antes do texto, que precisa ser o último elemento focável (Shift+Tab)
    local separador = (not ed.previa and formatar.disponivel()) and barraFormatacao(fmt)
      or ui.box({ key = "ed-sep", height = 1, fill = "outline/0.22" })

    local raiz = { barraTopo("ed-topo", esquerda, direita) }
    if gavetaExportar then
      table.insert(raiz, gavetaExportar)
    end
    for _, no in ipairs({
      ui.row({ key = "ed-titulo-linha", gap = 10, align = "center" }, {
        ui.box({ key = "ed-cor-barra", width = 4, height = 30, radius = 2, fill = hex or kit.TRANSPARENTE }),
        ui.input({
          key = s .. "-titulo",
          value = ed.titulo,
          placeholder = placeholderTitulo,
          fontSize = 22,
          frameVisible = false,
          focus = ed.novo,
          flexGrow = 1,
          onChange = function(v)
            ed.titulo = v
            ed.tituloSujo = true
            ed.ocioso = 0
          end,
          onSubmit = function(v)
            ed.titulo = v
            ed.tituloSujo = true
            ed.salvar()
            -- Enter no título leva para o texto
            ed.novo = false
            ed.corpoRev += 1
            ctx.render()
          end,
        }),
      }),
      ui.row({ key = "ed-meta", gap = 10, align = "center" }, {
        kit.seletorCores("ed-cores", i.cor, ed.definirCor, 18),
        ui.label({ key = "ed-cor-nome", text = i.cor and store.rotulo(i.cor) or "", fontSize = 12, fontWeight = "semibold", color = hex or "on_surface_variant", maxLines = 1 }),
      }),
      separador,
      corpo,
      ui.label({ key = "ed-status", text = meta, fontSize = 11, color = "on_surface_variant", maxLines = 1 }),
    }) do
      table.insert(raiz, no)
    end
    return ui.column({ key = "ed-raiz", flexGrow = 1, gap = 12 }, raiz)
  end

  return ed
end

-- ── editor de tarefa ──────────────────────────────────────────

function M.tarefa(ctx)
  local ed = {
    id = nil,
    sessao = 0,
    titulo = "",
    descricao = "",
    tituloSujo = false,
    descSujo = false,
    ocioso = 0,
    novo = false,
  }

  local function tarefa()
    return ed.id and store.tarefa(ed.id) or nil
  end

  function ed.salvar()
    if ed.id == nil then
      return
    end
    local campos = {}
    if ed.tituloSujo then
      local t = store.aparar(ed.titulo)
      if t ~= "" then
        campos.titulo = t
      end
      ed.tituloSujo = false
    end
    if ed.descSujo then
      campos.descricao = ed.descricao
      ed.descSujo = false
    end
    if next(campos) then
      store.atualizarTarefa(ed.id, campos)
    end
  end

  function ed.abrir(id, novo)
    ed.salvar()
    store.carregar()
    ed.id = id
    ed.sessao += 1
    local t = tarefa()
    ed.titulo = t and t.titulo or ""
    ed.descricao = t and t.descricao or ""
    ed.tituloSujo, ed.descSujo = false, false
    ed.ocioso = 0
    ed.novo = novo == true
    anim.fixar("chk:" .. id, t and t.feita and 1 or 0)
  end

  function ed.fechar()
    ed.salvar()
    ed.id = nil
  end

  function ed.tique()
    if ed.tituloSujo or ed.descSujo then
      ed.ocioso += 1
      if ed.ocioso >= OCIOSO_SALVAR then
        ed.salvar()
        ctx.render()
      end
    end
  end

  function ed.recarregarDeFora() end

  local function mudar(campos, avisoTexto, glyph)
    ed.salvar()
    store.atualizarTarefa(ed.id, campos)
    if avisoTexto then
      ctx.avisar(avisoTexto, glyph)
    end
    ctx.render()
  end

  function ed.concluir()
    local t = tarefa()
    if t == nil then
      return
    end
    ed.salvar()
    local feita = not t.feita
    anim.para("chk:" .. t.id, feita and 1 or 0, 220)
    local _, proxima = store.concluirTarefa(t.id, feita)
    if proxima then
      anim.para("chk:" .. t.id, 0, 400)
      ctx.avisar("Feita! Próxima: " .. datas.rotulo(proxima, t.hora), "repeat")
    else
      ctx.avisar(feita and "Tarefa concluída" or "Tarefa reaberta", feita and "circle-check" or "circle")
    end
    ctx.render()
  end

  function ed.apagar()
    ed.salvar()
    local tipo, desfazer = store.apagarTarefa(ed.id)
    if tipo then
      ed.id = nil
      ctx.avisar(tipo == "arquivada" and "Tarefa movida para o Arquivo" or "Tarefa apagada", tipo == "arquivada" and "archive" or "trash", desfazer)
      ctx.voltar()
    end
  end

  function ed.paraNota()
    ed.salvar()
    local nome = store.tarefaParaNota(ed.id)
    if nome then
      ed.id = nil
      ctx.avisar("Convertida em nota", "arrows-exchange")
      if ctx.aoTrocar then
        ctx.aoTrocar("nota", nome)
      end
    end
  end

  function ed.tecla(chord)
    if chord == "ctrl+Return" then
      ed.concluir()
    elseif chord == "ctrl+s" then
      ed.salvar()
      ctx.avisar("Salvo", "check")
      ctx.render()
    elseif chord == "ctrl+p" then
      local t = tarefa()
      if t then
        local p = ((t.prioridade or 4) % 4) + 1
        mudar({ prioridade = p }, "Prioridade: " .. tema.prioridades[p].nome, "flag")
      end
    else
      return false
    end
    return true
  end

  local function secao(key, glyph, titulo, conteudo)
    return ui.column({ key = key, gap = 8 }, {
      ui.row({ key = key .. "-h", gap = 6, align = "center" }, {
        ui.glyph({ key = key .. "-g", name = glyph, size = 14, color = "on_surface_variant" }),
        ui.label({ key = key .. "-t", text = titulo, fontSize = 11, fontWeight = "semibold", color = "on_surface_variant" }),
      }),
      conteudo,
    })
  end

  function ed.arvore(opcoes)
    opcoes = opcoes or {}
    local t = tarefa()
    if t == nil then
      return kit.vazio("et-vazio", "checkbox", "Escolha uma tarefa", "Ou escreva uma nova no campo de cima.")
    end
    local s = "et" .. ed.sessao
    local hoje = datas.hoje()

    local esquerda = {}
    if opcoes.voltar then
      table.insert(esquerda, migalha("et-voltar", "arrow-left", "Tarefas", ctx.voltar))
    end
    local direita = {
      kit.icone("et-evento", "calendar-event", function()
        mudar({ evento = not t.evento or false }, t.evento and "Voltou a ser tarefa" or "Agora é um evento (sem caixinha de concluir)", "calendar-event")
      end, t.evento and "É um evento — clique para voltar a ser tarefa" or "Marcar como evento", t.evento and "primary" or "ghost"),
      kit.icone("et-nota", "arrows-exchange", ed.paraNota, "Converter em nota (o nome vira o título e a descrição, o texto)"),
      kit.icone("et-apagar", "trash", ed.apagar, "Apagar — vai para o Arquivo se tiver descrição"),
    }
    if opcoes.janela then
      table.insert(direita, 1, kit.icone("et-janela", "arrows-maximize", opcoes.janela, "Abrir na janela grande"))
    end

    -- Prazo: atalhos + data em linguagem natural + hora
    local atalhos = {
      { id = "hoje", texto = "Hoje", glyph = "sun", data = hoje },
      { id = "amanha", texto = "Amanhã", glyph = "sunset", data = datas.somar(hoje, 1) },
      { id = "fds", texto = "Fim de semana", glyph = "calendar-week", data = datas.proximoDia(7) },
      { id = "semana", texto = "Próx. semana", glyph = "calendar-plus", data = datas.proximoDia(2, datas.somar(hoje, 1)) },
    }
    local chipsPrazo = {}
    for _, a in ipairs(atalhos) do
      local ativo = t.data == a.data
      table.insert(chipsPrazo, kit.chip("et-p-" .. a.id, {
        glyph = a.glyph,
        texto = a.texto,
        ativo = ativo,
        cor = ativo and tema.prazo[datas.tipoPrazo(a.data, nil)] or nil,
        onClick = function()
          mudar({ data = a.data }, "Prazo: " .. datas.rotulo(a.data, t.hora), "calendar-event")
        end,
      }))
    end
    table.insert(chipsPrazo, kit.chip("et-p-sem", {
      glyph = "x",
      texto = "Sem data",
      ativo = t.data == nil,
      onClick = function()
        mudar({ data = false, hora = false }, "Sem prazo", "calendar")
      end,
    }))
    local atual = {}
    if t.data then
      local tipo = datas.tipoPrazo(t.data, t.hora)
      table.insert(atual, ui.glyph({ key = "et-pa-g", name = tipo == "atrasada" and "alarm" or "calendar-event", size = 16, color = tema.prazo[tipo] }))
      table.insert(atual, ui.label({ key = "et-pa-t", text = datas.cabecalho(t.data) .. (t.hora and ("  ·  " .. t.hora) or "") .. (tipo == "atrasada" and "  ·  atrasada" or ""), fontSize = 13, fontWeight = "semibold", color = tema.prazo[tipo] }))
    else
      table.insert(atual, ui.glyph({ key = "et-pa-g", name = "calendar", size = 16, color = "on_surface_variant" }))
      table.insert(atual, ui.label({ key = "et-pa-t", text = "Sem prazo", fontSize = 13, color = "on_surface_variant" }))
    end
    local prazo = ui.column({ key = "et-prazo", gap = 8 }, {
      ui.row({ key = "et-pa", gap = 8, align = "center" }, atual),
      ui.row({ key = "et-chips1", gap = 6, align = "center" }, { chipsPrazo[1], chipsPrazo[2], chipsPrazo[3] }),
      ui.row({ key = "et-chips2", gap = 6, align = "center" }, { chipsPrazo[4], chipsPrazo[5] }),
      ui.row({ key = "et-outra", gap = 8, align = "center" }, {
        ui.input({
          key = s .. "-data",
          value = "",
          placeholder = "Outra data: sexta, 15/11, em 3 dias…",
          controlSize = "sm",
          flexGrow = 1,
          onSubmit = function(v)
            local r = quickadd.interpretar(v)
            if r.data then
              local campos = { data = r.data }
              if r.hora then
                campos.hora = r.hora
              end
              ed.sessao += 1
              mudar(campos, "Prazo: " .. datas.rotulo(r.data, r.hora or t.hora), "calendar-event")
            else
              ctx.avisar("Não entendi a data", "alert-circle")
              ctx.render()
            end
          end,
        }),
        ui.input({
          key = s .. "-hora-" .. (t.hora or "x"),
          value = t.hora or "",
          placeholder = "Hora",
          controlSize = "sm",
          width = 84,
          onSubmit = function(v)
            v = store.aparar(v)
            if v == "" then
              mudar({ hora = false }, "Sem horário", "clock")
              return
            end
            local r = quickadd.interpretar(v:match("^%d+$") and (v .. "h") or v)
            if r.hora then
              mudar({ hora = r.hora, data = t.data or r.data }, "Horário: " .. r.hora, "clock")
            else
              ctx.avisar("Use 15h, 15h30 ou 15:30", "alert-circle")
              ctx.render()
            end
          end,
        }),
      }),
    })

    local chipsPrioridade = {}
    for p = 1, 4 do
      local pr = tema.prioridades[p]
      table.insert(chipsPrioridade, kit.chip("et-pr-" .. p, {
        glyph = p < 4 and "flag-filled" or "flag",
        texto = pr.curto,
        cor = pr.hex,
        ativo = (t.prioridade or 4) == p,
        tooltip = pr.nome,
        onClick = function()
          mudar({ prioridade = p }, "Prioridade: " .. pr.nome, "flag")
        end,
      }))
    end

    local status = ((ed.tituloSujo or ed.descSujo) and "Salvando…" or "Salvo") .. "  ·  criada " .. datas.relativo(t.criada)
    if t.feita and t.feitaEm then
      status = status .. "  ·  concluída " .. datas.relativo(t.feitaEm)
    end

    return ui.scroll({ key = "et-raiz-" .. t.id, flexGrow = 1, gap = 16 }, {
      barraTopo("et-topo", esquerda, direita),
      ui.row({ key = "et-titulo-linha", gap = 12, align = "center" }, {
        kit.checkbox(t.id, t.prioridade, t.feita, ed.concluir, 28),
        ui.input({
          key = s .. "-titulo",
          value = ed.titulo,
          placeholder = "Nome da tarefa",
          fontSize = 20,
          frameVisible = false,
          focus = ed.novo,
          flexGrow = 1,
          onChange = function(v)
            ed.titulo = v
            ed.tituloSujo = true
            ed.ocioso = 0
          end,
          onSubmit = function(v)
            ed.titulo = v
            ed.tituloSujo = true
            ed.salvar()
            ctx.render()
          end,
        }),
      }),
      secao("et-s-prazo", "calendar-event", "PRAZO", prazo),
      secao("et-s-lemb", "bell", "LEMBRETES", (function()
        local lembretes = t.lembretes or {}
        local chips = {}
        for _, h in ipairs(lembretes) do
          table.insert(chips, kit.chip("et-l-" .. h, { glyph = "bell", texto = h .. "  ×", ativo = true, cor = "#5aa6ff", tooltip = "Remover este lembrete", onClick = function()
            local novos = {}
            for _, x in ipairs(lembretes) do
              if x ~= h then
                table.insert(novos, x)
              end
            end
            mudar({ lembretes = #novos > 0 and novos or false }, "Lembrete das " .. h .. " removido", "bell")
          end }))
        end
        local function adicionar(lista)
          local novos, visto = {}, {}
          for _, x in ipairs(lembretes) do
            visto[x] = true
            table.insert(novos, x)
          end
          for _, x in ipairs(lista) do
            if not visto[x] then
              visto[x] = true
              table.insert(novos, x)
            end
          end
          table.sort(novos)
          local campos = { lembretes = novos }
          if t.data == nil then
            campos.data = datas.hoje() -- lembrete sem data vale para hoje
          end
          ed.sessao += 1
          mudar(campos, "Lembretes: " .. table.concat(novos, " · "), "bell")
        end
        if #lembretes == 0 then
          for _, h in ipairs({ "09:00", "12:00", "18:00" }) do
            table.insert(chips, kit.chip("et-ls-" .. h, { glyph = "plus", texto = h, onClick = function()
              adicionar({ h })
            end }))
          end
        end
        return ui.column({ key = "et-lemb", gap = 8 }, {
          ui.row({ key = "et-lemb-chips", gap = 6, align = "center" }, chips),
          ui.input({
            key = s .. "-lemb",
            value = "",
            placeholder = "Adicionar horários: 10h, 12h30, 18:00…",
            controlSize = "sm",
            onSubmit = function(v)
              local r = quickadd.interpretar(v)
              local lista = r.lembretes or (r.hora and { r.hora }) or {}
              if #lista == 0 then
                ctx.avisar("Use 10h, 12h30 ou 18:00", "alert-circle")
                ctx.render()
                return
              end
              adicionar(lista)
            end,
          }),
        })
      end)()),
      secao("et-s-rep", "repeat", "REPETIR", (function()
        local opcoes = { { id = nil, nome = "Não repete" } }
        for _, r in ipairs(store.REPETICOES) do
          table.insert(opcoes, r)
        end
        local linha1, linha2 = {}, {}
        for i, o in ipairs(opcoes) do
          local chip = kit.chip("et-r-" .. (o.id or "nao"), { glyph = o.id and "repeat" or "x", texto = o.nome, ativo = t.repetir == o.id, cor = o.id and "#b18cff" or nil, onClick = function()
            local campos = { repetir = o.id or false }
            if o.id and t.data == nil then
              campos.data = datas.hoje()
            end
            mudar(campos, o.id and ("Repete: " .. o.nome) or "Não repete mais", "repeat")
          end })
          table.insert(i <= 3 and linha1 or linha2, chip)
        end
        return ui.column({ key = "et-rep", gap = 6 }, {
          ui.row({ key = "et-rep-1", gap = 6, align = "center" }, linha1),
          ui.row({ key = "et-rep-2", gap = 6, align = "center" }, linha2),
        })
      end)()),
      secao("et-s-prior", "flag", "PRIORIDADE", ui.row({ key = "et-prs", gap = 6, align = "center" }, chipsPrioridade)),
      secao("et-s-cor", "palette", "COR", kit.seletorCores("et-cores", t.cor, function(cor)
        mudar({ cor = cor or false })
      end, 20)),
      ui.column({ key = "et-s-desc", gap = 8 }, {
        ui.row({ key = "et-s-desc-h", gap = 6, align = "center" }, {
          ui.glyph({ key = "et-s-desc-g", name = "align-left", size = 14, color = "on_surface_variant" }),
          ui.label({ key = "et-s-desc-t", text = "DESCRIÇÃO", fontSize = 11, fontWeight = "semibold", color = "on_surface_variant" }),
        }),
        -- Sem rolagem própria (o Noctalia a inverte): cresce com o texto e quem rola
        -- é a tela da tarefa inteira
        ui.column({ key = "et-desc-caixa", radius = 12, padding = 10, fill = "on_surface/0.04", border = "outline/0.2", borderWidth = 1 }, {
          ui.input({
            key = s .. "-desc",
            value = ed.descricao,
            multiline = true,
            frameVisible = false,
            fontSize = 13,
            height = alturaTexto(linhasVisuais(ed.descricao or "", (opcoes.largura or 372) - 20, 13), 13, 150),
            placeholder = "Detalhes, links, checklist…",
            onChange = function(v)
              local antes = linhasVisuais(ed.descricao or "", (opcoes.largura or 372) - 20, 13)
              ed.descricao = v
              ed.descSujo = true
              ed.ocioso = 0
              if linhasVisuais(v, (opcoes.largura or 372) - 20, 13) ~= antes then
                ctx.render()
              end
            end,
          }),
        }),
      }),
      ui.label({ key = "et-status", text = status, fontSize = 11, color = "on_surface_variant", maxLines = 1 }),
    })
  end

  return ed
end

return M
