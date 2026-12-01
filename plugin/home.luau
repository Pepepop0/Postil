--!nonstrict
-- Painel lateral (Super+N): Notas, Tarefas e Arquivo.
--
-- O campo do topo fica com o foco ao abrir: digitar busca (Notas, Arquivo) ou
-- escreve uma tarefa nova em linguagem natural (Tarefas); ↑↓ andam na lista e
-- Enter abre, cria ou adiciona.
--
--   ↑ ↓       escolher            Enter    abrir / criar / adicionar
--   Delete    apagar (vai para o Arquivo se tiver texto)
--   Ctrl+N    nova nota           Ctrl+P   fixar nota      Ctrl+Enter  concluir tarefa
--   Ctrl+1/2/3  Notas / Tarefas / Arquivo        Ctrl+O  abrir na janela grande

local store = require("./store.luau")
local tema = require("./tema.luau")
local datas = require("./datas.luau")
local anim = require("./anim.luau")
local kit = require("./kit.luau")
local quickadd = require("./quickadd.luau")
local nav = require("./nav.luau")
local jira = require("./jira.luau")
local jiraUi = require("./jira_ui.luau")
local ajustes = require("./ajustes.luau")
local menus = require("./menus.luau")
local arquivos = require("./arquivos.luau")

local ABAS = { "notas", "tarefas", "arquivo", "jira" }
local VISOES = {
  { id = "hoje", texto = "Hoje", glyph = "sun" },
  { id = "agenda", texto = "Agenda", glyph = "clock" },
  { id = "embreve", texto = "Em breve", glyph = "calendar-week" },
  { id = "todas", texto = "Todas", glyph = "inbox" },
  { id = "concluidas", texto = "Feitas", glyph = "circle-check" },
}

local aba = "notas"
local visao = "hoje"
local filtroCor = nil -- notas
local soFixadas = false
local filtroPrioridade = nil -- tarefas: 1, 2 ou 3
local filtroCorTarefa = nil
local filtroTipo = nil -- arquivo: "nota" ou "tarefa"
local editandoRotulos = false
local telaConfig = false -- mostrando a tela de Configurações no lugar da lista
local ajustesTela -- criada depois de avisar()
-- Jira
local jiraFiltro = "minhas"
local jiraLista = nil -- nil = ainda não carregou
local jiraErro = nil
local jiraCarregando = false
local jiraEu = nil
local jiraLimite = nil -- cresce quando a lista é rolada até o fim
local jiraSub = "tickets" -- "tickets" | "horas"
local consulta = ""
local campoRev = 0
local itens = {} -- itens escolhíveis, na ordem da tela
local escolhido = 1
local aviso = nil
local concluindo = {} -- id -> true enquanto a animação de concluir roda
local saindo = {} -- id -> true enquanto a linha some
local confirmando = nil -- id do item do Arquivo esperando confirmação
local escolhendoCor = nil -- "n:<arquivo>" ou "t:<id>": gaveta de cor aberta embaixo do cartão
local esvaziando = false
local cfg = {}
local aberto = false

local dados = { notas = {}, grupos = {}, arquivo = {}, coresUsadas = {}, coresTarefas = {}, contagemGrupo = {} }

local render
local buscarJira -- definida na seção do Jira; usada antes dela (trocarAba)

local planilha = jiraUi.planilha({
  render = function()
    render()
  end,
  abrirTicket = function(key, dia)
    if dia then
      noctalia.state.set("jira_dias_pre", { dia })
    end
    nav.abrirDetalhe("jira", key)
  end,
})

-- ── configuração e animação ───────────────────────────────────

local function lerConfig()
  cfg = {
    densidade = store.config("densidade", "confortavel"),
    linhas = store.config("linhas_previa", 2),
    estilo = store.config("estilo_cor", "ambos"),
    atalhos = store.config("mostrar_atalhos", true),
    abrirEm = store.config("abrir_em", "ultima"),
    som = store.config("som_concluir", false),
    confirmar = store.config("confirmar_exclusao", true),
  }
  anim.configurar(store.config("animacoes", true), store.config("velocidade_animacao", "normal"), function()
    panel.setNeedsFrameTick(true)
  end)
end

-- ── dados ─────────────────────────────────────────────────────

local function normalizar(s)
  s = (s or ""):lower()
  for de, para in pairs({ ["á"] = "a", ["à"] = "a", ["â"] = "a", ["ã"] = "a", ["é"] = "e", ["ê"] = "e", ["í"] = "i", ["ó"] = "o", ["ô"] = "o", ["õ"] = "o", ["ú"] = "u", ["ç"] = "c" }) do
    s = s:gsub(de, para)
  end
  return s
end

local function bate(texto, q)
  return q == "" or normalizar(texto):find(q, 1, true) ~= nil
end

local function chaveItem(it)
  if it.tipo == "nota" then
    return "n:" .. it.nota.arquivo
  elseif it.tipo == "tarefa" then
    return "t:" .. it.tarefa.id
  elseif it.tipo == "arquivo" then
    return "a:" .. it.item.id
  elseif it.tipo == "jira" then
    return "j:" .. it.issue.key
  end
  return it.tipo
end

local function itemEscolhido()
  return itens[escolhido]
end

local function montarItens()
  local manter = itemEscolhido() and chaveItem(itemEscolhido()) or noctalia.state.get("escolhido")
  itens = {}
  local q = normalizar(store.aparar(consulta))
  if aba == "notas" then
    dados.coresUsadas = {}
    local usadas = {}
    for _, n in ipairs(dados.notas) do
      if n.cor and not usadas[n.cor] then
        usadas[n.cor] = true
      end
    end
    for _, c in ipairs(tema.cores) do
      if usadas[c.id] then
        table.insert(dados.coresUsadas, c.id)
      end
    end
    dados.usadas = usadas
    if q ~= "" then
      table.insert(itens, { tipo = "criar" })
    end
    local porDia = store.preferencia("notas_modo", "cartoes") == "dia"
    local pelaEdicao = store.preferencia("notas_dia_por", "criacao") == "edicao"
    local notasVisiveis = {}
    for _, n in ipairs(dados.notas) do
      if (filtroCor == nil or n.cor == filtroCor) and (not soFixadas or n.fixada) and (bate(n.titulo, q) or bate(n.subtitulo, q)) then
        local quando = pelaEdicao and n.mtime or (n.criada or n.mtime)
        table.insert(notasVisiveis, { tipo = "nota", nota = n, quando = quando, dia = os.date("%Y-%m-%d", quando) })
      end
    end
    dados.contagemDia = {}
    if porDia then
      -- Mais recente primeiro; dentro do dia, pela hora
      table.sort(notasVisiveis, function(a, b)
        if a.quando ~= b.quando then
          return a.quando > b.quando
        end
        return a.nota.arquivo < b.nota.arquivo
      end)
      for _, it in ipairs(notasVisiveis) do
        dados.contagemDia[it.dia] = (dados.contagemDia[it.dia] or 0) + 1
      end
    end
    for _, it in ipairs(notasVisiveis) do
      table.insert(itens, it)
    end
  elseif aba == "tarefas" then
    if q ~= "" then
      table.insert(itens, { tipo = "adicionar" })
    end
    local usadas = {}
    dados.contagemGrupo = {}
    for gi, g in ipairs(dados.grupos) do
      local n = 0
      for _, t in ipairs(g.tarefas) do
        if t.cor then
          usadas[t.cor] = true
        end
        if (filtroPrioridade == nil or (t.prioridade or 4) == filtroPrioridade) and (filtroCorTarefa == nil or t.cor == filtroCorTarefa) then
          table.insert(itens, { tipo = "tarefa", tarefa = t, grupo = gi })
          n += 1
        end
      end
      dados.contagemGrupo[gi] = n
    end
    dados.coresTarefas = {}
    for _, c in ipairs(tema.cores) do
      if usadas[c.id] then
        table.insert(dados.coresTarefas, c.id)
      end
    end
  elseif aba == "jira" and jiraSub == "horas" then
    -- planilha: sem itens de lista (navegação pelo mouse)
  elseif aba == "jira" then
    for _, issue in ipairs(jiraLista or {}) do
      if bate(issue.key, q) or bate(issue.resumo, q) then
        table.insert(itens, { tipo = "jira", issue = issue })
      end
    end
  else
    for _, item in ipairs(dados.arquivo) do
      if (filtroTipo == nil or item.tipo == filtroTipo) and (bate(item.titulo or "", q) or bate(item.subtitulo or "", q)) then
        table.insert(itens, { tipo = "arquivo", item = item })
      end
    end
  end
  escolhido = 1
  -- Busca nova: o primeiro resultado real fica escolhido (Enter abre o melhor)
  if q ~= "" and #itens > 1 and (itens[1].tipo == "criar") then
    escolhido = 2
  end
  if q == "" and manter then
    for i, it in ipairs(itens) do
      if chaveItem(it) == manter then
        escolhido = i
        break
      end
    end
  end
