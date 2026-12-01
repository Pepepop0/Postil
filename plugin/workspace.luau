--!nonstrict
-- Janela grande (Super+Shift+N, ou o botão ⤢ da lateral): navegação, lista e
-- editor lado a lado. Feita para o mouse; os atalhos usam Ctrl.
--
--   Ctrl+1…4  Notas / Hoje / Em breve / Arquivo     Ctrl+N  nova nota ou tarefa
--   Ctrl+E    ver formatado    Ctrl+S salvar         Ctrl+P  fixar / prioridade
--   Ctrl+Enter  concluir a tarefa aberta

local store = require("./store.luau")
local tema = require("./tema.luau")
local datas = require("./datas.luau")
local anim = require("./anim.luau")
local kit = require("./kit.luau")
local editor = require("./editor.luau")
local quickadd = require("./quickadd.luau")
local jira = require("./jira.luau")
local jiraUi = require("./jira_ui.luau")
local ajustes = require("./ajustes.luau")
local menus = require("./menus.luau")
local arquivos = require("./arquivos.luau")

local LARGURA_NAV = 236
local LARGURA_LISTA = 400
local LARGURA_EDITOR = 1180 - LARGURA_NAV - LARGURA_LISTA - 3 * 24

local secao = "notas" -- notas | hoje | embreve | todas | concluidas | arquivo | jira
local filtroCor = nil
local consulta = ""
local campoRev = 0
local selecionado = nil -- { tipo = "nota"|"tarefa"|"arquivo", id }
local aviso = nil
local esvaziando = false
local confirmando = nil
local aberto = false
local editandoRotulos = false
local jiraFiltro = "minhas"
local jiraLista = nil
local jiraCarregando = false
local jiraErro = nil
local cfg = {}
local dados = { notas = {}, grupos = {}, arquivo = {} }
local AVISO_MS = 4500

local render

local ctx = {}
local edNota = editor.nota(ctx)
local edTarefa = editor.tarefa(ctx)
local edJira = jiraUi.detalhe(ctx)
local ajustesTela = ajustes.tela(ctx)

-- ── utilidades ────────────────────────────────────────────────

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

local function ehTarefas()
  return secao == "hoje" or secao == "agenda" or secao == "embreve" or secao == "todas" or secao == "concluidas"
end

function ctx.render()
  render()
end

function ctx.avisar(texto, glyph, desfazer)
  aviso = { texto = texto, glyph = glyph, desfazer = desfazer, restante = 1, tempo = 0 }
  aviso.onDesfazer = function()
    if aviso and aviso.desfazer then
      aviso.desfazer()
      aviso = nil
      render()
    end
  end
  anim.para("aviso", 1, 200, 0)
  panel.setNeedsFrameTick(true)
end

function ctx.voltar()
  selecionado = nil
  render()
end

function ctx.aoTrocar(tipo, id)
  if tipo == "nota" then
    secao = "notas"
  elseif not ehTarefas() then
    secao = "todas"
  end
  selecionado = { tipo = tipo, id = id }
  if tipo == "nota" then
    edNota.abrir(id, false)
  else
    edTarefa.abrir(id, false)
  end
  render()
end

function ctx.aoRenomear(novo)
  selecionado = { tipo = "nota", id = novo }
end

local function lerConfig()
  cfg = {
    densidade = store.config("densidade", "confortavel"),
    linhas = store.config("linhas_previa", 2),
    estilo = store.config("estilo_cor", "ambos"),
    confirmar = store.config("confirmar_exclusao", true),
  }
  anim.configurar(store.config("animacoes", true), store.config("velocidade_animacao", "normal"), function()
    panel.setNeedsFrameTick(true)
  end)
end

local function recarregar()
  store.carregar()
  dados.notas = store.notas()
  if ehTarefas() then
    dados.grupos = store.visao(secao)
  end
  dados.arquivo = store.arquivo()
end

local function selecionar(tipo, id, novo)
  if selecionado and selecionado.tipo == tipo and selecionado.id == id then
    return
  end
  edNota.salvar()
  edTarefa.salvar()
  local antes = selecionado
  selecionado = { tipo = tipo, id = id }
  local prefixo = { nota = "sel:n:", tarefa = "sel:t:", arquivo = "sel:a:", jira = "sel:j:" }
  if antes then
    anim.para(prefixo[antes.tipo] .. antes.id, 0, 160)
  end
  anim.para(prefixo[tipo] .. id, 1, 160)
  if tipo == "nota" then
    edNota.abrir(id, novo)
  elseif tipo == "tarefa" then
    edTarefa.abrir(id, novo)
  elseif tipo == "jira" then
    edJira.abrir(id, novo)
  end
  anim.para("detalhe", 1, 220, 0)
  render()
end

local planilha = jiraUi.planilha({
  render = function()
    render()
  end,
  abrirTicket = function(key, dia)
    if dia then
      noctalia.state.set("jira_dias_pre", { dia })
    end
    selecionado = nil -- reabre mesmo se já estava aberto (para pegar o dia)
    selecionar("jira", key)
  end,
})

local function buscarJira(forcar)
  if not jira.configurado() then
    jiraErro = "semconfig"
    render()
    return
  end
  local idade = os.time() - (noctalia.state.get("jira_quando:" .. jiraFiltro) or 0)
  if not forcar and jiraLista ~= nil and idade < 60 then
    return
  end
  local pedido = jiraFiltro
  jiraCarregando, jiraErro = true, nil
  render()
  jira.buscarFiltro(pedido, function(lista, erro)
    if pedido ~= jiraFiltro then
      return
    end
    jiraCarregando = false
    if lista then
      jiraLista = lista
      noctalia.state.set("jira:" .. pedido, lista)
      noctalia.state.set("jira_quando:" .. pedido, os.time())
    else
      jiraErro = erro
    end
    render()
  end)
