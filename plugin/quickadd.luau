--!nonstrict
-- Captura rápida de tarefa em linguagem natural (pt-BR), no estilo Todoist:
--
--   "Ligar pro João amanhã 15h p1 #vermelho"
--     -> título "Ligar pro João", amanhã às 15:00, prioridade 1, cor vermelha
--
-- Entende: hoje/hj, amanhã/amn, depois de amanhã, dias da semana (seg…dom),
-- fim de semana/fds, próxima semana, "em 3 dias/semanas/meses", "dia 15",
-- 25/12, 25/12/2026, horas (15h, 15h30, 15:30, "às 9"), p1–p4 e #cor
-- (pelo nome da cor ou pelo nome que você deu a ela: #trabalho, #pessoal).
-- Vários horários viram lembretes ("às 10h e 12h"); repetição: todo dia,
-- todos os dias, dias úteis, toda semana, toda segunda, todo mês, diariamente.

local datas = require("./datas.luau")
local tema = require("./tema.luau")
local store = require("./store.luau")

local M = {}

local acentos = {
  ["á"] = "a", ["à"] = "a", ["â"] = "a", ["ã"] = "a", ["é"] = "e", ["ê"] = "e",
  ["í"] = "i", ["ó"] = "o", ["ô"] = "o", ["õ"] = "o", ["ú"] = "u", ["ç"] = "c",
  ["Á"] = "a", ["À"] = "a", ["Â"] = "a", ["Ã"] = "a", ["É"] = "e", ["Ê"] = "e",
  ["Í"] = "i", ["Ó"] = "o", ["Ô"] = "o", ["Õ"] = "o", ["Ú"] = "u", ["Ç"] = "c",
}

local function normalizar(palavra)
  local s = palavra:lower()
  for de, para in pairs(acentos) do
    s = s:gsub(de, para)
  end
  return (s:gsub("[%.,;!?]+$", ""))
end

local diasSemana = {
  domingo = 1, dom = 1,
  segunda = 2, seg = 2, ["segunda-feira"] = 2,
  terca = 3, ter = 3, ["terca-feira"] = 3,
  quarta = 4, qua = 4, ["quarta-feira"] = 4,
  quinta = 5, qui = 5, ["quinta-feira"] = 5,
  sexta = 6, sex = 6, ["sexta-feira"] = 6,
  sabado = 7, sab = 7,
}

local coresIngles = {
  red = "vermelho", orange = "laranja", yellow = "amarelo", green = "verde",
  blue = "azul", purple = "roxo", pink = "rosa", gray = "cinza", grey = "cinza",
}

local function hora(h, m)
  h, m = tonumber(h), tonumber(m or 0)
  if h == nil or h > 23 or m > 59 then
    return nil
  end
  return string.format("%02d:%02d", h, m)
end

-- Tenta ler uma hora em `p` (palavra normalizada)
local function lerHora(p)
  local h, m = p:match("^(%d%d?)h(%d%d)$")
  if h then
    return hora(h, m)
  end
  h = p:match("^(%d%d?)h$")
  if h then
    return hora(h, 0)
  end
  h, m = p:match("^(%d%d?):(%d%d)$")
  if h then
    return hora(h, m)
  end
  return nil
end

local function lerDataNumerica(p)
  local d, m, a = p:match("^(%d%d?)[/%-](%d%d?)[/%-](%d%d%d?%d?)$")
  if d == nil then
    d, m = p:match("^(%d%d?)[/%-](%d%d?)$")
  end
  if d == nil then
    return nil
  end
  local hoje = datas.hoje()
  local anoAtual = tonumber(hoje:sub(1, 4))
  local ano = tonumber(a) or anoAtual
  if ano < 100 then
    ano += 2000
  end
  local data = string.format("%04d-%02d-%02d", ano, tonumber(m), tonumber(d))
  if not datas.valida(data) then
    return nil
  end
  -- Sem ano e já passou: é do ano que vem
  if a == nil and datas.diferenca(hoje, data) < 0 then
    data = string.format("%04d-%02d-%02d", ano + 1, tonumber(m), tonumber(d))
  end
  return data
end

function M.interpretar(texto)
  local palavras = {}
  for p in (texto or ""):gmatch("%S+") do
    table.insert(palavras, p)
  end
  local norm = {}
  for i, p in ipairs(palavras) do
    norm[i] = normalizar(p)
  end

  local usado = {}
  local r = { prioridade = 4 }
  local hoje = datas.hoje()
  local horas = {}
  local ultimoFoiHora = false

  local function marcar(i, n)
    for k = i, i + (n or 1) - 1 do
      usado[k] = true
    end
  end

  local i = 1
  while i <= #palavras do
    local p, p2, p3 = norm[i], norm[i + 1], norm[i + 2]
    local consumiu = 0

    local eraHora = false
    if (p == "todo" or p == "todos" or p == "toda" or p == "todas") and p2 ~= nil then
      local j = i + 1
      if norm[j] == "os" or norm[j] == "as" then
        j += 1
      end
      local a, b = norm[j], norm[j + 1]
      if (a == "dia" or a == "dias") and (b == "util" or b == "uteis") then
        r.repetir, consumiu = "uteis", j + 1 - i + 1
      elseif a == "dia" or a == "dias" then
        r.repetir, consumiu = "diario", j - i + 1
      elseif a == "semana" or a == "semanas" then
        r.repetir, consumiu = "semanal", j - i + 1
      elseif a == "mes" or a == "meses" then
        r.repetir, consumiu = "mensal", j - i + 1
      elseif a and diasSemana[a] then
        r.repetir, r.data, consumiu = "semanal", datas.proximoDia(diasSemana[a]), j - i + 1
      end
    elseif p == "diariamente" or p == "diario" then
      r.repetir, consumiu = "diario", 1
    elseif p == "semanalmente" or p == "semanal" then
      r.repetir, consumiu = "semanal", 1
    elseif p == "mensalmente" or p == "mensal" then
      r.repetir, consumiu = "mensal", 1
    elseif (p == "dias" or p == "dia") and (p2 == "uteis" or p2 == "util") then
      r.repetir, consumiu = "uteis", 2
    elseif p == "e" and ultimoFoiHora and p2 ~= nil and (lerHora(p2) or (palavras[i + 1] and tonumber(p2) and tonumber(p2) <= 23 and #horas > 0)) then
      -- "às 10h e 12h": o "e" entre horários some junto
      table.insert(horas, lerHora(p2) or hora(p2, 0))
      consumiu, eraHora = 2, true
    elseif p:match("^p[1-4]$") or p:match("^![1-4]$") then
      r.prioridade = tonumber(p:sub(2))
      consumiu = 1
    elseif p:sub(1, 1) == "#" and #p > 1 then
      local nome = p:sub(2)
      nome = coresIngles[nome] or nome
      local id = store.corPorRotulo(palavras[i]:sub(2)) or (tema.cor(nome) and nome)
      if id then
        r.cor = id
        consumiu = 1
      end
    elseif p == "hoje" or p == "hj" then
      r.data, consumiu = hoje, 1
    elseif p == "depois" and p2 == "de" and (p3 == "amanha" or p3 == "amn") then
      r.data, consumiu = datas.somar(hoje, 2), 3
    elseif p == "amanha" or p == "amn" then
      r.data, consumiu = datas.somar(hoje, 1), 1
    elseif (p == "proxima" or p == "prox") and p2 == "semana" then
      -- próxima segunda-feira (nunca hoje)
      r.data, consumiu = datas.proximoDia(2, datas.somar(hoje, 1)), 2
    elseif (p == "fim" and p2 == "de" and p3 == "semana") then
      r.data, consumiu = datas.proximoDia(7), 3
    elseif p == "fds" then
      r.data, consumiu = datas.proximoDia(7), 1
    elseif (p == "em" or p == "daqui") and p2 ~= nil then
      local j = i + 1
      if p == "daqui" and norm[j] == "a" then
        j += 1
      end
      local n, unidade = tonumber(norm[j]), norm[j + 1]
      if n ~= nil and unidade ~= nil then
        local passo = (unidade:match("^dia") and 1) or (unidade:match("^semana") and 7) or (unidade:match("^mes") and 30)
        if passo then
          r.data = datas.somar(hoje, n * passo)
          consumiu = j + 1 - i + 1
        end
      end
    elseif p == "dia" and tonumber(p2) ~= nil and tonumber(p2) >= 1 and tonumber(p2) <= 31 then
      local d = tonumber(p2)
      local a, m = tonumber(hoje:sub(1, 4)), tonumber(hoje:sub(6, 7))
      for _ = 1, 13 do
        local data = string.format("%04d-%02d-%02d", a, m, d)
        if datas.valida(data) and datas.diferenca(hoje, data) >= 0 then
          r.data = data
          break
        end
        m += 1
        if m > 12 then
          m, a = 1, a + 1
        end
      end
      if r.data then
        consumiu = 2
      end
    elseif diasSemana[p] then
      r.data, consumiu = datas.proximoDia(diasSemana[p]), 1
    elseif lerDataNumerica(p) then
      r.data, consumiu = lerDataNumerica(p), 1
    elseif (p == "as" or p == "@") and p2 ~= nil and lerHora(p2) then
      table.insert(horas, lerHora(p2))
      consumiu, eraHora = 2, true
    elseif (palavras[i]:lower() == "às" or p == "@") and tonumber(p2) and tonumber(p2) <= 23 then
      -- número sozinho só depois de "às" (com acento): "revisar as 3 propostas" não é hora
      table.insert(horas, hora(p2, 0))
      consumiu, eraHora = 2, true
    elseif lerHora(p) then
      table.insert(horas, lerHora(p))
      consumiu, eraHora = 1, true
    end
    ultimoFoiHora = eraHora

    if consumiu > 0 then
      marcar(i, consumiu)
      i += consumiu
    else
      i += 1
    end
  end

  if #horas > 0 then
    table.sort(horas)
    r.hora = horas[1]
    if #horas > 1 then
      r.lembretes = horas
    end
  end

  -- Hora sem data: hoje (ou amanhã, se todos os horários já passaram).
  -- Com repetição, quem escolhe o primeiro dia é a própria tarefa.
  if r.hora and not r.data and not r.repetir then
    r.data = hoje
    if os.time() > datas.comHora(hoje, horas[#horas]) then
      r.data = datas.somar(hoje, 1)
    end
  end

  local resto = {}
  for k, p in ipairs(palavras) do
    if not usado[k] then
      table.insert(resto, p)
    end
  end
  r.titulo = table.concat(resto, " ")
  return r
end

-- Chips para mostrar o que foi entendido enquanto a pessoa digita
function M.chips(r)
  local out = {}
  if r.data then
    local tipo = datas.tipoPrazo(r.data, r.hora)
    table.insert(out, { glyph = "calendar-event", texto = datas.rotulo(r.data, r.hora), cor = tema.prazo[tipo] })
  end
  if r.prioridade and r.prioridade < 4 then
    local pr = tema.prioridades[r.prioridade]
    table.insert(out, { glyph = "flag-filled", texto = pr.curto .. " · " .. pr.nome, cor = pr.hex })
  end
  if r.cor then
    local cor = tema.cor(r.cor)
    table.insert(out, { glyph = "point-filled", texto = store.rotulo(r.cor), cor = cor.hex })
  end
  if r.lembretes and #r.lembretes > 1 then
    table.insert(out, { glyph = "bell", texto = table.concat(r.lembretes, " · "), cor = "#5aa6ff" })
  end
  if r.repetir then
    table.insert(out, { glyph = "repeat", texto = store.nomeRepeticao(r.repetir), cor = "#b18cff" })
  end
  return out
end

return M
