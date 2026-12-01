--!nonstrict
-- Datas como texto "AAAA-MM-DD" (e horas "HH:MM"), sempre no fuso local.
-- As contas usam meio-dia para não tropeçar no horário de verão.

local M = {}

M.semana = { "domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado" }
M.semanaCurta = { "dom", "seg", "ter", "qua", "qui", "sex", "sáb" }
M.meses = { "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez" }
M.mesesLongos = {
  "janeiro", "fevereiro", "março", "abril", "maio", "junho",
  "julho", "agosto", "setembro", "outubro", "novembro", "dezembro",
}

-- O os.time(tabela) do Luau lê a tabela como UTC (o do Lua comum, como hora
-- local). Para horários de verdade (lembretes, "atrasada às 15h") use
-- M.epochLocal, que acerta nos dois casos. As contas só de data usam meio-dia
-- e não sofrem com isso.
local function interpretaLocal()
  local agora = os.time()
  return os.time(os.date("*t", agora)) == agora
end

-- Diferença do fuso local para o UTC, em segundos (ex.: -10800 em Recife)
function M.fuso()
  local agora = os.time()
  return os.time(os.date("*t", agora)) - os.time(os.date("!*t", agora))
end

-- { year, month, day, hour, min, sec } em hora LOCAL -> instante (unix)
function M.epochLocal(campos)
  local t = os.time(campos)
  if interpretaLocal() then
    return t
  end
  return t - M.fuso()
end

-- { year, month, day, hour, min, sec } em UTC -> instante (unix)
function M.epochUtc(campos)
  local t = os.time(campos)
  if interpretaLocal() then
    return t + M.fuso()
  end
  return t
end

local function meioDia(ano, mes, dia)
  return os.time({ year = ano, month = mes, day = dia, hour = 12, min = 0, sec = 0 })
end

function M.partes(data)
  local a, m, d = string.match(data or "", "^(%d+)%-(%d+)%-(%d+)$")
  if a == nil then
    return nil
  end
  return tonumber(a), tonumber(m), tonumber(d)
end

function M.deTempo(t)
  return os.date("%Y-%m-%d", t)
end

function M.hoje()
  return os.date("%Y-%m-%d")
end

function M.valida(data)
  local a, m, d = M.partes(data)
  if a == nil or m < 1 or m > 12 or d < 1 or d > 31 then
    return false
  end
  local t = os.date("*t", meioDia(a, m, d))
  return t.month == m and t.day == d
end

function M.somar(data, dias)
  local a, m, d = M.partes(data)
  return M.deTempo(meioDia(a, m, d) + dias * 86400)
end

-- Diferença em dias (b - a)
function M.diferenca(a, b)
  local a1, m1, d1 = M.partes(a)
  local a2, m2, d2 = M.partes(b)
  return math.floor((meioDia(a2, m2, d2) - meioDia(a1, m1, d1)) / 86400 + 0.5)
end

-- 1 = domingo … 7 = sábado
function M.diaDaSemana(data)
  local a, m, d = M.partes(data)
  return os.date("*t", meioDia(a, m, d)).wday
end

-- Próxima data (hoje inclusive) que cai no dia da semana pedido
function M.proximoDia(wday, aPartirDe)
  local base = aPartirDe or M.hoje()
  local delta = (wday - M.diaDaSemana(base)) % 7
  return M.somar(base, delta)
end

function M.comHora(data, hora)
  local a, m, d = M.partes(data)
  local h, mi = string.match(hora or "", "^(%d+):(%d+)$")
  return M.epochLocal({ year = a, month = m, day = d, hour = tonumber(h) or 23, min = tonumber(mi) or 59, sec = 0 })
end