end

local function trocarSecao(nova)
  edNota.salvar()
  edTarefa.salvar()
  secao = nova
  consulta = ""
  campoRev += 1
  esvaziando = false
  confirmando = nil
  recarregar()
  if secao == "horas" then
    planilha.carregar(false)
  end
  if secao == "jira" then
    jiraFiltro = noctalia.state.get("jira_filtro") or jiraFiltro
    jiraLista = noctalia.state.get("jira:" .. jiraFiltro)
    buscarJira(false)
  end
  anim.esquecer("in:")
  local i = 0
  local function entrar(k)
    i += 1
    if i <= 14 then
      anim.para("in:" .. k, 1, 260, 0, (i - 1) * 24)
    end
  end
  if secao == "notas" then
    for _, n in ipairs(dados.notas) do
      entrar("n:" .. n.arquivo)
    end
  elseif secao == "arquivo" then
    for _, a in ipairs(dados.arquivo) do
      entrar("a:" .. a.id)
    end
  else
    for _, g in ipairs(dados.grupos) do
      for _, t in ipairs(g.tarefas) do
        entrar("t:" .. t.id)
      end
    end
  end
  render()
end

-- ── ações ─────────────────────────────────────────────────────

local function novaNota(titulo)
  local nome = store.criarNota(titulo or "", "", filtroCor)
  if nome then
    secao = "notas"
    consulta = ""
    campoRev += 1
    recarregar()
    anim.para("in:n:" .. nome, 1, 300, 0)
    selecionar("nota", nome, true)
  end
end

local function adicionarTarefa()
  local r = quickadd.interpretar(consulta)
  if store.aparar(r.titulo) == "" then
    return
  end
  if r.cor == nil then
    r.cor = filtroCor
  end
  local t = store.adicionarTarefa(r)
  consulta = ""
  campoRev += 1
  if secao == "concluidas" then
    secao = "todas"
  end
  recarregar()
  anim.para("in:t:" .. t.id, 1, 300, 0)
  ctx.avisar(t.data and ("Tarefa adicionada para " .. datas.rotulo(t.data, t.hora)) or "Tarefa adicionada", "circle-check")
  selecionar("tarefa", t.id)
end

local function concluir(t)
  local feita = not t.feita
  anim.para("chk:" .. t.id, feita and 1 or 0, 220)
  anim.depois(feita and 380 or 0, function()
    local dataAntes = t.data
    local _, proxima = store.concluirTarefa(t.id, feita)
    recarregar()
    if proxima then
      anim.fixar("chk:" .. t.id, 0)
      ctx.avisar("Feita! Próxima: " .. datas.rotulo(proxima, t.hora), "repeat", function()
        store.atualizarTarefa(t.id, { data = dataAntes or false })
      end)
    elseif feita then
      ctx.avisar("Tarefa concluída", "circle-check", function()
        store.concluirTarefa(t.id, false)
        anim.fixar("chk:" .. t.id, 0)
      end)
    end
    render()
  end)
  render()
end

local function apagarNota(n)
  if selecionado and selecionado.id == n.arquivo then
    edNota.fechar()
    selecionado = nil
  end
  local tipo, desfazer = store.apagarNota(n.arquivo)
  if tipo then
    ctx.avisar(tipo == "arquivada" and "Nota movida para o Arquivo" or "Nota vazia apagada", tipo == "arquivada" and "archive" or "trash", desfazer)
  end
  recarregar()
  render()
end

local function apagarTarefa(t)
  if selecionado and selecionado.id == t.id then
    edTarefa.fechar()
    selecionado = nil
  end
  local tipo, desfazer = store.apagarTarefa(t.id)
  if tipo then
    ctx.avisar(tipo == "arquivada" and "Tarefa movida para o Arquivo" or "Tarefa apagada", tipo == "arquivada" and "archive" or "trash", desfazer)
  end
  recarregar()
  render()
end

local function restaurar(item)
  local r = store.restaurar(item.id)
  selecionado = nil
  if r then
    ctx.avisar(item.tipo == "nota" and "Nota restaurada" or "Tarefa restaurada", "arrow-back-up")
  end
  recarregar()
  render()
end

local function apagarDeVez(item)
  if cfg.confirmar and confirmando ~= item.id then
    confirmando = item.id
    render()
    return
  end
  store.apagarDeVez(item.id)
  confirmando = nil
  if selecionado and selecionado.id == item.id then
    selecionado = nil
  end
  ctx.avisar("Apagada para sempre", "trash-x")
  recarregar()
  render()
end

-- ── navegação (coluna 1) ──────────────────────────────────────