end

local function recarregar()
  store.carregar()
  if aba == "notas" then
    dados.notas = store.notas()
  elseif aba == "tarefas" then
    dados.grupos = store.visao(visao)
  elseif aba == "jira" then
    jiraLista = noctalia.state.get("jira:" .. jiraFiltro)
  else
    dados.arquivo = store.arquivo()
  end
  montarItens()
end

local function marcarEscolhido(novo, anterior)
  local a = itens[anterior]
  local n = itens[novo]
  local function k(it)
    if it == nil then
      return nil
    end
    if it.tipo == "nota" then
      return "sel:n:" .. it.nota.arquivo
    elseif it.tipo == "tarefa" then
      return "sel:t:" .. it.tarefa.id
    elseif it.tipo == "arquivo" then
      return "sel:a:" .. it.item.id
    elseif it.tipo == "jira" then
      return "sel:j:" .. it.issue.key
    end
    return "sel:" .. it.tipo
  end
  if a and k(a) then
    anim.para(k(a), 0, 220)
  end
  if n and k(n) then
    anim.para(k(n), 1, 220)
  end
end

local function escolher(i)
  if #itens == 0 then
    return
  end
  i = math.clamp(i, 1, #itens)
  if i ~= escolhido then
    marcarEscolhido(i, escolhido)
    escolhido = i
    confirmando = nil
    noctalia.state.set("escolhido", chaveItem(itens[i]))
  end
  render()
end

-- Itens entram em cascata (opacidade), ao abrir e ao trocar de aba
local function animarEntrada()
  for i, it in ipairs(itens) do
    local k = "in:" .. chaveItem(it)
    if i <= 14 then
      anim.para(k, 1, 260, 0, (i - 1) * 28)
    else
      anim.fixar(k, 1)
    end
  end
  for i, it in ipairs(itens) do
    local k = chaveItem(it)
    local alvo = i == escolhido and 1 or 0
    if it.tipo == "nota" then
      anim.fixar("sel:n:" .. it.nota.arquivo, alvo)
    elseif it.tipo == "tarefa" then
      anim.fixar("sel:t:" .. it.tarefa.id, alvo)
    elseif it.tipo == "arquivo" then
      anim.fixar("sel:a:" .. it.item.id, alvo)
    elseif it.tipo == "jira" then
      anim.fixar("sel:j:" .. it.issue.key, alvo)
    else
      anim.fixar("sel:" .. k, alvo)
    end
  end
end

-- ── aviso com desfazer ────────────────────────────────────────

local AVISO_MS = 5000

local function avisar(textoAviso, glyph, desfazer)
  aviso = { texto = textoAviso, glyph = glyph, desfazer = desfazer, restante = 1, tempo = 0 }
  aviso.onDesfazer = function()
    if aviso and aviso.desfazer then
      aviso.desfazer()
      aviso = nil
      recarregar()
      render()
    end
  end
  anim.para("aviso", 1, 200, 0)
  panel.setNeedsFrameTick(true)
end

ajustesTela = ajustes.tela({
  render = function()
    render()
  end,
  avisar = function(texto, glyph)
    avisar(texto, glyph)
  end,
})

local function abrirConfig()
  telaConfig = true
  ajustesTela.abrir()
  render()
end

-- ── ações ─────────────────────────────────────────────────────

local function trocarAba(nova)
  if nova == aba then
    return
  end
  aba = nova
  noctalia.state.set("ultima_aba", aba)
  consulta = ""
  escolhendoCor = nil
  campoRev += 1
  confirmando = nil
  esvaziando = false
  kit.animarSegmento("abas", { { id = "notas" }, { id = "tarefas" }, { id = "arquivo" }, { id = "jira" } }, aba)
  recarregar()
  animarEntrada()
  render()
  if aba == "jira" then
    if jiraSub == "horas" then
      planilha.carregar(false)
      render()
    else
      buscarJira(false)
    end
  end
end

local function trocarVisao(nova)
  visao = nova
  noctalia.state.set("ultima_visao", visao)
  kit.animarSegmento("visoes", VISOES, visao)
  recarregar()
  animarEntrada()
  render()
end

local function novaNota(titulo)
  local nome = store.criarNota(titulo or "", "", filtroCor)
  if nome then
    nav.abrirDetalhe("nota", nome, true)
  end
end

local function adicionarTarefa()
  local r = quickadd.interpretar(consulta)
  if store.aparar(r.titulo) == "" then
    return
  end
  if visao == "concluidas" then
    trocarVisao("todas")
  end
  local t = store.adicionarTarefa(r)
  consulta = ""
  campoRev += 1
  recarregar()
  anim.para("in:t:" .. t.id, 1, 320, 0)
  -- Mostra onde ela foi parar se a visão atual não a inclui
  local visivel = false
  for _, it in ipairs(itens) do
    if it.tipo == "tarefa" and it.tarefa.id == t.id then
      visivel = true
    end
  end
  if visivel then
    avisar("Tarefa adicionada", "circle-check")
  else
    local onde = t.data and ("para " .. datas.rotulo(t.data, t.hora)) or "em Todas"
    avisar("Tarefa adicionada " .. onde, "calendar-event")
  end
  render()
end

local function concluir(t)
  if concluindo[t.id] then
    return
  end
  if t.feita then
    store.concluirTarefa(t.id, false)
    anim.fixar("chk:" .. t.id, 0)
    recarregar()
    render()
    return
  end
  concluindo[t.id] = true
  anim.para("chk:" .. t.id, 1, 220, 0)
  if cfg.som then
    noctalia.sound.play("concluir")
  end
  render()
  anim.depois(420, function()
    saindo[t.id] = true
    anim.para("out:" .. t.id, 0, 240, 1)
    anim.depois(260, function()
      local dataAntes = t.data
      local _, proxima = store.concluirTarefa(t.id, true)
      concluindo[t.id] = nil
      saindo[t.id] = nil
      anim.fixar("out:" .. t.id, 1)
      recarregar()
      anim.para("in:t:" .. t.id, 1, 260, 0)
      if proxima then
        -- Repete: não fecha, vai para a próxima data (o check volta vazio)
        anim.fixar("chk:" .. t.id, 0)
        avisar("Feita! Próxima: " .. datas.rotulo(proxima, t.hora), "repeat", function()
          store.atualizarTarefa(t.id, { data = dataAntes or false })
        end)
      else
        avisar("Tarefa concluída", "circle-check", function()
          store.concluirTarefa(t.id, false)
          anim.fixar("chk:" .. t.id, 0)
        end)
      end
      render()
    end)
  end)
end

local function apagarItem(it)
  if it == nil then
    return
  end
  if it.tipo == "nota" then
    local tipo, desfazer = store.apagarNota(it.nota.arquivo)
    if tipo then
      avisar(tipo == "arquivada" and "Nota movida para o Arquivo" or "Nota vazia apagada", tipo == "arquivada" and "archive" or "trash", desfazer)
    end
  elseif it.tipo == "tarefa" then
    local tipo, desfazer = store.apagarTarefa(it.tarefa.id)
    if tipo then
      avisar(tipo == "arquivada" and "Tarefa movida para o Arquivo" or "Tarefa apagada", tipo == "arquivada" and "archive" or "trash", desfazer)
    end
  elseif it.tipo == "arquivo" then
    if cfg.confirmar and confirmando ~= it.item.id then
      confirmando = it.item.id
      render()
      return
    end
    store.apagarDeVez(it.item.id)
    confirmando = nil
    avisar("Apagada para sempre", "trash-x")
  end
  local pos = escolhido
  recarregar()
  escolher(math.min(pos, #itens))
end

local function restaurar(it)
  local r = store.restaurar(it.item.id)
  if r then
    avisar(it.item.tipo == "nota" and "Nota restaurada" or "Tarefa restaurada", "arrow-back-up")
  end
  local pos = escolhido
  recarregar()
  escolher(math.min(pos, #itens))
end

local function abrirItem(it)
  if it == nil then
    return
  end
  if it.tipo == "nota" then
    nav.abrirDetalhe("nota", it.nota.arquivo)
  elseif it.tipo == "tarefa" then
    nav.abrirDetalhe("tarefa", it.tarefa.id)
  elseif it.tipo == "criar" then
    novaNota(consulta)
  elseif it.tipo == "adicionar" then
    adicionarTarefa()
  elseif it.tipo == "arquivo" then
    restaurar(it)
  elseif it.tipo == "jira" then
    noctalia.state.set("jira_issue:" .. it.issue.key, it.issue)
    nav.abrirDetalhe("jira", it.issue.key)
  end
end

local function alternarFixada(it)
  if it and it.tipo == "nota" then
    local fixada = store.alternarFixada(it.nota.arquivo)
    avisar(fixada and "Nota fixada no topo" or "Nota desafixada", fixada and "pinned" or "pinned-off")
    recarregar()
    render()
  end
end

-- ── Jira ──────────────────────────────────────────────────────

local JIRA_VALIDADE = 60 -- segundos até buscar de novo ao voltar para a aba

function buscarJira(forcar)
  if not jira.configurado() then
    jiraErro = "semconfig"
    render()
    return
  end
  local idade = os.time() - (noctalia.state.get("jira_quando:" .. jiraFiltro) or 0)
  if not forcar and jiraLista ~= nil and idade < JIRA_VALIDADE then
    return
  end
  local filtro = jira.filtro(jiraFiltro)
  local pedido = jiraFiltro
  jiraCarregando = true
  jiraErro = nil
  render()
  jira.buscarFiltro(filtro.id, function(lista, erro)
    if pedido ~= jiraFiltro then
      return
    end
    jiraCarregando = false
    if lista then
      jiraLista = lista
      noctalia.state.set("jira:" .. pedido, lista)
      noctalia.state.set("jira_quando:" .. pedido, os.time())
      if aba == "jira" then
        local primeira = #itens == 0
        montarItens()
        if primeira then
          animarEntrada()
        end
      end
    else
      jiraErro = erro
    end
    render()
  end, jiraLimite)
  if jiraEu == nil then
    jira.eu(function(dadosEu)
      if dadosEu and dadosEu.displayName then
        jiraEu = dadosEu.displayName
        render()
      end
    end)
  end
end

local function trocarSubJira(id)
  jiraSub = id
  noctalia.state.set("jira_sub", id)
  kit.animarSegmento("jsub", { { id = "tickets" }, { id = "horas" } }, id)
  montarItens()
  animarEntrada()
  if id == "horas" then
    planilha.carregar(false)
  else
    buscarJira(false)
  end
  render()
end

local function trocarFiltroJira(id)
  jiraLimite = nil
  jiraFiltro = id
  noctalia.state.set("jira_filtro", id)
  jiraLista = noctalia.state.get("jira:" .. id)
  jiraErro = nil
  montarItens()
  animarEntrada()
  render()
  buscarJira(false)
end

local function abrirChaveJira(texto)
  local key = store.aparar(texto):upper()
  if key:match("^%u[%u%d]*%-%d+$") then
    nav.abrirDetalhe("jira", key)
    return true
  end
  return false
end

local function alternarCronometro(issue)
  if not jira.cronometroLigado() then
    return
  end
  local c = jira.cronometro()
  if c and c.key == issue.key then
    local r = jira.pararCronometro()
    if r then
      noctalia.state.set("jira_issue:" .. issue.key, issue)
      nav.abrirDetalhe("jira", issue.key, false, r.segundos)
    end
    return
  end
  if c then
    jira.descartarCronometro()
  end
  jira.iniciarCronometro(issue)
  panel.setWantsSecondTicks(true)
  avisar("Cronômetro rodando em " .. issue.key, "player-play")
  render()
end

local function faixaCronometro()
  local c = jira.cronometro()
  if c == nil then
    return nil
  end
  return ui.row({ key = "cron", gap = 10, align = "center", paddingH = 12, paddingV = 8, radius = 14, fill = tema.alfa("#f0606a", 0.14), border = tema.alfa("#f0606a", 0.45), borderWidth = 1, onClick = function()
    nav.abrirDetalhe("jira", c.key)
  end }, {
    ui.glyph({ key = "cron-g", name = "player-play", size = 15, color = "#f0606a" }),
    ui.column({ key = "cron-c", gap = 0, flexGrow = 1 }, {
      ui.label({ key = "cron-t", text = c.key .. "  ·  " .. jira.relogio(os.time() - c.inicio), fontSize = 13, fontWeight = "bold" }),
      ui.label({ key = "cron-s", text = c.resumo or "", fontSize = 11, color = "on_surface_variant", maxLines = 1 }),
    }),
    ui.button({ key = "cron-parar", text = "Parar", glyph = "player-stop", variant = "destructive", controlSize = "sm", onClick = function()
      local r = jira.pararCronometro()
      if r then
        nav.abrirDetalhe("jira", r.key, false, r.segundos)
      end
    end }),
  })
end

-- Chips dos filtros do Jira, quebrando em duas linhas quando não cabem
local function filtrosJira()
  if not jira.configurado() then
    return nil
  end
  local sub = kit.segmentado("jsub", {
    { id = "tickets", texto = "Tickets", glyph = "list" },
    { id = "horas", texto = "Horas", glyph = "table" },
  }, jiraSub, trocarSubJira)
  if jiraSub == "horas" then
    return sub
  end
  local itensF = {}
  for _, f in ipairs(jira.filtros()) do
    table.insert(itensF, {
      no = kit.chip("jf-" .. f.id, { glyph = f.glyph, texto = f.texto, ativo = jiraFiltro == f.id, onClick = function()
        trocarFiltroJira(f.id)
      end }),
      largura = 30 + 6.5 * utf8.len(f.texto),
    })
  end
  local linhas, atual, usado = {}, {}, 0
  for _, it in ipairs(itensF) do
    local w = it.largura + (#atual > 0 and 6 or 0)
    if usado + w > 404 - 36 and #atual > 0 then
      table.insert(linhas, atual)
      atual, usado = {}, 0
      w = it.largura
    end
    table.insert(atual, it.no)
    usado += w
  end
  table.insert(linhas, atual)
  -- botão de atualizar no fim da última linha
  local ultima = linhas[#linhas]
  table.insert(ultima, ui.spacer({ key = "jf-esp", flexGrow = 1 }))
  table.insert(ultima, kit.chip("jf-atualizar", { glyph = jiraCarregando and "loader" or "refresh", tooltip = "Atualizar (Ctrl+R)", onClick = function()
    buscarJira(true)
  end }))
  local rows = { sub }
  for i, l in ipairs(linhas) do
    table.insert(rows, ui.row({ key = "jfl-" .. i, gap = 6, align = "center" }, l))
  end
  -- Qual sprint a "Minha sprint" está mostrando (a ativa mais recente do quadro)
  local sprint = jiraFiltro == "sprint" and jira.sprintEmCache() or nil
  if sprint then
    local a, m, d = sprint.fim:match("^(%d+)-(%d+)-(%d+)$")
    local fim = d and (" · até " .. tonumber(d) .. " " .. datas.meses[tonumber(m)]) or ""
    table.insert(rows, ui.row({ key = "jf-sprint", gap = 6, align = "center", paddingH = 4 }, {
      ui.glyph({ key = "jf-sprint-g", name = "target", size = 13, color = "on_surface_variant" }),
      ui.label({ key = "jf-sprint-t", text = sprint.nome .. fim, fontSize = 12, color = "on_surface_variant", maxLines = 1 }),
    }))
  end
  return ui.column({ key = "filtros-j", gap = 8 }, rows)
end

-- ── telas ─────────────────────────────────────────────────────

local function cabecalho()
  local titulos = { notas = "Notas", tarefas = "Tarefas", arquivo = "Notas antigas", jira = "Jira" }
  local sub
  if aba == "notas" then
    sub = datas.extenso()
  elseif aba == "tarefas" then
    local n, atrasadas = store.contarHoje()
    if n == 0 then
      sub = "Nada pendente para hoje"
    elseif atrasadas > 0 then
      sub = n .. (n == 1 and " tarefa" or " tarefas") .. " para hoje · " .. atrasadas .. " atrasada" .. (atrasadas == 1 and "" or "s")
    else
      sub = n .. (n == 1 and " tarefa para hoje" or " tarefas para hoje")
    end
  elseif aba == "jira" then
    local c = jira.config()
    local hoje = jira.totalDia()
    sub = (jiraEu or c.host)
    if hoje > 0 then
      sub = sub .. "  ·  hoje: " .. jira.formatarDuracao(hoje) .. " apontadas"
    end
    if jiraCarregando then
      sub = "Atualizando…  ·  " .. sub
    end
  else
    sub = "Só somem de vez quando você apagar daqui"
  end
  local botoes = {}
  if aba == "notas" then
    table.insert(botoes, kit.icone("h-nova", "plus", function()
      novaNota("")
    end, "Nova nota (Ctrl+N) · botão direito: mais opções", "primary", { menu = menus.abridor(menus.novo()) }))
  end
  table.insert(botoes, kit.icone("h-janela", "arrows-maximize", function()
    nav.abrirAba(aba)
  end, "Abrir na janela (Ctrl+O)"))
  table.insert(botoes, kit.icone("h-config", "settings", abrirConfig, "Configurações"))
  table.insert(botoes, kit.icone("h-fechar", "x", function()
    panel.close()
  end, "Fechar (Esc)"))
  return ui.row({ key = "cab", gap = 4, align = "center" }, {
    ui.column({ key = "cab-t", gap = 1, flexGrow = 1 }, {
      ui.label({ key = "cab-titulo", text = titulos[aba], fontSize = 22, fontWeight = "bold" }),
      ui.label({ key = "cab-sub", text = sub, fontSize = 12, color = "on_surface_variant", maxLines = 1 }),
    }),
    ui.row({ key = "cab-b", gap = 2, align = "center" }, botoes),
  })
end

local function abasOpcoes()
  local hoje = store.contarHoje()
  return {
    { id = "notas", texto = "Notas", glyph = "notes" },
    { id = "tarefas", texto = "Tarefas", glyph = "checkbox", contagem = hoje },
    { id = "arquivo", texto = "Arquivo", glyph = "archive", contagem = #store.meta.arquivo },
    { id = "jira", texto = "Jira", glyph = "hexagon-letter-j" },
  }
end

local function campo()
  local placeholder = {
    notas = "Buscar ou criar uma nota…",
    tarefas = "Nova tarefa: “Ligar pro João amanhã 15h p1”",
    arquivo = "Buscar nas notas antigas…",
    jira = "Buscar, ou abrir um ticket: ARCH-123",
  }
  return kit.campo("busca", {
    glyph = aba == "tarefas" and "plus" or "search",
    corIcone = aba == "tarefas" and "primary" or nil,
    valor = consulta,
    rev = aba .. campoRev,
    placeholder = placeholder[aba],
    foco = true,
    destaque = consulta ~= "",
    onChange = function(v)
      consulta = v
      montarItens()
      render()
    end,
    onLimpar = function()
      consulta = ""
      campoRev += 1
      montarItens()
      render()
    end,
  })
end

local NOMES_ORDEM = { recentes = "Editadas recentemente", nome = "Nome (A–Z)", criacao = "Data de criação" }
local ICONES_ORDEM = { recentes = "history", nome = "sort-ascending-letters", criacao = "calendar-plus" }

-- Refaz a lista depois de mexer num filtro (com a entrada em cascata)
local function aplicarFiltro()
  montarItens()
  animarEntrada()
  render()
end

local function chipCor(key, id, ativo, usada, onClick)
  return kit.amostraFiltro(key, id, ativo, usada, onClick, 20)
end

local LARGURA_UTIL = 404 -- largura do conteúdo do painel (440 menos as margens)

local function filtrosNotas()
  -- Itens de cor: as que têm nome viram chip com o nome; as outras, bolinhas.
  -- Cada um leva uma largura estimada para quebrar em duas linhas se precisar.
  local itensCor = {
    { no = kit.chip("fc-todas", { texto = "Todas", ativo = filtroCor == nil and not soFixadas, onClick = function()
      filtroCor, soFixadas = nil, false
      aplicarFiltro()
    end }), largura = 58 },
  }
  local function aoEscolher(id)
    return function()
      filtroCor = filtroCor ~= id and id or nil
      aplicarFiltro()
    end
  end
  for _, c in ipairs(tema.cores) do
    local usada = dados.usadas and dados.usadas[c.id]
    if store.temRotulo(c.id) then
      table.insert(itensCor, { no = kit.chipCor("fc-" .. c.id, c.id, filtroCor == c.id, usada, aoEscolher(c.id)), largura = 46 + 7 * utf8.len(store.rotulo(c.id)) })
    end
  end
  for _, c in ipairs(tema.cores) do
    if not store.temRotulo(c.id) then
      table.insert(itensCor, { no = chipCor("fc-" .. c.id, c.id, filtroCor == c.id, dados.usadas and dados.usadas[c.id], aoEscolher(c.id)), largura = 20 })
    end
  end
  local porDia = store.preferencia("notas_modo", "cartoes") == "dia"
  local ferramentas = {
    kit.chip("fc-modo", { glyph = porDia and "layout-cards" or "calendar", ativo = porDia, tooltip = porDia and "Ver em cartões" or "Ver por dia (Hoje, Ontem, …)", onClick = function()
      store.definirPreferencia("notas_modo", porDia and "cartoes" or "dia")
      recarregar()
      animarEntrada()
      render()
    end }),
  }
  if porDia then
    local pelaEdicao = store.preferencia("notas_dia_por", "criacao") == "edicao"
    table.insert(ferramentas, kit.chip("fc-diapor", { glyph = pelaEdicao and "edit" or "calendar-plus", tooltip = pelaEdicao and "Agrupando pelo dia da última edição — clique para usar a criação" or "Agrupando pelo dia de criação — clique para usar a última edição", onClick = function()
      store.definirPreferencia("notas_dia_por", pelaEdicao and "criacao" or "edicao")
      recarregar()
      animarEntrada()
      render()
    end }))
  end
  local _resto = {
    kit.chip("fc-nomes", { glyph = "tags", ativo = editandoRotulos, tooltip = "Dar nomes às cores (ex.: vermelho = Trabalho)", onClick = function()
      editandoRotulos = not editandoRotulos
      render()
    end }),
  }
  for _, f in ipairs(_resto) do
    table.insert(ferramentas, f)
  end
  table.insert(ferramentas, kit.chip("fc-fix", { glyph = "pinned", ativo = soFixadas, tooltip = soFixadas and "Mostrando só as fixadas" or "Só as fixadas", onClick = function()
    soFixadas = not soFixadas
    aplicarFiltro()
  end }))
  table.insert(ferramentas, kit.chip("fc-importar", { glyph = "file-import", tooltip = "Importar arquivos .md ou .txt como notas", onClick = function()
    -- A janela de escolher arquivos ficaria por baixo do painel
    panel.close()
    arquivos.importar()
  end }))
  local ordem = store.ordemNotas()
  table.insert(ferramentas, kit.chip("fc-ordem", { glyph = ICONES_ORDEM[ordem] or "history", tooltip = "Ordem: " .. (NOMES_ORDEM[ordem] or ordem) .. " — clique para trocar", onClick = function()
    local nova = store.trocarOrdem()
    avisar("Ordem: " .. NOMES_ORDEM[nova], ICONES_ORDEM[nova])
    recarregar()
    animarEntrada()
    render()
  end }))

  local GAP = 6
  local largFerramentas = #ferramentas * 30 + (#ferramentas - 1) * GAP
  local total = 0
  for i, it in ipairs(itensCor) do
    total += it.largura + (i > 1 and GAP or 0)
  end
  local linhas = {}
  if total + GAP + largFerramentas <= LARGURA_UTIL then
    local l = {}
    for _, it in ipairs(itensCor) do
      table.insert(l, it.no)
    end
    table.insert(l, ui.spacer({ key = "fc-esp", flexGrow = 1 }))
    for _, f in ipairs(ferramentas) do
      table.insert(l, f)
    end
    table.insert(linhas, ui.row({ key = "filtros-n1", gap = GAP, align = "center" }, l))
  else
    local l1, l2, usado = {}, {}, 0
    for _, it in ipairs(itensCor) do
      local w = it.largura + (#l1 > 0 and GAP or 0)
      if #l2 == 0 and usado + w <= LARGURA_UTIL then
        table.insert(l1, it.no)
        usado += w
      else
        table.insert(l2, it.no)
      end
    end
    table.insert(l2, ui.spacer({ key = "fc-esp", flexGrow = 1 }))
    for _, f in ipairs(ferramentas) do
      table.insert(l2, f)
    end
    table.insert(linhas, ui.row({ key = "filtros-n1", gap = GAP, align = "center" }, l1))
    table.insert(linhas, ui.row({ key = "filtros-n2", gap = GAP, align = "center" }, l2))
  end
  if editandoRotulos then
    table.insert(linhas, kit.editorRotulos("rotulos", function()
      editandoRotulos = false
      recarregar()
      render()
    end))
  end
  return ui.column({ key = "filtros-n", gap = 8 }, linhas)
end

local function filtrosTarefas()
  if consulta ~= "" then
    local r = quickadd.interpretar(consulta)
    local chips = quickadd.chips(r)
    if #chips == 0 then
      return ui.row({ key = "filtros-qa", gap = 6, align = "center", paddingH = 4 }, {
        ui.glyph({ key = "qa-dica-g", name = "sparkles", size = 13, color = "on_surface_variant" }),
        ui.label({ key = "qa-dica", text = "Dica: “amanhã”, “sexta 9h”, “p1”, “#vermelho”", fontSize = 11, color = "on_surface_variant" }),
      })
    end
    local filhos = {}
    for i, c in ipairs(chips) do
      table.insert(filhos, kit.chip("qa-" .. i, { glyph = c.glyph, texto = c.texto, cor = c.cor, ativo = true }))
    end
    return ui.row({ key = "filtros-qa", gap = 6, align = "center" }, filhos)
  end
  local opcoes = {}
  for _, v in ipairs(VISOES) do
    table.insert(opcoes, { id = v.id, texto = v.texto })
  end
  local linha = {}
  for p = 1, 3 do
    local pr = tema.prioridades[p]
    table.insert(linha, kit.chip("fp-" .. p, {
      glyph = "flag-filled",
      texto = pr.curto,
      cor = pr.hex,
      ativo = filtroPrioridade == p,
      tooltip = "Só prioridade " .. pr.nome:lower(),
      onClick = function()
        filtroPrioridade = filtroPrioridade ~= p and p or nil
        aplicarFiltro()
      end,
    }))
  end
  for _, id in ipairs(dados.coresTarefas) do
    local function escolher()
      filtroCorTarefa = filtroCorTarefa ~= id and id or nil
      aplicarFiltro()
    end
    if store.temRotulo(id) then
      table.insert(linha, kit.chipCor("ft-" .. id, id, filtroCorTarefa == id, true, escolher))
    else
      table.insert(linha, chipCor("ft-" .. id, id, filtroCorTarefa == id, true, escolher))
    end
  end
  table.insert(linha, ui.spacer({ key = "ft-esp", flexGrow = 1 }))
  if filtroPrioridade or filtroCorTarefa then
    table.insert(linha, kit.chip("ft-limpar", { glyph = "x", texto = "Limpar", onClick = function()
      filtroPrioridade, filtroCorTarefa = nil, nil
      aplicarFiltro()
    end }))
  end
  return ui.column({ key = "filtros-t", gap = 8 }, {
    kit.segmentado("visoes", opcoes, visao, trocarVisao),
    ui.row({ key = "filtros-t2", gap = 6, align = "center" }, linha),
  })
end

local function filtrosArquivo()
  if #dados.arquivo == 0 then
    return nil
  end
  local nNotas, nTarefas = 0, 0
  for _, item in ipairs(dados.arquivo) do
    if item.tipo == "nota" then
      nNotas += 1
    else
      nTarefas += 1
    end
  end
  local function chipTipo(id, glyph, texto)
    return kit.chip("fa-" .. (id or "tudo"), { glyph = glyph, texto = texto, ativo = filtroTipo == id, onClick = function()
      filtroTipo = id
      aplicarFiltro()
    end })
  end
  local filhos = {
    chipTipo(nil, nil, "Tudo  " .. #dados.arquivo),
    chipTipo("nota", "notes", "Notas  " .. nNotas),
    chipTipo("tarefa", "checkbox", "Tarefas  " .. nTarefas),
    ui.spacer({ key = "fa-esp", flexGrow = 1 }),
  }
  if esvaziando then
    table.insert(filhos, ui.button({ key = "arq-sim", text = "Apagar tudo?", variant = "destructive", controlSize = "sm", onClick = function()
      store.esvaziarArquivo()
      esvaziando = false
      avisar("Arquivo esvaziado", "trash-x")
      recarregar()
      render()
    end }))
    table.insert(filhos, kit.icone("arq-nao", "x", function()
      esvaziando = false
      render()
    end, "Cancelar"))
  else
    table.insert(filhos, kit.icone("arq-esvaziar", "trash-x", function()
      esvaziando = true
      render()
    end, "Esvaziar o arquivo (apaga tudo para sempre)"))
  end
  return ui.row({ key = "filtros-a", gap = 4, align = "center" }, filhos)
end

local function filtros()
  if aba == "notas" then
    return filtrosNotas()
  elseif aba == "tarefas" then
    return filtrosTarefas()
  elseif aba == "jira" then
    return filtrosJira()
  end
  return filtrosArquivo()
end

local function linhaEspecial(it, i)
  local esc = i == escolhido
  if it.tipo == "criar" then
    return ui.row({
      key = "item-" .. i,
      gap = 12,
      align = "center",
      paddingV = 12,
      paddingH = 14,
      radius = 14,
      fill = esc and "primary/0.16" or "on_surface/0.035",
      border = esc and "primary/0.55" or "outline/0.2",
      borderWidth = 1,
      onClick = function()
        novaNota(consulta)
      end,
      onHover = function(estado)
        if estado == "true" then
          escolher(i)
        end
      end,
    }, {
      ui.column({ key = "criar-ic", width = 30, height = 30, radius = 15, align = "center", justify = "center", fill = "primary" }, {
        ui.glyph({ key = "criar-g", name = "plus", size = 16, color = "on_primary" }),
      }),
      ui.column({ key = "criar-c", gap = 1, flexGrow = 1 }, {
        ui.label({ key = "criar-t", text = "Criar nota “" .. store.aparar(consulta) .. "”", fontSize = 14, fontWeight = "semibold", maxLines = 1 }),
        ui.label({ key = "criar-s", text = "Enter para criar e começar a escrever", fontSize = 12, color = "on_surface_variant" }),
      }),
    })
  end
  -- adicionar tarefa
  local r = quickadd.interpretar(consulta)
  return ui.row({
    key = "item-" .. i,
    gap = 12,
    align = "center",
    paddingV = 12,
    paddingH = 14,
    radius = 14,
    fill = esc and "primary/0.16" or "on_surface/0.035",
    border = esc and "primary/0.55" or "outline/0.2",
    borderWidth = 1,
    onClick = adicionarTarefa,
    onHover = function(estado)
      if estado == "true" then
        escolher(i)
      end
    end,
  }, {
    kit.checkbox("nova", r.prioridade, false, adicionarTarefa),
    ui.column({ key = "add-c", gap = 1, flexGrow = 1 }, {
      ui.label({ key = "add-t", text = store.aparar(r.titulo) ~= "" and r.titulo or "…", fontSize = 14, fontWeight = "semibold", maxLines = 2 }),
      ui.label({ key = "add-s", text = "Enter para adicionar", fontSize = 12, color = "on_surface_variant" }),
    }),
  })
end

local function hoverEscolhe(i)
  return function(estado)
    if estado == "true" then
      escolher(i)
    end
  end
end

-- Gaveta de cor (aberta pelo "Mudar cor…" do botão direito) logo embaixo do cartão
local function gavetaCorDe(filhos, chave, atual)
  if escolhendoCor ~= chave then
    return
  end
  local tipo, id = chave:match("^(%a):(.+)$")
  table.insert(filhos, kit.gavetaCor(chave, atual, function(cor)
    if tipo == "n" then
      store.definirCor(id, cor)
    else
      store.atualizarTarefa(id, { cor = cor or false })
    end
    avisar(cor and ("Cor: " .. store.rotulo(cor)) or "Sem cor", "palette")
    escolhendoCor = nil
    recarregar()
    render()
  end, function()
    escolhendoCor = nil
    render()
  end))
end

local function lista()
  if aba == "jira" and jiraSub == "horas" and jira.configurado() then
    return ui.scroll({ key = "lista-jira-horas", flexGrow = 1 }, {
      planilha.arvore({ largura = 404, filtro = store.aparar(consulta) }),
    })
  end
  local filhos = {}
  local grupoAtual = nil
  for i, it in ipairs(itens) do
    local k = chaveItem(it)
    local entrada = anim.valor("in:" .. k, 1)
    local esc = i == escolhido
    if it.tipo == "criar" or it.tipo == "adicionar" then
      table.insert(filhos, linhaEspecial(it, i))
    elseif it.tipo == "nota" and store.preferencia("notas_modo", "cartoes") == "dia" then
      local n = it.nota
      if it.dia ~= grupoAtual then
        grupoAtual = it.dia
        table.insert(filhos, ui.row({ key = "dia-" .. it.dia, gap = 8, align = "center", paddingH = 4, paddingV = 4 }, {
          ui.label({ key = "dia-t-" .. it.dia, text = datas.rotuloDia(it.dia), fontSize = 13, fontWeight = "semibold", color = it.dia == datas.hoje() and "primary" or "on_surface" }),
          ui.box({ key = "dia-l-" .. it.dia, height = 1, flexGrow = 1, fill = "outline/0.2" }),
          ui.label({ key = "dia-n-" .. it.dia, text = tostring(dados.contagemDia[it.dia] or ""), fontSize = 11, color = "on_surface_variant" }),
        }))
      end
      local realceD = anim.valor("sel:n:" .. n.arquivo, esc and 1 or 0)
      table.insert(filhos, kit.sobreposto("sobd-" .. n.arquivo, kit.linhaNotaDia(n, {
        escolhido = esc,
        entrada = entrada,
        linhas = cfg.linhas,
        quando = it.quando,
        onClick = function()
          nav.abrirDetalhe("nota", n.arquivo)
        end,
        onHover = hoverEscolhe(i),
        acoes = {
          kit.icone("fxd-" .. n.arquivo, n.fixada and "pinned-off" or "pin", function()
            alternarFixada(it)
          end, n.fixada and "Desafixar (Ctrl+P)" or "Fixar no topo (Ctrl+P)", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.nota, n) }),
          kit.icone("apd-" .. n.arquivo, "archive", function()
            apagarItem(it)
          end, "Apagar (Del)", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.nota, n) }),
        },
      }), kit.ALTURA_NOTA_DIA, {
        onClick = function()
          nav.abrirDetalhe("nota", n.arquivo)
        end,
        onRightClick = menus.abridorDe(menus.nota, n),
        onHover = hoverEscolhe(i),
        direita = kit.livreGaveta(2, realceD, 12),
      }))
      gavetaCorDe(filhos, "n:" .. n.arquivo, n.cor)
    elseif it.tipo == "nota" then
      local n = it.nota
      local altura = kit.alturaCartaoNota(cfg.densidade, cfg.linhas)
      local realce = anim.valor("sel:n:" .. n.arquivo, esc and 1 or 0)
      table.insert(filhos, kit.sobreposto("sob-" .. n.arquivo, kit.cartaoNota(n, {
        altura = altura,
        escolhido = esc,
        entrada = entrada,
        estilo = cfg.estilo,
        linhas = cfg.linhas,
        densidade = cfg.densidade,
        onClick = function()
          nav.abrirDetalhe("nota", n.arquivo)
        end,
        onHover = hoverEscolhe(i),
        acoes = {
          kit.icone("fx-" .. n.arquivo, n.fixada and "pinned-off" or "pin", function()
            alternarFixada(it)
          end, n.fixada and "Desafixar (Ctrl+P)" or "Fixar no topo (Ctrl+P)", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.nota, n) }),
          kit.icone("ap-" .. n.arquivo, "archive", function()
            apagarItem(it)
          end, "Apagar (Del) — vai para o Arquivo se tiver texto", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.nota, n) }),
        },
      }), altura, {
        onClick = function()
          nav.abrirDetalhe("nota", n.arquivo)
        end,
        onRightClick = menus.abridorDe(menus.nota, n),
        onHover = hoverEscolhe(i),
        direita = kit.livreGaveta(2, realce, tema.medidas(cfg.densidade).padCartaoH),
      }))
      gavetaCorDe(filhos, "n:" .. n.arquivo, n.cor)
    elseif it.tipo == "tarefa" then
      local t = it.tarefa
      if it.grupo ~= grupoAtual then
        grupoAtual = it.grupo
        local g = dados.grupos[it.grupo]
        table.insert(filhos, ui.row({ key = "g-" .. visao .. it.grupo, paddingV = 2 }, {
          kit.secao("gs-" .. visao .. it.grupo, kit.maiusculas(g.titulo) .. "  ·  " .. (dados.contagemGrupo[it.grupo] or #g.tarefas), g.cor),
        }))
      end
      local alturaT = kit.alturaTarefa(t, { densidade = cfg.densidade, linhas = cfg.linhas })
      local realceT = anim.valor("sel:t:" .. t.id, esc and 1 or 0)
      table.insert(filhos, kit.sobreposto("sobt-" .. t.id, kit.linhaTarefa(t, {
        altura = alturaT,
        escolhido = esc,
        entrada = entrada,
        saida = anim.valor("out:" .. t.id, 1),
        concluindo = concluindo[t.id],
        linhas = cfg.linhas,
        densidade = cfg.densidade,
        onClick = function()
          nav.abrirDetalhe("tarefa", t.id)
        end,
        onHover = hoverEscolhe(i),
        onConcluir = function()
          concluir(t)
        end,
        acoes = {
          kit.icone("ta-" .. t.id, "trash", function()
            apagarItem(it)
          end, "Apagar (Del) · botão direito: mais ações", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.tarefa, t) }),
        },
      }), alturaT, {
        onClick = function()
          nav.abrirDetalhe("tarefa", t.id)
        end,
        onRightClick = menus.abridorDe(menus.tarefa, t),
        onHover = hoverEscolhe(i),
        esquerda = kit.livreCheckbox(cfg.densidade),
        direita = kit.livreGaveta(1, realceT, tema.medidas(cfg.densidade).padCartaoH - 2),
      }))
      gavetaCorDe(filhos, "t:" .. t.id, t.cor)
    elseif it.tipo == "jira" then
      local issue = it.issue
      local c = jira.cronometro()
      local rodando = c and c.key == issue.key
      local alturaJ = jiraUi.alturaCartao(issue)
      local realceJ = anim.valor("sel:j:" .. issue.key, esc and 1 or 0)
      local nAcoes = jira.cronometroLigado() and 3 or 2
      table.insert(filhos, kit.sobreposto("sobj-" .. issue.key, jiraUi.cartao(issue, {
        altura = alturaJ,
        escolhido = esc,
        entrada = entrada,
        cronometro = rodando and c or nil,
        onClick = function()
          abrirItem(it)
        end,
        onHover = hoverEscolhe(i),
        acoes = (function()
          local a = {}
          if jira.cronometroLigado() then
            table.insert(a, kit.icone("jcr-b-" .. issue.key, rodando and "player-stop" or "player-play", function()
              alternarCronometro(issue)
            end, rodando and "Parar o cronômetro e apontar" or "Iniciar cronômetro", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.jira, issue) }))
          end
          table.insert(a, kit.icone("jap-" .. issue.key, "clock-edit", function()
            abrirItem(it)
          end, "Apontar horas (Enter) · botão direito: mais ações", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.jira, issue) }))
          table.insert(a, kit.icone("jab-" .. issue.key, "external-link", function()
            jira.abrirNoNavegador(issue.key)
          end, "Abrir no navegador", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.jira, issue) }))
          return a
        end)(),
      }), alturaJ, {
        onClick = function()
          abrirItem(it)
        end,
        onRightClick = menus.abridorDe(menus.jira, issue),
        onHover = hoverEscolhe(i),
        direita = kit.livreGaveta(nAcoes, realceJ, 12),
      }))
    else
      local item = it.item
      local acoes
      if confirmando == item.id then
        acoes = {
          ui.button({ key = "ac-sim-" .. item.id, text = "Apagar", variant = "destructive", controlSize = "sm", onClick = function()
            apagarItem(it)
          end }),
          kit.icone("ac-nao-" .. item.id, "x", function()
            confirmando = nil
            render()
          end, "Cancelar"),
        }
      else
        acoes = {
          kit.icone("ar-" .. item.id, "arrow-back-up", function()
            restaurar(it)
          end, "Restaurar (Enter)", "ghost", { menu = menus.abridorDe(menus.arquivo, item) }),
          kit.icone("ad-" .. item.id, "trash-x", function()
            apagarItem(it)
          end, "Apagar para sempre (Del)", "ghost", { menu = menus.abridorDe(menus.arquivo, item) }),
        }
      end
      local alturaA = kit.alturaArquivo(math.max(1, math.min(cfg.linhas, 2)))
      local realceA = anim.valor("sel:a:" .. item.id, esc and 1 or 0)
      table.insert(filhos, kit.sobreposto("soba-" .. item.id, kit.itemArquivo(item, {
        altura = alturaA,
        escolhido = esc,
        entrada = entrada,
        larguraAcoes = confirmando == item.id and 118 or nil,
        linhas = math.max(1, math.min(cfg.linhas, 2)),
        onHover = hoverEscolhe(i),
        acoes = acoes,
      }), alturaA, {
        onClick = function() end,
        onRightClick = menus.abridorDe(menus.arquivo, item),
        onHover = hoverEscolhe(i),
        direita = kit.livreGaveta(2, realceA, 12, confirmando == item.id and 118 or nil),
      }))
    end
  end

  if #itens == 0 then
    if aba == "notas" then
      if filtroCor or consulta ~= "" then
        table.insert(filhos, kit.vazio("vazio", "search", "Nada encontrado", "Tente outra palavra ou cor."))
      else
        table.insert(filhos, kit.vazio("vazio", "notes", "Nenhuma nota ainda", "Digite um título acima e aperte Enter, ou use o botão +.", {
          texto = "Nova nota",
          glyph = "plus",
          onClick = function()
            novaNota("")
          end,
        }))
      end
    elseif aba == "tarefas" then
      local msgs = {
        hoje = { "sun", "Dia livre!", "Nada para hoje. Escreva acima para adicionar uma tarefa." },
        agenda = { "clock", "Nada com horário hoje", "Ex.: “Tomar remédio às 10h e 12h todo dia” cria dois lembretes diários." },
        embreve = { "calendar-week", "Nada agendado", "Tarefas com data futura aparecem aqui, por dia." },
        todas = { "inbox", "Tudo em dia", "Nenhuma tarefa pendente." },
        concluidas = { "circle-check", "Nada concluído ainda", "As tarefas feitas ficam guardadas aqui." },
      }
      local mm = msgs[visao]
      table.insert(filhos, kit.vazio("vazio-" .. visao, mm[1], mm[2], mm[3]))
    elseif aba == "jira" then
      if jiraErro == "semconfig" or jiraErro == "semchave" or not jira.configurado() then
        table.insert(filhos, jiraUi.configurar("jira-config", jira.configurado() and "semchave" or "semconfig", function()
          jira.esquecerToken()
          buscarJira(true)
        end, abrirConfig))
      elseif jiraErro then
        table.insert(filhos, kit.vazio("jira-erro", "alert-triangle", "Não deu para falar com o Jira", jiraErro, { texto = "Tentar de novo", glyph = "refresh", onClick = function()
          buscarJira(true)
        end }))
      elseif jiraLista == nil or jiraCarregando then
        table.insert(filhos, jiraUi.esqueleto("jira-esq", 4))
      elseif consulta ~= "" then
        table.insert(filhos, kit.vazio("jira-nada", "search", "Nada neste filtro", "Enter com uma chave (ex.: ARCH-123) abre o ticket direto."))
      else
        local f = jira.filtro(jiraFiltro)
        table.insert(filhos, kit.vazio("jira-vazio-" .. jiraFiltro, f.glyph, "Nada em “" .. f.texto .. "”", "Tente outro filtro acima."))
      end
    else
      table.insert(filhos, kit.vazio("vazio-arq", "archive", "Arquivo vazio", "Notas apagadas que tinham texto ficam guardadas aqui até você apagar de vez."))
    end
  end

  local revela = itens[escolhido] and ("item-" .. escolhido) or nil
  if itens[escolhido] then
    local it = itens[escolhido]
    if it.tipo == "nota" then
      revela = (store.preferencia("notas_modo", "cartoes") == "dia" and "notad-" or "nota-") .. it.nota.arquivo
    elseif it.tipo == "tarefa" then
      revela = "tarefa-" .. it.tarefa.id
    elseif it.tipo == "arquivo" then
      revela = "arq-" .. it.item.id
    elseif it.tipo == "jira" then
      revela = "jira-" .. it.issue.key
    end
  end
  local props = { key = "lista-" .. aba, flexGrow = 1, gap = tema.medidas(cfg.densidade).gapLista, revealKey = revela }
  if aba == "jira" then
    -- Rolou até o fim e a lista veio cheia: busca mais tickets
    props.onScroll = function(pos, max)
      pos, max = tonumber(pos) or 0, tonumber(max) or 0
      local limite = jiraLimite or jira.config().max or 30
      if max > 0 and pos >= max - 40 and not jiraCarregando and jiraLista and #jiraLista >= limite and limite < 100 then
        jiraLimite = math.min(100, limite + 30)
        avisar("Carregando mais tickets…", "loader")
        buscarJira(true)
      end
    end
  end
  return ui.scroll(props, filhos)