-- Classifica um prazo: "atrasada", "hoje", "amanha", "semana" ou "futura"
function M.tipoPrazo(data, hora)
  if data == nil then
    return nil
  end
  local hoje = M.hoje()
  local dias = M.diferenca(hoje, data)
  if dias < 0 then
    return "atrasada"
  end
  if dias == 0 then
    if hora ~= nil and os.time() > M.comHora(data, hora) then
      return "atrasada"
    end
    return "hoje"
  end
  if dias == 1 then
    return "amanha"
  end
  if dias < 7 then
    return "semana"
  end
  return "futura"
end

-- "Hoje", "Amanhã", "Ontem", "Sexta", "3 nov", "3 nov 2027"
function M.rotulo(data, hora)
  if data == nil then
    return nil
  end
  local hoje = M.hoje()
  local dias = M.diferenca(hoje, data)
  local texto
  if dias == 0 then
    texto = "Hoje"
  elseif dias == 1 then
    texto = "Amanhã"
  elseif dias == -1 then
    texto = "Ontem"
  elseif dias > 1 and dias < 7 then
    local nome = M.semana[M.diaDaSemana(data)]
    texto = nome:sub(1, 1):upper() .. nome:sub(2)
  else
    local a, m, d = M.partes(data)
    texto = d .. " " .. M.meses[m]
    if a ~= tonumber(os.date("%Y")) then
      texto = texto .. " " .. a
    end
  end
  if hora ~= nil and hora ~= "" then
    texto = texto .. " · " .. hora
  end
  return texto
end

-- Cabeçalho de grupo: "Hoje · ter 27 out"
function M.cabecalho(data)
  local a, m, d = M.partes(data)
  local base = M.semanaCurta[M.diaDaSemana(data)] .. " " .. d .. " " .. M.meses[m]
  local dias = M.diferenca(M.hoje(), data)
  if dias == 0 then
    return "Hoje · " .. base
  elseif dias == 1 then
    return "Amanhã · " .. base
  end
  local nome = M.semana[M.diaDaSemana(data)]
  return nome:sub(1, 1):upper() .. nome:sub(2) .. " · " .. d .. " " .. M.meses[m]
end

-- "agora", "há 5 min", "há 3 h", "ontem", "há 4 dias", "3 nov"
function M.relativo(t)
  if t == nil or t == 0 then
    return ""
  end
  local s = os.time() - t
  if s < 60 then
    return "agora"
  elseif s < 3600 then
    return "há " .. math.floor(s / 60) .. " min"
  elseif s < 86400 and os.date("%Y-%m-%d", t) == M.hoje() then
    return "há " .. math.floor(s / 3600) .. " h"
  end
  local dias = M.diferenca(os.date("%Y-%m-%d", t), M.hoje())
  if dias == 1 then
    return "ontem"
  elseif dias < 7 then
    return "há " .. dias .. " dias"
  end
  local a, m, d = M.partes(os.date("%Y-%m-%d", t))
  if a ~= tonumber(os.date("%Y")) then
    return d .. " " .. M.meses[m] .. " " .. a
  end
  return d .. " " .. M.meses[m]
end

-- Cabeçalho das notas por dia: "Hoje (quarta)", "Ontem (terça)",
-- "Segunda · 26 out", "22 out (quinta)", "22 out 2025 (quarta)"
function M.rotuloDia(dia)
  local a, m, d = M.partes(dia)
  local nome = M.semana[M.diaDaSemana(dia)]
  local dias = M.diferenca(dia, M.hoje())
  if dias == 0 then
    return "Hoje (" .. nome .. ")"
  elseif dias == 1 then
    return "Ontem (" .. nome .. ")"
  elseif dias > 1 and dias < 7 then
    return nome:sub(1, 1):upper() .. nome:sub(2) .. " · " .. d .. " " .. M.meses[m]
  end
  local texto = d .. " " .. M.meses[m]
  if a ~= tonumber(os.date("%Y")) then
    texto = texto .. " " .. a
  end
  return texto .. " (" .. nome .. ")"
end

-- "terça, 27 de outubro"
function M.extenso()
  local t = os.date("*t")
  return M.semana[t.wday] .. ", " .. t.day .. " de " .. M.mesesLongos[t.month]
end

return M