local function itemNav(id, glyph, texto, contagem, corContagem)
  local ativo = secao == id
  local a = anim.valor("nav:" .. id, ativo and 1 or 0)
  local filhos = {
    ui.glyph({ key = "nv-g-" .. id, name = glyph, size = 17, color = ativo and "primary" or "on_surface_variant" }),
    ui.label({ key = "nv-t-" .. id, text = texto, fontSize = 13, fontWeight = ativo and "semibold" or "medium", color = ativo and "on_surface" or "on_surface_variant", flexGrow = 1 }),
  }
  if contagem and contagem > 0 then
    table.insert(filhos, ui.label({ key = "nv-n-" .. id, text = tostring(contagem), fontSize = 11, fontWeight = "semibold", color = corContagem or "on_surface_variant" }))
  end
  return ui.row({
    key = "nv-" .. id,
    gap = 10,
    align = "center",
    paddingH = 12,
    paddingV = 9,
    radius = 5,
    fill = string.format("primary/%.3f", 0.16 * a),
    onClick = function()
      for _, s in ipairs({ "notas", "hoje", "agenda", "embreve", "todas", "concluidas", "arquivo", "jira", "horas" }) do
        anim.para("nav:" .. s, s == id and 1 or 0, 180)
      end
      trocarSecao(id)
    end,
  }, filhos)
end

local function colunaNav()
  local hoje, atrasadas = store.contarHoje()
  local contaCores = {}
  for _, n in ipairs(dados.notas) do
    if n.cor then
      contaCores[n.cor] = (contaCores[n.cor] or 0) + 1
    end
  end
  for _, t in ipairs(store.tarefas) do
    if t.cor and not t.feita then
      contaCores[t.cor] = (contaCores[t.cor] or 0) + 1
    end
  end
  local cores = {}
  for _, c in ipairs(tema.cores) do
    if contaCores[c.id] then
      local ativo = filtroCor == c.id
      table.insert(cores, ui.row({
        key = "nvc-" .. c.id,
        gap = 10,
        align = "center",
        paddingH = 12,
        paddingV = 6,
        radius = 5,
        fill = ativo and tema.alfa(c.hex, 0.18) or kit.TRANSPARENTE,
        onClick = function()
          filtroCor = filtroCor == c.id and nil or c.id
          render()
        end,
      }, {
        ui.box({ key = "nvc-b-" .. c.id, width = 10, height = 10, radius = 3, fill = c.hex }),
        ui.label({ key = "nvc-t-" .. c.id, text = store.rotulo(c.id), fontSize = 12, color = ativo and "on_surface" or "on_surface_variant", flexGrow = 1 }),
        ui.label({ key = "nvc-n-" .. c.id, text = tostring(contaCores[c.id]), fontSize = 11, color = "on_surface_variant" }),
      }))
    end
  end
  local filhos = {
    ui.row({ key = "nv-app", gap = 10, align = "center", paddingH = 6, paddingV = 4 }, {
      ui.column({ key = "nv-logo", width = 36, height = 36, radius = 5, align = "center", justify = "center", fill = "primary" }, {
        ui.glyph({ key = "nv-logo-g", name = "notebook", size = 19, color = "on_primary" }),
      }),
      ui.column({ key = "nv-app-t", gap = 0, flexGrow = 1 }, {
        ui.label({ key = "nv-app-n", text = "Notas", fontSize = 16, fontWeight = "bold" }),
        ui.label({ key = "nv-app-d", text = datas.extenso(), fontSize = 11, color = "on_surface_variant", maxLines = 1 }),
      }),
    }),
    ui.row({ key = "nv-acoes", gap = 6 }, {
      ui.button({ key = "nv-nova", text = "Nota", glyph = "plus", variant = "primary", controlSize = "sm", flexGrow = 1, tooltip = "Nova nota · botão direito: mais opções", onRightClick = menus.abridor(menus.novo()), onClick = function()
        novaNota("")
      end }),
      ui.button({ key = "nv-tarefa", text = "Tarefa", glyph = "checkbox", variant = "outline", controlSize = "sm", flexGrow = 1, onClick = function()
        if not ehTarefas() then
          trocarSecao("hoje")
        end
        campoRev += 1
        render()
      end }),
    }),
    ui.separator({ key = "nv-sep0", color = "outline/0.2" }),
    itemNav("notas", "notes", "Notas", #dados.notas),
    ui.label({ key = "nv-h-t", text = "TAREFAS", fontSize = 10, fontWeight = "semibold", color = "on_surface_variant/0.8" }),
    itemNav("hoje", "sun", "Hoje", hoje, atrasadas > 0 and "#f0606a" or nil),
    itemNav("agenda", "clock", "Agenda de hoje", nil),
    itemNav("embreve", "calendar-week", "Em breve", nil),
    itemNav("todas", "inbox", "Todas", store.contarPendentes()),
    itemNav("concluidas", "circle-check", "Concluídas", nil),
    ui.separator({ key = "nv-sep1", color = "outline/0.2" }),
    itemNav("arquivo", "archive", "Notas antigas", #store.meta.arquivo),
    itemNav("jira", "hexagon-letter-j", "Jira", nil),
    itemNav("horas", "table", "Planilha de horas", nil),
  }
  table.insert(filhos, ui.row({ key = "nv-h-c", gap = 4, align = "center" }, {
    ui.label({ key = "nv-h-c-t", text = "CORES", fontSize = 10, fontWeight = "semibold", color = "on_surface_variant/0.8", flexGrow = 1 }),
    kit.icone("nv-nomes", "tags", function()
      editandoRotulos = not editandoRotulos
      render()
    end, "Dar nomes às cores (ex.: vermelho = Trabalho)", editandoRotulos and "primary" or "ghost"),
  }))
  if editandoRotulos then
    table.insert(filhos, kit.editorRotulos("w-rotulos", function()
      editandoRotulos = false
      render()
    end))
  else
    for _, c in ipairs(cores) do
      table.insert(filhos, c)
    end
  end
  -- Só o rodapé fica fixo; o resto rola (o editor de nomes das cores é alto)
  local rodape = ui.row({ key = "nv-rodape", gap = 4, align = "center" }, {
    ui.button({ key = "nv-config", text = "Configurações", glyph = "settings", variant = secao == "config" and "primary" or "ghost", controlSize = "sm", flexGrow = 1, contentAlign = "start", onClick = function()
      secao = "config"
      ajustesTela.abrir()
      render()
    end }),
    kit.icone("nv-fechar", "x", function()
      panel.close()
    end, "Fechar (Esc)"),
  })
  return ui.column({ key = "col-nav", width = LARGURA_NAV, gap = 6, padding = 12, radius = 8, fill = "on_surface/0.035" }, {
    ui.scroll({ key = "nv-scroll", flexGrow = 1, gap = 4 }, filhos),
    ui.box({ key = "nv-sep-rod", height = 1, fill = "outline/0.2" }),
    rodape,
  })
end

-- ── lista (coluna 2) ──────────────────────────────────────────

local function campoLista()
  local opcoes = {
    valor = consulta,
    rev = secao .. campoRev,
    foco = true,
    destaque = consulta ~= "",
    onChange = function(v)
      consulta = v
      render()
    end,
    onLimpar = function()
      consulta = ""
      campoRev += 1
      render()
    end,
  }
  if ehTarefas() then
    opcoes.glyph = "plus"
    opcoes.corIcone = "primary"
    opcoes.placeholder = "Nova tarefa: “Revisar PR sexta 10h p2”"
    opcoes.onSubmit = function(v)
      consulta = v
      adicionarTarefa()
    end
  elseif secao == "notas" then
    opcoes.placeholder = "Buscar ou criar nota (Enter cria)…"
    opcoes.onSubmit = function(v)
      if store.aparar(v) ~= "" then
        novaNota(v)
      end
    end
  elseif secao == "jira" then
    opcoes.placeholder = "Buscar, ou abrir um ticket: ARCH-123"
    opcoes.onSubmit = function(v)
      local key = store.aparar(v):upper()
      if key:match("^%u[%u%d]*%-%d+$") then
        selecionar("jira", key)
      end
    end
  else
    opcoes.placeholder = "Buscar nas notas antigas…"
  end
  return kit.campo("w-campo", opcoes)
end

-- Gaveta de cor (aberta pelo "Mudar cor…" do botão direito) logo embaixo do cartão
local escolhendoCor = nil -- "n:<arquivo>" ou "t:<id>"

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
    ctx.avisar(cor and ("Cor: " .. store.rotulo(cor)) or "Sem cor", "palette")
    escolhendoCor = nil
    recarregar()
    render()
  end, function()
    escolhendoCor = nil
    render()
  end))
