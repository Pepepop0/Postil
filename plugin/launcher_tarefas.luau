--!nonstrict
-- Lançador "td": adicionar tarefa de qualquer lugar, em linguagem natural.
--
--   td                       tarefas de hoje (Enter abre)
--   td Revisar PR sexta 10h p2 #azul   adiciona com prazo, hora, prioridade e cor

local store = require("./store.luau")
local tema = require("./tema.luau")
local datas = require("./datas.luau")
local quickadd = require("./quickadd.luau")
local nav = require("./nav.luau")

local ultimo = ""

local function resumo(r)
  local partes = {}
  if r.data then
    table.insert(partes, datas.rotulo(r.data, r.hora))
  end
  if r.prioridade and r.prioridade < 4 then
    table.insert(partes, tema.prioridades[r.prioridade].curto .. " " .. tema.prioridades[r.prioridade].nome)
  end
  if r.cor then
    table.insert(partes, store.rotulo(r.cor))
  end
  if #partes == 0 then
    return "Sem prazo · dica: amanhã, sexta 9h, p1, #vermelho"
  end
  return table.concat(partes, "  ·  ")
end

function onQuery(query)
  store.configurar()
  local texto = store.aparar(query)
  ultimo = texto
  local linhas = {}
  if texto ~= "" then
    local r = quickadd.interpretar(texto)
    if store.aparar(r.titulo) ~= "" then
      table.insert(linhas, { id = "adicionar", title = "Adicionar: " .. r.titulo, subtitle = resumo(r), glyph = "circle-plus" })
    end
  else
    table.insert(linhas, { id = "lateral", title = "Abrir Tarefas", subtitle = "Painel lateral", glyph = "checkbox" })
  end
  local q = texto:lower()
  for _, g in ipairs(store.visao(texto == "" and "hoje" or "todas")) do
    if not g.feitas then
      for _, t in ipairs(g.tarefas) do
        if q == "" or noctalia.fuzzyScore(texto, t.titulo) ~= nil then
          local sub = t.data and datas.rotulo(t.data, t.hora) or "Sem data"
          if (t.prioridade or 4) < 4 then
            sub = sub .. "  ·  " .. tema.prioridades[t.prioridade].curto
          end
          table.insert(linhas, { id = "abrir:" .. t.id, title = t.titulo, subtitle = g.titulo .. "  ·  " .. sub, glyph = "circle" })
        end
      end
    end
  end
  launcher.setResults(query, linhas)
end

function onActivate(id)
  if id == "adicionar" and ultimo ~= "" then
    local r = quickadd.interpretar(ultimo)
    local t = store.adicionarTarefa(r)
    noctalia.notify("Tarefa adicionada", t.titulo .. (t.data and ("  ·  " .. datas.rotulo(t.data, t.hora)) or ""))
  elseif id == "lateral" then
    nav.lateral("tarefas")
  else
    local tid = id:match("^abrir:(.+)$")
    if tid then
      nav.lateralItem("tarefa", tid)
    end
  end
end
