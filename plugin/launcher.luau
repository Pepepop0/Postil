--!nonstrict
-- Lançador "nt": busca e captura de notas.
--
--   nt              notas recentes, abrir o painel/a janela, nota da área de transferência
--   nt <texto>      criar nota com esse título, ou abrir uma nota que combine

local store = require("./store.luau")
local nav = require("./nav.luau")

local MAX = 8
local ultimo = ""

local function linhaCurta(texto)
  local s = store.aparar(texto):gsub("%s+", " ")
  if utf8.len(s) and utf8.len(s) > 70 then
    s = s:sub(1, utf8.offset(s, 70) - 1) .. "…"
  end
  return s
end

function onQuery(query)
  store.configurar()
  local texto = store.aparar(query)
  ultimo = texto
  local linhas = {}
  if texto ~= "" then
    table.insert(linhas, { id = "criar", title = "Nova nota: " .. texto, subtitle = "Criar e começar a escrever", glyph = "file-plus" })
  else
    table.insert(linhas, { id = "lateral", title = "Abrir Notas", subtitle = "Painel lateral · Super+N", glyph = "layout-sidebar" })
    table.insert(linhas, { id = "janela", title = "Abrir janela grande", subtitle = "Notas, tarefas e arquivo lado a lado", glyph = "arrows-maximize" })
    local clip = noctalia.clipboardText()
    if type(clip) == "string" and store.aparar(clip) ~= "" then
      table.insert(linhas, { id = "clip", title = "Nova nota da área de transferência", subtitle = linhaCurta(clip), glyph = "clipboard-plus" })
    end
  end
  local achadas = {}
  for _, n in ipairs(store.notas()) do
    local alvo = n.titulo .. " " .. n.subtitulo
    local nota = texto == "" and 0 or noctalia.fuzzyScore(texto, alvo)
    if nota ~= nil then
      table.insert(achadas, { n = n, nota = nota })
    end
  end
  table.sort(achadas, function(a, b)
    if a.nota ~= b.nota then
      return a.nota > b.nota
    end
    return a.n.mtime > b.n.mtime
  end)
  for i = 1, math.min(#achadas, MAX) do
    local n = achadas[i].n
    table.insert(linhas, {
      id = "abrir:" .. n.arquivo,
      title = n.titulo,
      subtitle = n.subtitulo ~= "" and linhaCurta(n.subtitulo) or "Sem texto",
      glyph = n.fixada and "pinned" or "notes",
    })
  end
  launcher.setResults(query, linhas)
end

function onActivate(id)
  if id == "criar" and ultimo ~= "" then
    local nome = store.criarNota(ultimo, "")
    if nome then
      nav.lateralItem("nota", nome)
    end
  elseif id == "clip" then
    local clip = noctalia.clipboardText()
    if type(clip) == "string" and store.aparar(clip) ~= "" then
      local nome = store.criarNota("", clip)
      if nome then
        nav.lateralItem("nota", nome)
      end
    end
  elseif id == "lateral" then
    nav.lateral("notas")
  elseif id == "janela" then
    nav.abrirJanela()
  else
    local arquivo = id:match("^abrir:(.+)$")
    if arquivo then
      nav.lateralItem("nota", arquivo)
    end
  end
end