end

local function listaNotas(filhos)
  local q = normalizar(store.aparar(consulta))
  local n = 0
  for _, nota in ipairs(dados.notas) do
    if (filtroCor == nil or nota.cor == filtroCor) and (bate(nota.titulo, q) or bate(nota.subtitulo, q)) then
      n += 1
      local esc = selecionado and selecionado.tipo == "nota" and selecionado.id == nota.arquivo
      local altura = kit.alturaCartaoNota(cfg.densidade, cfg.linhas)
      local realce = anim.valor("sel:n:" .. nota.arquivo, esc and 1 or 0)
      table.insert(filhos, kit.sobreposto("wsob-" .. nota.arquivo, kit.cartaoNota(nota, {
        altura = altura,
        escolhido = esc,
        entrada = anim.valor("in:n:" .. nota.arquivo, 1),
        estilo = cfg.estilo,
        linhas = cfg.linhas,
        densidade = cfg.densidade,
        onClick = function()
          selecionar("nota", nota.arquivo)
        end,
        acoes = {
          kit.icone("wfx-" .. nota.arquivo, nota.fixada and "pinned-off" or "pin", function()
            store.alternarFixada(nota.arquivo)
            recarregar()
            render()
          end, nota.fixada and "Desafixar" or "Fixar no topo", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.nota, nota) }),
          kit.icone("wap-" .. nota.arquivo, "archive", function()
            apagarNota(nota)
          end, "Apagar — vai para o Arquivo se tiver texto · botão direito: mais ações", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.nota, nota) }),
        },
      }), altura, {
        onClick = function()
          selecionar("nota", nota.arquivo)
        end,
        onRightClick = menus.abridorDe(menus.nota, nota),
        direita = kit.livreGaveta(2, realce, tema.medidas(cfg.densidade).padCartaoH),
      }))
      gavetaCorDe(filhos, "n:" .. nota.arquivo, nota.cor)
    end
  end
  if n == 0 then
    if q ~= "" then
      table.insert(filhos, kit.vazio("wv", "search", "Nada encontrado", "Aperte Enter para criar “" .. store.aparar(consulta) .. "”."))
    else
      table.insert(filhos, kit.vazio("wv", "notes", "Nenhuma nota", "Crie a primeira com o botão + Nota.", { texto = "Nova nota", glyph = "plus", onClick = function()
        novaNota("")
      end }))
    end
  end
end