end

local function rodape()
  if not cfg.atalhos then
    return nil
  end
  local itensAtalho
  if aba == "notas" then
    itensAtalho = { { "↑↓", "navegar" }, { "Enter", "abrir" }, { "Del", "apagar" }, { "Ctrl+N", "nova" }, { "Ctrl+P", "fixar" } }
  elseif aba == "tarefas" then
    itensAtalho = { { "↑↓", "navegar" }, { "Enter", "abrir/adicionar" }, { "Ctrl+Enter", "concluir" }, { "Del", "apagar" } }
  elseif aba == "jira" then
    itensAtalho = { { "↑↓", "navegar" }, { "Enter", "abrir/apontar" }, { "Ctrl+R", "atualizar" }, { "Ctrl+4", "Jira" } }
  else
    itensAtalho = { { "↑↓", "navegar" }, { "Enter", "restaurar" }, { "Del", "apagar de vez" } }
  end
  return kit.atalhos("atalhos", itensAtalho)
end

local function renderConfig()
  local filhos = {
    ui.row({ key = "cfg-cab", gap = 6, align = "center" }, {
      ui.row({ key = "cfg-voltar", gap = 6, align = "center", paddingH = 8, paddingV = 6, radius = 10, fill = "on_surface/0.05", tooltip = "Voltar", onClick = function()
        telaConfig = false
        lerConfig()
        store.configurar()
        recarregar()
        animarEntrada()
        render()
      end }, {
        ui.glyph({ key = "cfg-voltar-g", name = "arrow-left", size = 15, color = "on_surface_variant" }),
        ui.label({ key = "cfg-voltar-t", text = "Voltar", fontSize = 13, fontWeight = "medium", color = "on_surface_variant" }),
      }),
      ui.label({ key = "cfg-titulo", text = "Configurações", fontSize = 20, fontWeight = "bold", flexGrow = 1 }),
      kit.icone("cfg-fechar", "x", function()
        panel.close()
      end, "Fechar (Esc)"),
    }),
    ui.scroll({ key = "cfg-scroll", flexGrow = 1 }, { ajustesTela.arvore() }),
  }
  local a = kit.aviso("aviso", aviso)
  if a then
    table.insert(filhos, a)
  end
  panel.render(ui.column({ key = "raiz-cfg", flexGrow = 1, gap = 12, align = "stretch" }, filhos))
