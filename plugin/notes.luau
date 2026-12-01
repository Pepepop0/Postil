--!nonstrict
-- Widget da barra. Clique abre a lateral (ou o ticket do cronômetro, se rodando);
-- clique direito abre a janela grande; a roda do mouse troca o que ele mostra:
-- tarefas de hoje → próximo lembrete → horas do Jira hoje.

local store = require("./store.luau")
local jira = require("./jira.luau")
local datas = require("./datas.luau")
local nav = require("./nav.luau")

local glyph = noctalia.getConfig("glyph")
local MODOS = { "tarefas", "lembrete", "horas" }

local function modoAtual()
  local m = noctalia.state.get("barra_modo")
  for _, x in ipairs(MODOS) do
    if x == m then
      return m
    end
  end
  return "tarefas"
end

-- Próximo lembrete de hoje: horário e tarefa (ou nil)
local function proximoLembrete()
  local hoje, agora = datas.hoje(), os.date("%H:%M")
  local melhorH, melhorT
  for _, t in ipairs(store.tarefas) do
    if not t.feita and store.dataEfetiva(t) == hoje then
      for _, h in ipairs(store.horarios(t)) do
        if h >= agora and (melhorH == nil or h < melhorH) then
          melhorH, melhorT = h, t
        end
      end
    end
  end
  return melhorH, melhorT
end

local function render()
  store.carregar()
  -- Cronômetro do Jira rodando: mostra o ticket e o tempo
  local c = jira.cronometro()
  if c then
    barWidget.setGlyph("player-play")
    barWidget.setText(c.key .. " " .. jira.formatarDuracao(os.time() - c.inicio))
    barWidget.setTooltip("Cronômetro do Jira: " .. c.key .. " — " .. (c.resumo or "") .. "\nClique para abrir")
    return
  end
  local modo = modoAtual()
  if modo == "lembrete" then
    local h, t = proximoLembrete()
    barWidget.setGlyph("bell")
    barWidget.setText(h or "")
    barWidget.setTooltip(h and ("Próximo lembrete: " .. h .. " — " .. t.titulo) or "Nenhum lembrete pelo resto de hoje" .. "\n(role para trocar o que aparece aqui)")
    return
  elseif modo == "horas" and jira.configurado() then
    local total = jira.totalDia()
    local meta = jira.jornada()[datas.diaDaSemana(datas.hoje())] * 3600
    barWidget.setGlyph("clock-hour-4")
    barWidget.setText((total > 0 and jira.horasCurtas(total) or "0") .. (meta > 0 and ("/" .. jira.horasCurtas(meta)) or ""))
    barWidget.setTooltip("Horas apontadas hoje pelo painel" .. (meta > 0 and (" (meta " .. jira.formatarDuracao(meta) .. ")") or "") .. "\n(role para trocar o que aparece aqui)")
    return
  end
  local n, atrasadas = store.contarHoje()
  barWidget.setGlyph(glyph)
  barWidget.setText(n > 0 and tostring(n) or "")
  local dica = "Notas e tarefas"
  if n > 0 then
    dica = dica .. " — " .. n .. (n == 1 and " tarefa" or " tarefas") .. " para hoje"
    if atrasadas > 0 then
      dica = dica .. " (" .. atrasadas .. " atrasada" .. (atrasadas == 1 and "" or "s") .. ")"
    end
  end
  barWidget.setTooltip(dica .. "\nClique: lateral · direito: janela grande · roda: trocar o que aparece")
end

function update()
  render()
end

function onClick()
  local c = jira.cronometro()
  if c then
    noctalia.state.set("abrir", { tipo = "jira", id = c.key })
    noctalia.togglePanel("pedro/notas-rapidas:editor")
    return
  end
  nav.lateral()
end

-- Botão direito: a janela (app)
function onRightClick()
  nav.abrirApp()
end

-- Roda: um passo por gesto troca o modo
function onScroll(axis, steps, comecaGesto)
  if axis ~= "vertical" or not comecaGesto then
    return
  end
  local atual = modoAtual()
  local i = 1
  for k, m in ipairs(MODOS) do
    if m == atual then
      i = k
    end
  end
  i = ((i - 1 + (steps > 0 and 1 or -1)) % #MODOS) + 1
  noctalia.state.set("barra_modo", MODOS[i])
  render()
end

store.configurar()
noctalia.setUpdateInterval(30000)
noctalia.state.watch("rev", function(_)
  render()
end)
noctalia.state.watch("config_rev", function(_)
  render()
end)
render()