local function listaTarefas(filhos)
  local q = normalizar(store.aparar(consulta))
  if q ~= "" then
    local r = quickadd.interpretar(consulta)
    local chips = {}
    for i, c in ipairs(quickadd.chips(r)) do
      table.insert(chips, kit.chip("wqa-" .. i, { glyph = c.glyph, texto = c.texto, cor = c.cor, ativo = true }))
    end
    table.insert(filhos, ui.column({ key = "wqa", gap = 8, paddingV = 10, paddingH = 14, radius = 6, fill = "primary/0.1", border = "primary/0.4", borderWidth = 1, onClick = adicionarTarefa }, {
      ui.row({ key = "wqa-l", gap = 10, align = "center" }, {
        kit.checkbox("wnova", r.prioridade, false, adicionarTarefa),
        ui.label({ key = "wqa-t", text = store.aparar(r.titulo) ~= "" and r.titulo or "…", fontSize = 14, fontWeight = "semibold", flexGrow = 1, maxLines = 2 }),
        ui.label({ key = "wqa-e", text = "Enter", fontSize = 11, color = "on_surface_variant" }),
      }),
      ui.row({ key = "wqa-c", gap = 6, align = "center" }, chips),
    }))
  end
  local n = 0
  for gi, g in ipairs(dados.grupos) do
    local visiveis = {}
    for _, t in ipairs(g.tarefas) do
      if filtroCor == nil or t.cor == filtroCor then
        table.insert(visiveis, t)
      end
    end
    if #visiveis > 0 then
      table.insert(filhos, ui.row({ key = "wg-" .. secao .. gi, paddingV = 2 }, {
        kit.secao("wgs-" .. secao .. gi, kit.maiusculas(g.titulo) .. "  ·  " .. #visiveis, g.cor),
      }))
      for _, t in ipairs(visiveis) do
        n += 1
        local esc = selecionado and selecionado.tipo == "tarefa" and selecionado.id == t.id
        local altura = kit.alturaTarefa(t, { densidade = cfg.densidade, linhas = cfg.linhas })
        local realce = anim.valor("sel:t:" .. t.id, esc and 1 or 0)
        table.insert(filhos, kit.sobreposto("wsobt-" .. t.id, kit.linhaTarefa(t, {
          altura = altura,
          escolhido = esc,
          entrada = anim.valor("in:t:" .. t.id, 1),
          linhas = cfg.linhas,
          densidade = cfg.densidade,
          onClick = function()
            selecionar("tarefa", t.id)
          end,
          onConcluir = function()
            concluir(t)
          end,
          acoes = {
            kit.icone("wta-" .. t.id, "trash", function()
              apagarTarefa(t)
            end, "Apagar · botão direito: mais ações", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.tarefa, t) }),
          },
        }), altura, {
          onClick = function()
            selecionar("tarefa", t.id)
          end,
          onRightClick = menus.abridorDe(menus.tarefa, t),
          esquerda = kit.livreCheckbox(cfg.densidade),
          direita = kit.livreGaveta(1, realce, tema.medidas(cfg.densidade).padCartaoH - 2),
        }))
        gavetaCorDe(filhos, "t:" .. t.id, t.cor)
      end
    end
  end
  if n == 0 and q == "" then
    local msgs = {
      hoje = { "sun", "Dia livre!", "Nada para hoje." },
      agenda = { "clock", "Nada com horário hoje", "Tarefas com lembretes aparecem aqui, na ordem do dia." },
      embreve = { "calendar-week", "Nada agendado", "Tarefas com data futura aparecem aqui." },
      todas = { "inbox", "Tudo em dia", "Nenhuma tarefa pendente." },
      concluidas = { "circle-check", "Nada concluído ainda", "As tarefas feitas ficam aqui." },
    }
    local m = msgs[secao]
    table.insert(filhos, kit.vazio("wv-" .. secao, m[1], m[2], m[3]))
  end
end

