--!nonstrict
-- Cartão da área de trabalho: tarefas de hoje (dá para concluir daqui) e notas
-- recentes. Clicar abre o item na lateral do app; o título abre a lateral.

local nav = require("./nav.luau")
local store = require("./store.luau")
local tema = require("./tema.luau")
local datas = require("./datas.luau")
local kit = require("./kit.luau")
local anim = require("./anim.luau")
local vidro = require("./vidro.luau")

-- O Noctalia escala o conteúdo para caber na caixa do widget (572x340 no
-- config, menos a margem do vidro); com tamanho fixo nada "vaza".
local LARGURA, ALTURA = 552, 320
local mostrar = store.config("mostrar", "ambos")
local quantidade = store.config("quantidade", 3)
local tarefas, notas = {}, {}

local function abrirLateral(aba)
  nav.lateral(aba)
end

local function abrir(tipo, id)
  nav.lateralItem(tipo, id)
end

local function ler()
  store.carregar()
  tarefas = {}
  for _, g in ipairs(store.visao("hoje")) do
    if not g.feitas then
      for _, t in ipairs(g.tarefas) do
        table.insert(tarefas, t)
      end
    end
  end
  notas = store.notas()
end

local render

-- Fundo de vidro fosco (o wallpaper desfocado atrás do cartão; ver vidro.luau)
local v = vidro.novo(function()
  render()
end)

local function concluir(t)
  anim.para("chk:" .. t.id, 1, 220, 0)
  render()
  anim.depois(500, function()
    store.concluirTarefa(t.id, true)
    ler()
    render()
  end)
end

local function linhaTarefa(t)
  local filhos = {
    kit.checkbox(t.id, t.prioridade, false, function()
      concluir(t)
    end, 18),
    ui.label({ key = "mt-" .. t.id, text = t.titulo, fontSize = 13, maxLines = 1, flexGrow = 1 }),
  }
  local prazo = kit.prazo("mp-" .. t.id, t.data, t.hora)
  if prazo then
    table.insert(filhos, prazo)
  end
  return ui.row({ key = "ml-" .. t.id, gap = 10, align = "center", paddingV = 3, onClick = function()
    abrir("tarefa", t.id)
  end }, filhos)
end

local function linhaNota(n)
  local hex = tema.hex(n.cor)
  return ui.row({ key = "mn-" .. n.arquivo, gap = 10, align = "center", paddingV = 3, onClick = function()
    abrir("nota", n.arquivo)
  end }, {
    ui.box({ key = "mnb-" .. n.arquivo, width = 4, height = 30, radius = 2, fill = hex or "on_surface/0.15" }),
    ui.column({ key = "mnc-" .. n.arquivo, gap = 1, flexGrow = 1 }, {
      ui.label({ key = "mnt-" .. n.arquivo, text = n.titulo, fontSize = 13, fontWeight = "semibold", maxLines = 1 }),
      ui.label({ key = "mns-" .. n.arquivo, text = n.subtitulo ~= "" and n.subtitulo or "Sem texto", fontSize = 11, color = "on_surface_variant", maxLines = 1 }),
    }),
    ui.label({ key = "mnq-" .. n.arquivo, text = datas.relativo(n.mtime), fontSize = 10, color = "on_surface_variant" }),
  })
end

local function cabecalhoSecao(key, glyph, texto, contagem, aba)
  return ui.row({ key = key, gap = 6, align = "center", onClick = function()
    abrirLateral(aba)
  end }, {
    ui.glyph({ key = key .. "-g", name = glyph, size = 13, color = "on_surface_variant" }),
    ui.label({ key = key .. "-t", text = texto, fontSize = 11, fontWeight = "semibold", color = "on_surface_variant", flexGrow = 1 }),
    ui.label({ key = key .. "-n", text = contagem, fontSize = 11, color = "on_surface_variant" }),
  })
end

render = function()
  local corpo = {}
  local n = quantidade
  if mostrar ~= "notas" then
    local _, atrasadas = store.contarHoje()
    table.insert(corpo, cabecalhoSecao("ms-t", "sun", "HOJE", #tarefas == 0 and "" or (#tarefas .. (atrasadas > 0 and (" · " .. atrasadas .. " atrasada" .. (atrasadas == 1 and "" or "s")) or "")), "tarefas"))
    if #tarefas == 0 then
      table.insert(corpo, ui.label({ key = "mt-vazio", text = "Nada para hoje 🎉", fontSize = 13, color = "on_surface_variant" }))
    else
      for i = 1, math.min(#tarefas, mostrar == "tarefas" and n * 2 or n) do
        table.insert(corpo, linhaTarefa(tarefas[i]))
      end
      if #tarefas > n and mostrar ~= "tarefas" then
        table.insert(corpo, ui.label({ key = "mt-mais", text = "+ " .. (#tarefas - n) .. " no painel", fontSize = 11, color = "on_surface_variant" }))
      end
    end
  end
  if mostrar ~= "tarefas" then
    if mostrar == "ambos" then
      table.insert(corpo, ui.separator({ key = "m-sep", color = "outline/0.2" }))
    end
    table.insert(corpo, cabecalhoSecao("ms-n", "notes", "NOTAS RECENTES", tostring(#notas), "notas"))
    if #notas == 0 then
      table.insert(corpo, ui.label({ key = "mn-vazio", text = "Nenhuma nota. Super+N para criar.", fontSize = 13, color = "on_surface_variant" }))
    else
      for i = 1, math.min(#notas, mostrar == "notas" and n * 2 or n) do
        table.insert(corpo, linhaNota(notas[i]))
      end
    end
  end

  desktopWidget.render(v.envolver(ui.column({ key = "mesa", width = LARGURA, height = ALTURA, paddingH = 6, paddingV = 4, gap = 8 }, {
    ui.row({ key = "m-cab", gap = 10, align = "center", onClick = function()
      abrirLateral(nil)
    end }, {
      ui.column({ key = "m-logo", width = 28, height = 28, radius = 4, align = "center", justify = "center", fill = "primary" }, {
        ui.glyph({ key = "m-logo-g", name = "notebook", size = 16, color = "on_primary" }),
      }),
      ui.label({ key = "m-titulo", text = "Notas e tarefas", fontSize = 15, fontWeight = "bold", flexGrow = 1 }),
      ui.label({ key = "m-atalho", text = "Super+N", fontSize = 11, color = "on_surface_variant" }),
    }),
    ui.column({ key = "m-corpo", gap = 6, flexGrow = 1 }, corpo),
  })))
end

function update()
  -- Relê de tempos em tempos: pega o virar do dia e mudanças feitas por fora
  -- (outro editor, sincronização); as mudanças daqui chegam na hora pelo "rev"
  ler()
  render()
end

function onFrameTick(dt)
  if not anim.passo(dt) then
    desktopWidget.setNeedsFrameTick(false)
  end
  render()
end

anim.configurar(store.config("animacoes", true), store.config("velocidade_animacao", "normal"), function()
  desktopWidget.setNeedsFrameTick(true)
end)
store.configurar()
noctalia.setUpdateInterval(30000)
noctalia.state.watch("rev", function(_)
  ler()
  render()
end)
ler()
render()
