--!nonstrict
-- Animações movidas pelo script: valores numéricos que andam até um alvo a cada
-- quadro (onFrameTick). O painel liga o tique quando algo começa a se mover e
-- desliga quando tudo para, para não gastar CPU com o painel parado.
--
--   anim.para("hover:x", 1, 140)          -- vai até 1 em 140 ms
--   anim.valor("hover:x", 0)              -- valor atual (0 se nunca animado)
--   anim.depois(600, function() … end)    -- agenda algo no relógio das animações

local M = {}

local valores = {} -- chave -> { v, de, ate, t, dur, atraso }
local agendados = {}
local ligado = true
local fator = 1.0
local acordar = function() end

function M.configurar(habilitado, velocidade, fnAcordar)
  ligado = habilitado ~= false
  fator = (velocidade == "rapida" and 0.6) or (velocidade == "suave" and 1.6) or 1.0
  acordar = fnAcordar or acordar
end

function M.ligado()
  return ligado
end

local function suave(p)
  -- ease-out cúbico: rápido no começo, assenta devagar
  local q = 1 - p
  return 1 - q * q * q
end

function M.para(chave, alvo, duracao, de, atraso)
  local atual = valores[chave]
  if not ligado or duracao == nil or duracao <= 0 then
    valores[chave] = { v = alvo, ate = alvo }
    return
  end
  local inicio = de
  if inicio == nil then
    inicio = atual and atual.v or alvo
  end
  if atual and atual.ate == alvo and atual.dur and de == nil then
    return -- já está indo para lá
  end
  valores[chave] = { v = inicio, de = inicio, ate = alvo, t = 0, dur = duracao * fator, atraso = (atraso or 0) * fator }
  acordar()
end

function M.fixar(chave, v)
  valores[chave] = { v = v, ate = v }
end

function M.valor(chave, padrao)
  local s = valores[chave]
  if s == nil then
    return padrao
  end
  return s.v
end

function M.alvo(chave)
  local s = valores[chave]
  return s and s.ate or nil
end

function M.esquecer(prefixo)
  for k in pairs(valores) do
    if k:sub(1, #prefixo) == prefixo then
      valores[k] = nil
    end
  end
end

function M.depois(ms, fn)
  if not ligado then
    ms = 0
  end
  table.insert(agendados, { faltam = ms * (ligado and fator or 1), fn = fn })
  acordar()
end

-- Avança tudo `dt` ms; devolve true se ainda há algo se movendo
function M.passo(dt)
  local ativo = false
  for _, s in pairs(valores) do
    if s.dur ~= nil then
      if s.atraso and s.atraso > 0 then
        s.atraso -= dt
        ativo = true
      else
        s.t += dt
        local p = math.min(1, s.t / s.dur)
        s.v = s.de + (s.ate - s.de) * suave(p)
        if p >= 1 then
          s.v = s.ate
          s.dur = nil
        else
          ativo = true
        end
      end
    end
  end
  if #agendados > 0 then
    local prontos = {}
    local resto = {}
    for _, a in ipairs(agendados) do
      a.faltam -= dt
      table.insert(a.faltam <= 0 and prontos or resto, a)
    end
    agendados = resto
    for _, a in ipairs(prontos) do
      a.fn()
    end
    if #agendados > 0 then
      ativo = true
    end
  end
  return ativo
end

return M