local function listaArquivo(filhos)
  local q = normalizar(store.aparar(consulta))
  if #dados.arquivo > 0 then
    local linha = {
      ui.label({ key = "wa-n", text = #dados.arquivo .. (#dados.arquivo == 1 and " item" or " itens"), fontSize = 12, color = "on_surface_variant", flexGrow = 1 }),
    }
    if esvaziando then
      table.insert(linha, ui.label({ key = "wa-conf", text = "Apagar tudo para sempre?", fontSize = 12, color = "error" }))
      table.insert(linha, ui.button({ key = "wa-sim", text = "Apagar tudo", variant = "destructive", controlSize = "sm", onClick = function()
        store.esvaziarArquivo()
        esvaziando = false
        selecionado = nil
        ctx.avisar("Arquivo esvaziado", "trash-x")
        recarregar()
        render()
      end }))
      table.insert(linha, kit.icone("wa-nao", "x", function()
        esvaziando = false
        render()
      end, "Cancelar"))
    else
      table.insert(linha, ui.button({ key = "wa-esv", text = "Esvaziar arquivo", glyph = "trash-x", variant = "ghost", controlSize = "sm", onClick = function()
        esvaziando = true
        render()
      end }))
    end
    table.insert(filhos, ui.row({ key = "wa-topo", gap = 6, align = "center", paddingH = 4 }, linha))
  end
  local n = 0
  for _, item in ipairs(dados.arquivo) do
    if (filtroCor == nil or item.cor == filtroCor) and (bate(item.titulo or "", q) or bate(item.subtitulo or "", q)) then
      n += 1
      local esc = selecionado and selecionado.tipo == "arquivo" and selecionado.id == item.id
      local altura = kit.alturaArquivo(2)
      local realce = anim.valor("sel:a:" .. item.id, esc and 1 or 0)
      table.insert(filhos, kit.sobreposto("wsoba-" .. item.id, kit.itemArquivo(item, {
        altura = altura,
        escolhido = esc,
        entrada = anim.valor("in:a:" .. item.id, 1),
        linhas = 2,
        onClick = function()
          selecionar("arquivo", item.id)
        end,
        acoes = {
          kit.icone("war-" .. item.id, "arrow-back-up", function()
            restaurar(item)
          end, "Restaurar · botão direito: mais ações", "ghost", { menu = menus.abridorDe(menus.arquivo, item) }),
        },
      }), altura, {
        onClick = function()
          selecionar("arquivo", item.id)
        end,
        onRightClick = menus.abridorDe(menus.arquivo, item),
        direita = kit.livreGaveta(1, realce, 12),
      }))
    end
  end
  if n == 0 then
    table.insert(filhos, kit.vazio("wv-arq", "archive", "Arquivo vazio", "Notas apagadas que tinham texto ficam guardadas aqui até você apagar de vez."))
  end
end

local function listaJira(filhos)
  if not jira.configurado() or jiraErro == "semconfig" or jiraErro == "semchave" then
    table.insert(filhos, jiraUi.configurar("wj-config", jira.configurado() and "semchave" or "semconfig", function()
      jira.esquecerToken()
      buscarJira(true)
    end, function()
      secao = "config"
      ajustesTela.abrir()
      render()
    end))
    return
  end
  local chips = {}
  for _, f in ipairs(jira.filtros()) do
    table.insert(chips, { no = kit.chip("wjf-" .. f.id, { glyph = f.glyph, texto = f.texto, ativo = jiraFiltro == f.id, onClick = function()
      jiraFiltro = f.id
      noctalia.state.set("jira_filtro", f.id)
      jiraLista = noctalia.state.get("jira:" .. f.id)
      jiraErro = nil
      render()
      buscarJira(false)
    end }), largura = 30 + 6.5 * utf8.len(f.texto) })
  end
  local linhas, atual, usado = {}, {}, 0
  for _, c in ipairs(chips) do
    local w = c.largura + (#atual > 0 and 6 or 0)
    if usado + w > LARGURA_LISTA - 40 and #atual > 0 then
      table.insert(linhas, ui.row({ key = "wjl-" .. #linhas, gap = 6, align = "center" }, atual))
      atual, usado, w = {}, 0, c.largura
    end
    table.insert(atual, c.no)
    usado += w
  end
  table.insert(atual, ui.spacer({ key = "wj-esp", flexGrow = 1 }))
  table.insert(atual, kit.chip("wj-atualizar", { glyph = jiraCarregando and "loader" or "refresh", tooltip = "Atualizar (Ctrl+R)", onClick = function()
    buscarJira(true)
  end }))
  table.insert(linhas, ui.row({ key = "wjl-" .. #linhas, gap = 6, align = "center" }, atual))
  for _, l in ipairs(linhas) do
    table.insert(filhos, l)
  end
  if jiraErro then
    table.insert(filhos, kit.vazio("wj-erro", "alert-triangle", "Não deu para falar com o Jira", jiraErro, { texto = "Tentar de novo", glyph = "refresh", onClick = function()
      buscarJira(true)
    end }))
    return
  end
  if jiraLista == nil then
    table.insert(filhos, jiraUi.esqueleto("wj-esq", 5))
    return
  end
  local q = normalizar(store.aparar(consulta))
  local c = jira.cronometro()
  local n = 0
  for _, issue in ipairs(jiraLista) do
    if bate(issue.key, q) or bate(issue.resumo, q) then
      n += 1
      local esc = selecionado and selecionado.tipo == "jira" and selecionado.id == issue.key
      local rodando = c and c.key == issue.key
      local altura = jiraUi.alturaCartao(issue)
      local realce = anim.valor("sel:j:" .. issue.key, esc and 1 or 0)
      table.insert(filhos, kit.sobreposto("wsobj-" .. issue.key, jiraUi.cartao(issue, {
        altura = altura,
        escolhido = esc,
        cronometro = rodando and c or nil,
        onClick = function()
          noctalia.state.set("jira_issue:" .. issue.key, issue)
          selecionar("jira", issue.key)
        end,
        acoes = {
          kit.icone("wjab-" .. issue.key, "external-link", function()
            jira.abrirNoNavegador(issue.key)
          end, "Abrir no navegador · botão direito: mais ações", "ghost", { habilitado = esc, menu = menus.abridorDe(menus.jira, issue) }),
        },
      }), altura, {
        onClick = function()
          noctalia.state.set("jira_issue:" .. issue.key, issue)
          selecionar("jira", issue.key)
        end,
        onRightClick = menus.abridorDe(menus.jira, issue),
        direita = kit.livreGaveta(1, realce, 12),
      }))
    end
  end
  if n == 0 then
    local f = jira.filtro(jiraFiltro)
    table.insert(filhos, kit.vazio("wj-vazio", f.glyph, q ~= "" and "Nada encontrado" or ("Nada em “" .. f.texto .. "”"), q ~= "" and "Enter com uma chave (ARCH-123) abre o ticket." or "Tente outro filtro."))
  end
end

local function colunaLista()
  local titulos = {
    notas = "Notas", hoje = "Hoje", agenda = "Agenda de hoje", embreve = "Em breve", todas = "Todas as tarefas",
    concluidas = "Concluídas", arquivo = "Notas antigas", jira = "Jira", horas = "Planilha de horas",
  }
  local filhos = {}
  if secao == "notas" then
    listaNotas(filhos)
  elseif secao == "arquivo" then
    listaArquivo(filhos)
  elseif secao == "jira" then
    listaJira(filhos)
  elseif secao == "horas" then
    table.insert(filhos, planilha.arvore({ largura = LARGURA_LISTA, filtro = store.aparar(consulta) }))
  else
    listaTarefas(filhos)
  end
  local titulo = titulos[secao]
  if filtroCor then
    titulo = titulo .. " · " .. store.rotulo(filtroCor)
  end
  return ui.column({ key = "col-lista", width = LARGURA_LISTA, gap = 12 }, {
    ui.row({ key = "wl-cab", gap = 8, align = "center", paddingH = 4 }, {
      ui.label({ key = "wl-t", text = titulo, fontSize = 20, fontWeight = "bold", flexGrow = 1, maxLines = 1 }),
      filtroCor and kit.chip("wl-limpa", { glyph = "x", texto = "Limpar cor", onClick = function()
        filtroCor = nil
        render()
      end }) or ui.spacer({ key = "wl-esp", width = 1 }),
    }),
    campoLista(),
    ui.scroll({ key = "wl-scroll-" .. secao, flexGrow = 1, gap = tema.medidas(cfg.densidade).gapLista }, filhos),
  })
end

-- ── detalhe (coluna 3) ────────────────────────────────────────

local function detalheArquivo(item)
  local texto = store.lerArquivada(item)
  local hex = tema.hex(item.cor)
  local acoes = {
    ui.button({ key = "wd-rest", text = "Restaurar", glyph = "arrow-back-up", variant = "primary", controlSize = "sm", onClick = function()
      restaurar(item)
    end }),
  }
  if confirmando == item.id then
    table.insert(acoes, ui.button({ key = "wd-sim", text = "Apagar para sempre", glyph = "trash-x", variant = "destructive", controlSize = "sm", onClick = function()
      apagarDeVez(item)
    end }))
    table.insert(acoes, kit.icone("wd-nao", "x", function()
      confirmando = nil
      render()
    end, "Cancelar"))
  else
    table.insert(acoes, ui.button({ key = "wd-apagar", text = "Apagar de vez", glyph = "trash-x", variant = "ghost", controlSize = "sm", onClick = function()
      apagarDeVez(item)
    end }))
  end
  return ui.column({ key = "wd-arq", flexGrow = 1, gap = 14 }, {
    ui.row({ key = "wd-a-top", gap = 8, align = "center" }, acoes),
    ui.row({ key = "wd-a-t", gap = 10, align = "center" }, {
      ui.box({ key = "wd-a-barra", width = 4, height = 28, radius = 2, fill = hex or kit.TRANSPARENTE }),
      ui.label({ key = "wd-a-tit", text = item.titulo or "Sem título", fontSize = 22, fontWeight = "bold", flexGrow = 1, maxLines = 2 }),
    }),
    ui.label({ key = "wd-a-m", text = (item.tipo == "nota" and "Nota" or "Tarefa") .. " arquivada " .. datas.relativo(item.em) .. " · só leitura", fontSize = 12, color = "on_surface_variant" }),
    ui.separator({ key = "wd-a-sep", color = "outline/0.25" }),
    ui.scroll({ key = "wd-a-sc-" .. item.id, flexGrow = 1 }, {
      ui.markdown({ key = "wd-a-md", text = store.aparar(texto) ~= "" and editor.prepararMarkdown(texto) or "*Sem texto*", width = LARGURA_EDITOR - 40 }),
    }),
  })
end

local function colunaDetalhe()
  local conteudo
  if selecionado == nil then
    local dica = {
      notas = { "notes", "Nenhuma nota aberta", "Escolha uma nota na lista ou crie uma nova." },
      arquivo = { "archive", "Notas antigas", "Escolha um item para ver o texto, restaurar ou apagar de vez." },
    }
    local d = dica[secao] or { "checkbox", "Nenhuma tarefa aberta", "Escolha uma tarefa ou escreva uma nova no campo da lista." }
    conteudo = kit.vazio("wd-vazio-" .. secao, d[1], d[2], d[3])
  elseif selecionado.tipo == "nota" then
    conteudo = edNota.arvore({ largura = LARGURA_EDITOR - 40, alturaMinima = 520 })
  elseif selecionado.tipo == "tarefa" then
    conteudo = edTarefa.arvore({})
  elseif selecionado.tipo == "jira" then
    conteudo = edJira.arvore({})
  else
    local item
    for _, a in ipairs(dados.arquivo) do
      if a.id == selecionado.id then
        item = a
      end
    end
    conteudo = item and detalheArquivo(item) or kit.vazio("wd-sumiu", "archive", "Item não encontrado", nil)
  end
  local filhos = { conteudo }
  local a = kit.aviso("aviso", aviso)
  if a then
    table.insert(filhos, a)
  end
  return ui.column({
    key = "col-detalhe",
    flexGrow = 1,
    gap = 12,
    padding = 20,
    radius = 8,
    fill = "on_surface/0.025",
    border = "outline/0.15",
    borderWidth = 1,
    opacity = anim.valor("detalhe", 1),
  }, filhos)
end

render = function()
  if not aberto then
    return
  end
  if secao == "config" then
    local filhos = {
      ui.label({ key = "wc-t", text = "Configurações", fontSize = 20, fontWeight = "bold" }),
      ui.scroll({ key = "wc-scroll", flexGrow = 1 }, { ajustesTela.arvore() }),
    }
    local a = kit.aviso("aviso", aviso)
    if a then
      table.insert(filhos, a)
    end
    panel.render(ui.row({ key = "w-raiz", flexGrow = 1, gap = 24, align = "stretch" }, {
      colunaNav(),
      ui.column({ key = "col-config", flexGrow = 1, gap = 12, padding = 4 }, filhos),
    }))
    return
  end
  panel.render(ui.row({ key = "w-raiz", flexGrow = 1, gap = 24, align = "stretch" }, {
    colunaNav(),
    colunaLista(),
    colunaDetalhe(),
  }))
end

-- ── ciclo de vida ─────────────────────────────────────────────

function onOpen(_contexto)
  aberto = true
  lerConfig()
  store.configurar()
  panel.setWantsSecondTicks(true)
  aviso = nil
  esvaziando = false
  confirmando = nil
  local pedido = noctalia.state.get("abrir_janela")
  noctalia.state.set("abrir_janela", nil)
  if type(pedido) == "table" and pedido.id then
    if pedido.tipo == "nota" then
      secao = "notas"
    elseif pedido.tipo == "jira" then
      secao = "jira"
    elseif not ehTarefas() then
      secao = noctalia.state.get("ultima_visao") or "hoje"
    end
  end
  for _, s in ipairs({ "notas", "hoje", "agenda", "embreve", "todas", "concluidas", "arquivo", "jira", "horas" }) do
    anim.fixar("nav:" .. s, s == secao and 1 or 0)
  end
  trocarSecao(secao)
  if type(pedido) == "table" and pedido.id then
    selecionado = nil
    selecionar(pedido.tipo, pedido.id)
  elseif selecionado then
    local s = selecionado
    selecionado = nil
    if s.tipo == "nota" and noctalia.fileExists(store.dir .. "/" .. s.id) then
      selecionar("nota", s.id)
    elseif s.tipo == "tarefa" and store.tarefa(s.id) then
      selecionar("tarefa", s.id)
    end
  end
  render()
end

function onClose()
  edNota.salvar()
  edTarefa.salvar()
  aberto = false
  panel.setNeedsFrameTick(false)
end

function update()
  edNota.tique()
  edTarefa.tique()
  if secao == "jira" then
    edJira.tique()
    if jira.cronometro() then
      render()
    end
  end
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
  if chord == "ctrl+1" then
    trocarSecao("notas")
  elseif chord == "ctrl+2" then
    trocarSecao("hoje")
  elseif chord == "ctrl+3" then
    trocarSecao("embreve")
  elseif chord == "ctrl+4" then
    trocarSecao("arquivo")
  elseif chord == "ctrl+5" then
    trocarSecao("jira")
  elseif chord == "ctrl+r" and secao == "horas" then
    planilha.carregar(true)
    render()
  elseif chord == "ctrl+r" and secao == "jira" then
    buscarJira(true)
    if selecionado and selecionado.tipo == "jira" then
      edJira.tecla("ctrl+r")
    end
  elseif chord == "ctrl+n" then
    if ehTarefas() then
      campoRev += 1
      render()
    else
      novaNota("")
    end
  elseif selecionado and selecionado.tipo == "nota" then
    edNota.tecla(chord)
  elseif selecionado and selecionado.tipo == "tarefa" then
    edTarefa.tecla(chord)
  elseif selecionado and selecionado.tipo == "jira" then
    edJira.tecla(chord)
  end
end

-- Escolha num menu de contexto (botão direito)
function onMenu(acao, contexto)
  local function achar(lista, campo, valor)
    for _, x in ipairs(lista or {}) do
      if x[campo] == valor then
        return x
      end
    end
    return nil
  end
  menus.executar(acao, contexto, {
    abrir = function(tipo, id)
      if tipo == "jira" and secao ~= "jira" then
        trocarSecao("jira")
      end
      selecionado = nil
      selecionar(tipo, id)
    end,
    janela = function(tipo, id)
      selecionado = nil
      selecionar(tipo, id)
    end,
    escolherCor = function(tipo, id)
      escolhendoCor = (tipo == "nota" and "n:" or "t:") .. id
      render()
    end,
    importar = function()
      panel.close()
      arquivos.importar()
    end,
    avisar = ctx.avisar,
    recarregar = function()
      recarregar()
      render()
    end,
    concluir = function(t)
      concluir(t)
    end,
    apagar = function(tipo, id)
      if tipo == "nota" then
        local n = achar(dados.notas, "arquivo", id)
        if n then
          apagarNota(n)
        end
      elseif tipo == "tarefa" then
        local t = store.tarefa(id)
        if t then
          apagarTarefa(t)
        end
      elseif tipo == "arquivo" then
        confirmando = id -- o menu já é a confirmação
        local item = achar(dados.arquivo, "id", id)
        if item then
          apagarDeVez(item)
        end
      end
    end,
    novaNota = function(conteudo)
      local nome = store.criarNota("", conteudo or "")
      if nome then
        secao = "notas"
        recarregar()
        selecionado = nil
        selecionar("nota", nome, conteudo == nil or conteudo == "")
      end
    end,
    novaTarefa = function()
      trocarSecao("hoje")
      campoRev += 1
      render()
    end,
    restaurar = function(id)
      local item = achar(dados.arquivo, "id", id)
      if item then
        restaurar(item)
      end
    end,
  })
end

noctalia.state.watch("config_rev", function(_)
  if aberto then
    lerConfig()
    render()
  end
end)

noctalia.state.watch("rev", function(_)
  if aberto and store.dir ~= "" then
    recarregar()
    edNota.recarregarDeFora()
    render()
  end
end)