end

render = function()
  if not aberto then
    return
  end
  if telaConfig then
    renderConfig()
    return
  end
  local filhos = {}
  local function add(no)
    if no ~= nil then
      table.insert(filhos, no)
    end
  end
  add(cabecalho())
  add(kit.segmentado("abas", abasOpcoes(), aba, trocarAba))
  add(campo())
  add(filtros())
  if aba == "jira" then
    add(faixaCronometro())
  end
  add(lista())
  add(kit.aviso("aviso", aviso))
  add(rodape())
  panel.render(ui.column({ key = "raiz", flexGrow = 1, gap = 12, align = "stretch" }, filhos))
end

-- ── ciclo de vida ─────────────────────────────────────────────

function onOpen(contexto)
  aberto = true
  escolhendoCor = nil
  lerConfig()
  store.configurar()
  local pedido = noctalia.state.get("abrir_aba")
  noctalia.state.set("abrir_aba", nil)
  if pedido == "notas" or pedido == "tarefas" or pedido == "arquivo" or pedido == "jira" then
    contexto = pedido
  end
  -- "config" abre nas Configurações; "jira:horas" / "jira:tickets" na sub-aba do Jira
  local abrirConfiguracoes = contexto == "config"
  if abrirConfiguracoes then
    contexto = nil
  end
  local subPedida = type(contexto) == "string" and contexto:match("^jira:(%a+)$")
  if subPedida == "horas" or subPedida == "tickets" then
    contexto = "jira"
    noctalia.state.set("jira_sub", subPedida)
  end
  -- "tarefas:embreve" abre direto numa visão (noctalia msg panel-open … tarefas:hoje)
  local visaoPedida = type(contexto) == "string" and contexto:match("^tarefas:(%a+)$")
  if visaoPedida then
    contexto = "tarefas"
    noctalia.state.set("ultima_visao", visaoPedida)
  end
  if contexto == "notas" or contexto == "tarefas" or contexto == "arquivo" or contexto == "jira" then
    aba = contexto
  elseif cfg.abrirEm == "notas" or cfg.abrirEm == "tarefas" then
    aba = cfg.abrirEm
  else
    aba = noctalia.state.get("ultima_aba") or "notas"
  end
  noctalia.state.set("ultima_aba", aba)
  visao = noctalia.state.get("ultima_visao") or "hoje"
  consulta = ""
  campoRev += 1
  confirmando = nil
  esvaziando = false
  editandoRotulos = false
  telaConfig = abrirConfiguracoes
  if telaConfig then
    ajustesTela.abrir()
  end
  concluindo, saindo = {}, {}
  aviso = nil
  itens = {}
  kit.animarSegmento("abas", { { id = "notas" }, { id = "tarefas" }, { id = "arquivo" }, { id = "jira" } }, aba)
  for _, v in ipairs(VISOES) do
    anim.fixar("visoes:" .. v.id, v.id == visao and 1 or 0)
  end
  for _, id in ipairs(ABAS) do
    anim.fixar("abas:" .. id, id == aba and 1 or 0)
  end
  jiraFiltro = noctalia.state.get("jira_filtro") or "minhas"
  jiraSub = noctalia.state.get("jira_sub") or "tickets"
  anim.fixar("jsub:tickets", jiraSub == "tickets" and 1 or 0)
  anim.fixar("jsub:horas", jiraSub == "horas" and 1 or 0)
  jiraErro = nil
  jiraCarregando = false
  -- relógio do cronômetro (faixa e cartões) anda de segundo em segundo
  panel.setWantsSecondTicks(true)
  recarregar()
  animarEntrada()
  render()
  if aba == "jira" then
    if jiraSub == "horas" then
      planilha.carregar(false)
      render()
    else
      buscarJira(false)
    end
  end
