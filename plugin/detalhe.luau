--!nonstrict
-- Painel de detalhe da lateral: abre a nota ou tarefa pedida em
-- noctalia.state "abrir" ({ tipo, id, novo }).
--
--   Esc / ←      voltar para a lista (o Esc é do Noctalia; ver voltar-lista.py)
--   Alt+↑/↓      item anterior / próximo da lista    Ctrl+N  nova nota
--   Ctrl+E       ver formatado (nota)                 Ctrl+P  fixar (nota) / prioridade (tarefa)
--   Ctrl+Enter   concluir (tarefa)                    Ctrl+S  salvar já    F2  renomear

local store = require("./store.luau")
local anim = require("./anim.luau")
local kit = require("./kit.luau")
local editor = require("./editor.luau")
local nav = require("./nav.luau")
local jiraUi = require("./jira_ui.luau")

local tipo = "nota"
local aviso = nil
local saindoPorAqui = false -- o próprio painel trocou de tela (voltar, apagar, X)
local AVISO_MS = 4000
local aberto = false

local render

local ctx = {}
local edNota = editor.nota(ctx)
local edTarefa = editor.tarefa(ctx)
local edJira = jiraUi.detalhe(ctx)

local function ed()
  if tipo == "nota" then
    return edNota
  elseif tipo == "jira" then
    return edJira
  end
  return edTarefa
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
  ed().salvar()
  saindoPorAqui = true
  nav.voltarLateral()
end

function ctx.aoTrocar(novoTipo, id)
  tipo = novoTipo
  noctalia.state.set("escolhido", (novoTipo == "nota" and "n:" or "t:") .. id)
  ed().abrir(id, false)
  render()
end

function ctx.aoRenomear(novo)
  noctalia.state.set("escolhido", "n:" .. novo)
end

local function abrirNaJanela()
  ed().salvar()
  saindoPorAqui = true
  if tipo == "nota" then
    nav.abrirJanela("nota", edNota.arquivo)
  elseif tipo == "jira" then
    nav.abrirJanela("jira", edJira.key)
  else
    nav.abrirJanela("tarefa", edTarefa.id)
  end
end

-- Alt+↑/↓: anda pela lista sem voltar para ela
local function passo(delta)
  store.carregar()
  local ids = {}
  local atual
  if tipo == "jira" then
    for _, i in ipairs(noctalia.state.get("jira:" .. (noctalia.state.get("jira_filtro") or "minhas")) or {}) do
      table.insert(ids, i.key)
    end
    atual = edJira.key
  elseif tipo == "nota" then
    for _, n in ipairs(store.notas()) do
      table.insert(ids, n.arquivo)
    end
    atual = edNota.arquivo
  else
    for _, g in ipairs(store.visao(noctalia.state.get("ultima_visao") or "hoje")) do
      for _, t in ipairs(g.tarefas) do
        table.insert(ids, t.id)
      end
    end
    atual = edTarefa.id
  end
  local pos = 1
  for i, id in ipairs(ids) do
    if id == atual then
      pos = i
    end
  end
  local alvo = ids[math.clamp(pos + delta, 1, #ids)]
  if alvo and alvo ~= atual then
    if tipo == "jira" then
      edJira.abrir(alvo)
      noctalia.state.set("escolhido", "j:" .. alvo)
      render()
    else
      ctx.aoTrocar(tipo, alvo)
    end
  end
end

local function novaNota()
  ed().salvar()
  local nome = store.criarNota("", "")
  if nome then
    tipo = "nota"
    edNota.abrir(nome, true)
    noctalia.state.set("escolhido", "n:" .. nome)
    render()
  end
end

render = function()
  if not aberto then
    return
  end
  local filhos = {
    ed().arvore({ voltar = true, janela = abrirNaJanela, largura = 372, alturaMinima = 1000 }),
  }
  local a = kit.aviso("aviso", aviso)
  if a then
    table.insert(filhos, a)
  end
  panel.render(ui.column({ key = "raiz", flexGrow = 1, gap = 12, align = "stretch" }, filhos))
end

function onOpen(_contexto)
  aberto = true
  store.configurar()
  anim.configurar(store.config("animacoes", true), store.config("velocidade_animacao", "normal"), function()
    panel.setNeedsFrameTick(true)
  end)
  panel.setWantsSecondTicks(true)
  saindoPorAqui = false
  aviso = nil
  local pedido = noctalia.state.get("abrir")
  -- Também abre por contexto: noctalia msg panel-open …:editor "nota:Arquivo.md" / "tarefa:<id>"
  if type(_contexto) == "string" then
    local t, id = _contexto:match("^(%a+):(.+)$")
    if (t == "nota" or t == "tarefa" or t == "jira") and id then
      pedido = { tipo = t, id = id }
    end
  end
  if type(pedido) == "table" and pedido.id then
    tipo = (pedido.tipo == "tarefa" or pedido.tipo == "jira") and pedido.tipo or "nota"
    noctalia.state.set("abrir", nil)
    if tipo == "jira" then
      edJira.abrir(pedido.id, pedido.duracao)
    else
      ed().abrir(pedido.id, pedido.novo)
    end
  else
    -- Reaberto sem pedido (ex.: voltou de outra tela): continua no mesmo item
    local atual = (tipo == "nota" and edNota.arquivo) or (tipo == "jira" and edJira.key) or edTarefa.id
    if atual == nil then
      saindoPorAqui = true
      nav.voltarLateral()
      return
    end
    if tipo == "jira" then
      edJira.abrir(atual)
    else
      ed().abrir(atual, false)
    end
  end
  render()
end

function onClose()
  aberto = false
  edNota.salvar()
  edTarefa.salvar()
  panel.setNeedsFrameTick(false)
  if saindoPorAqui then
    saindoPorAqui = false
  else
    -- Fechou sem ser por aqui: pode ter sido o Esc, que deve voltar para a lista
    noctalia.runAsync({ "python3", noctalia.pluginDir() .. "/voltar-lista.py" })
  end
end

function update()
  ed().tique()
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
  if chord == "alt+Left" then
    ctx.voltar()
  elseif chord == "alt+Up" then
    passo(-1)
  elseif chord == "alt+Down" then
    passo(1)
  elseif chord == "ctrl+n" then
    novaNota()
  else
    ed().tecla(chord)
  end
end

noctalia.state.watch("config_rev", function(_)
  if aberto then
    render()
  end
end)

noctalia.state.watch("rev", function(_)
  if store.dir ~= "" then
    store.carregar()
    ed().recarregarDeFora()
    render()
  end
end)
