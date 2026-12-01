--!nonstrict
-- Serviço em segundo plano: lembra das tarefas na hora marcada, dá um resumo
-- de manhã e limpa o Arquivo (se configurado). Os avisos já dados ficam em
-- pluginDataDir()/lembretes.json para não repetir depois de reiniciar.

local store = require("./store.luau")
local tema = require("./tema.luau")
local datas = require("./datas.luau")

local estado = { avisados = {}, resumo = "", limpeza = "" }
local caminhoEstado = nil

local function carregarEstado()
  local dir = noctalia.pluginDataDir()
  if dir == nil then
    return
  end
  caminhoEstado = dir .. "/lembretes.json"
  local bruto = noctalia.readFile(caminhoEstado)
  if bruto then
    local ok, dados = pcall(noctalia.json.decode, bruto)
    if ok and type(dados) == "table" then
      estado.avisados = type(dados.avisados) == "table" and dados.avisados or {}
      estado.resumo = dados.resumo or ""
      estado.limpeza = dados.limpeza or ""
    end
  end
end

local function salvarEstado()
  if caminhoEstado then
    noctalia.writeFile(caminhoEstado, noctalia.json.encode(estado))
  end
end

local function lembrar()
  local antecedencia = (store.config("lembrete_antecedencia", 0) or 0) * 60
  local agora = os.time()
  local hoje = datas.hoje()
  local mudou = false
  local vivos = {}
  for _, t in ipairs(store.tarefas) do
    if not t.feita then
      -- dia que vale (tarefa que repete volta para hoje); lembrete sem data = hoje
      local dia = store.dataEfetiva(t)
      if dia == nil and t.lembretes then
        dia = hoje
      end
      local horarios = dia and store.horarios(t) or {}
      for n, h in ipairs(horarios) do
        local chave = t.id .. "@" .. dia .. " " .. h
        vivos[chave] = true
        local quando = datas.comHora(dia, h)
        -- Dispara no horário (menos a antecedência), e não lembra coisa de mais de 6 h atrás
        if agora >= quando - antecedencia and agora - quando < 6 * 3600 and not estado.avisados[chave] then
          estado.avisados[chave] = agora
          mudou = true
          local partes = { datas.rotulo(dia, h) }
          if #horarios > 1 then
            table.insert(partes, "lembrete " .. n .. " de " .. #horarios)
          end
          if t.repetir then
            table.insert(partes, store.nomeRepeticao(t.repetir))
          end
          if (t.prioridade or 4) < 4 then
            table.insert(partes, tema.prioridades[t.prioridade].nome)
          end
          local corpo = table.concat(partes, "  ·  ")
          if agora < quando then
            corpo = "Em " .. math.ceil((quando - agora) / 60) .. " min  ·  " .. corpo
          end
          noctalia.notify((t.evento and "📅 " or "⏰ ") .. t.titulo, corpo)
        end
      end
    end
  end
  -- Esquece avisos de tarefas que não existem mais (ou mudaram de horário/dia)
  for chave in pairs(estado.avisados) do
    if not vivos[chave] then
      estado.avisados[chave] = nil
      mudou = true
    end
  end
  return mudou
end

local function resumoMatinal()
  if not store.config("resumo_matinal", true) then
    return false
  end
  local hoje = datas.hoje()
  if estado.resumo == hoje or tonumber(os.date("%H")) < 8 then
    return false
  end
  estado.resumo = hoje
  local n, atrasadas = store.contarHoje()
  if n > 0 then
    local corpo = n .. (n == 1 and " tarefa para hoje" or " tarefas para hoje")
    if atrasadas > 0 then
      corpo = corpo .. " (" .. atrasadas .. " atrasada" .. (atrasadas == 1 and "" or "s") .. ")"
    end
    noctalia.notify("☀️ Bom dia!", corpo .. ". Super+N para ver.")
  end
  return true
end

local function limpeza()
  local hoje = datas.hoje()
  if estado.limpeza == hoje then
    return false
  end
  estado.limpeza = hoje
  store.limparArquivo(store.config("limpar_arquivo_dias", 0))
  return true
end

function update()
  if store.dir == "" then
    return
  end
  store.carregar()
  local mudou = false
  if store.config("lembretes", true) then
    mudou = lembrar() or mudou
    mudou = resumoMatinal() or mudou
  end
  mudou = limpeza() or mudou
  if mudou then
    salvarEstado()
  end
end

-- Configurações do plugin mudaram (pasta das notas etc.)
noctalia.state.watch("config_rev", function(_)
  store.configurar()
end)

store.configurar()
carregarEstado()
noctalia.setUpdateInterval(20000)
update()
