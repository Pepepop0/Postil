--!nonstrict
-- Cores e medidas do visual. As cores das notas/tarefas são fixas (escolhidas
-- para fundo escuro); o resto usa os papéis do tema do Noctalia, que seguem o
-- papel de parede.

local M = {}

M.cores = {
  { id = "vermelho", nome = "Vermelho", hex = "#f0606a" },
  { id = "laranja", nome = "Laranja", hex = "#f59e4b" },
  { id = "amarelo", nome = "Amarelo", hex = "#f4cf52" },
  { id = "verde", nome = "Verde", hex = "#4fcf8f" },
  { id = "azul", nome = "Azul", hex = "#5aa6ff" },
  { id = "roxo", nome = "Roxo", hex = "#b18cff" },
  { id = "rosa", nome = "Rosa", hex = "#f479b8" },
  { id = "cinza", nome = "Cinza", hex = "#a0a7b4" },
}

local porId = {}
for _, cor in ipairs(M.cores) do
  porId[cor.id] = cor
end

function M.cor(id)
  return id ~= nil and porId[id] or nil
end

function M.hex(id)
  local cor = M.cor(id)
  return cor and cor.hex or nil
end

-- "#rrggbb" + alfa (0..1) -> "#rrggbbaa"
function M.alfa(hex, a)
  return hex .. string.format("%02x", math.floor(math.clamp(a, 0, 1) * 255 + 0.5))
end

-- Prioridades no estilo Todoist: P1 é a mais urgente, P4 é "sem prioridade".
M.prioridades = {
  [1] = { nome = "Urgente", curto = "P1", hex = "#f0606a" },
  [2] = { nome = "Alta", curto = "P2", hex = "#f59e4b" },
  [3] = { nome = "Média", curto = "P3", hex = "#5aa6ff" },
  [4] = { nome = "Sem prioridade", curto = "P4", hex = nil },
}

-- Cores dos prazos
M.prazo = {
  atrasada = "#f0606a",
  hoje = "#4fcf8f",
  amanha = "#f59e4b",
  semana = "#b18cff",
  futura = "on_surface_variant",
}

-- Medidas (px lógicos); "compacta" encolhe espaçamentos.
function M.medidas(densidade)
  local compacta = densidade == "compacta"
  return {
    compacta = compacta,
    raio = 6,
    raioPequeno = 4,
    padCartao = compacta and 9 or 13,
    padCartaoH = compacta and 12 or 14,
    gapLista = compacta and 4 or 6,
    titulo = 14,
    sub = 12,
    meta = 11,
  }
end

-- Fundo de um cartão conforme o estado (escolhido > hover > normal)
function M.fundoCartao(corHex, estilo, escolhido, hover)
  if escolhido then
    return "primary/0.16"
  end
  if corHex ~= nil and estilo ~= "barra" then
    return M.alfa(corHex, 0.09 + 0.07 * hover)
  end
  return string.format("on_surface/%.3f", 0.035 + 0.045 * hover)
end

function M.bordaCartao(corHex, estilo, escolhido)
  if escolhido then
    return "primary/0.55"
  end
  if corHex ~= nil and estilo ~= "barra" then
    return M.alfa(corHex, 0.28)
  end
  return "outline/0.25"
end

return M