end

function update()
  if aba == "jira" and jira.cronometro() then
    render()
  end
end

function onClose()
  aberto = false
  panel.setNeedsFrameTick(false)
end

function onFrameTick(dt)
  local mexendo = anim.passo(dt)
  if aviso then
    aviso.tempo += dt
    aviso.restante = math.max(0, 1 - aviso.tempo / AVISO_MS)
    if aviso.tempo >= AVISO_MS and not aviso.saindo then
      aviso.saindo = true
      anim.para("aviso", 0, 220, 1)
      anim.depois(240, function()
        aviso = nil
      end)
    end
    mexendo = true
  end
  render()
  if not mexendo then
    panel.setNeedsFrameTick(false)
  end
end

function onKey(chord, pressionada)
  if not pressionada then
    return
  end
  -- Na tela de Configurações as teclas da lista não fazem nada (são dos campos)
  if telaConfig then
    return
  end
  -- Editando os nomes das cores: Enter termina; o resto das teclas da lista fica parado
  if editandoRotulos then
    if chord == "Return" or chord == "KP_Enter" then
      editandoRotulos = false
      recarregar()
      render()
    end
    return
  end
  if chord == "Up" then
    escolher(escolhido - 1)
  elseif chord == "Down" then
    escolher(escolhido + 1)
  elseif chord == "Return" or chord == "KP_Enter" then
    local it = itemEscolhido()
    if aba == "jira" and store.aparar(consulta) ~= "" and abrirChaveJira(consulta) then
      return
    elseif aba == "tarefas" and store.aparar(consulta) ~= "" and (it == nil or it.tipo == "adicionar") then
      adicionarTarefa()
    elseif aba == "arquivo" and it and confirmando == it.item.id then
      apagarItem(it)
    else
      abrirItem(it)
    end
  elseif chord == "Delete" then
    apagarItem(itemEscolhido())
  elseif chord == "ctrl+Return" then
    local it = itemEscolhido()
    if it and it.tipo == "tarefa" then
      concluir(it.tarefa)
    end
  elseif chord == "ctrl+n" then
    if aba == "tarefas" then
      campoRev += 1
      render()
    else
      novaNota(aba == "notas" and consulta or "")
    end
  elseif chord == "ctrl+p" then
    alternarFixada(itemEscolhido())
  elseif chord == "ctrl+o" then
    local it = itemEscolhido()
    if it and it.tipo == "nota" then
      nav.abrirJanela("nota", it.nota.arquivo)
    elseif it and it.tipo == "tarefa" then
      nav.abrirJanela("tarefa", it.tarefa.id)
    else
      nav.abrirAba(aba)
    end
  elseif chord == "ctrl+1" then
    trocarAba("notas")
  elseif chord == "ctrl+2" then
    trocarAba("tarefas")
  elseif chord == "ctrl+3" then
    trocarAba("arquivo")
  elseif chord == "ctrl+4" then
    trocarAba("jira")
  elseif chord == "ctrl+r" and aba == "jira" then
    if jiraSub == "horas" then
      planilha.carregar(true)
      render()
    else
      buscarJira(true)
    end
  end
end

-- Escolha num menu de contexto (botão direito)
local function itemPorChave(chave)
  for _, it in ipairs(itens) do
    if chaveItem(it) == chave then
      return it
    end
  end
  return nil
end

function onMenu(acao, contexto)
  menus.executar(acao, contexto, {
    abrir = function(tipo, id)
      nav.abrirDetalhe(tipo, id)
    end,
    janela = function(tipo, id)
      nav.abrirJanela(tipo, id)
    end,
    avisar = avisar,
    recarregar = function()
      recarregar()
      render()
    end,
    concluir = function(t)
      concluir(t)
    end,
    apagar = function(tipo, id)
      local prefixo = { nota = "n:", tarefa = "t:", arquivo = "a:" }
      local it = itemPorChave(prefixo[tipo] .. id)
      if it then
        if tipo == "arquivo" then
          confirmando = it.item.id -- o menu já é a confirmação
        end
        apagarItem(it)
      end
    end,
    novaNota = function(conteudo)
      local nome = store.criarNota("", conteudo or "")
      if nome then
        nav.abrirDetalhe("nota", nome, conteudo == nil or conteudo == "")
      end
    end,
    novaTarefa = function()
      trocarAba("tarefas")
      campoRev += 1
      render()
    end,
    restaurar = function(id)
      local it = itemPorChave("a:" .. id)
      if it then
        restaurar(it)
      end
    end,
    alternarCronometro = function(key)
      local it = itemPorChave("j:" .. key)
      if it then
        alternarCronometro(it.issue)
      end
    end,
    escolherCor = function(tipo, id)
      escolhendoCor = (tipo == "nota" and "n:" or "t:") .. id
      render()
    end,
    importar = function()
      panel.close()
      arquivos.importar()
    end,
  })
end

-- Alguém mudou as configurações (aqui ou na janela grande)
noctalia.state.watch("config_rev", function(_)
  if aberto then
    lerConfig()
    render()
  end
end)

-- Outra tela mudou os dados (detalhe, cartão da mesa, lembretes…)
noctalia.state.watch("rev", function(_)
  if store.dir ~= "" then
    recarregar()
    render()
  end
end)

-- Som opcional de tarefa concluída
noctalia.sound.load("concluir", "/usr/share/sounds/freedesktop/stereo/complete.oga", function(_ok) end)
