--!nonstrict
-- Formatação de markdown na caixa de texto do editor (negrito, itálico, listas…).
--
-- O Noctalia não conta ao plugin onde está o cursor nem o que está selecionado,
-- então a formatação é feita pelo teclado, com o ydotool:
--   • trechos (negrito etc.): recorta a seleção (Ctrl+X), digita o marcador,
--     cola a seleção (Ctrl+V) e digita o marcador; sem seleção, digita o par e
--     volta o cursor para o meio;
--   • linhas (título, lista, citação): digita um marcador no cursor e o procura
--     no texto para saber quantos caracteres faltam até o começo da linha (o
--     Home vai ao começo da linha *visual*, que num parágrafo quebrado é o meio).
-- Botões tiram o foco da caixa: antes de tudo, Shift+Tab o devolve (ela é o
-- último elemento focável do painel) e a seleção continua onde estava.
--
-- Marcadores com só letras, números, espaço e * # - > . são digitados (saem
-- iguais em qualquer teclado); o resto ([ ] ~ `) vai pela área de transferência,
-- que volta ao que era no fim.
--
--   local fmt = formatar.novo(function() return ed.buffer end)
--   fmt.envolver("**", "**", refocar)   fmt.prefixar("- ", refocar)

local M = {}

local K = { ctrl = 29, shift = 42, tab = 15, x = 45, v = 47, left = 105, home = 102, backspace = 14, delete = 111 }
local MARCA = "*#*#*" -- digitável em qualquer layout e improvável num texto
local SEGURO = "^[%w %*#%-%>%.]*$"
local LIMITE = 4000 -- passos de seta no máximo (parágrafos enormes)

function M.disponivel()
  return noctalia.commandExists("ydotool")
end

local function combo(...)
  local codigos = { ... }
  local partes = {}
  for _, c in ipairs(codigos) do
    table.insert(partes, c .. ":1")
  end
  for i = #codigos, 1, -1 do
    table.insert(partes, codigos[i] .. ":0")
  end
  return "ydotool key -d 0 " .. table.concat(partes, " ")
end

local function repetir(codigo, n)
  if n <= 0 then
    return nil
  end
  local partes = {}
  for _ = 1, math.min(n, LIMITE) do
    table.insert(partes, codigo .. ":1 " .. codigo .. ":0")
  end
  return "ydotool key -d 0 " .. table.concat(partes, " ")
end

local function digitavel(texto)
  return texto:match(SEGURO) ~= nil
end

local function digitar(texto)
  if texto == "" then
    return nil
  end
  return "ydotool type -d 1 -H 1 -- '" .. texto .. "'" -- só caracteres seguros chegam aqui
end

local function tamanho(texto)
  return utf8.len(texto) or #texto
end

function M.novo(lerTexto)
  local f = { ocupado = false }

  -- Roda os comandos em sequência e chama `depois`. Passos vazios (nil) são
  -- pulados — por isso os comandos vêm como argumentos: numa tabela, o ipairs
  -- pararia no primeiro nil. A folga no fim é para o Noctalia processar as teclas
  -- antes de o próximo passo ler o texto.
  local function rodar(depois, ...)
    local lista = {}
    for i = 1, select("#", ...) do
      local c = select(i, ...)
      if c then
        table.insert(lista, c)
      end
    end
    table.insert(lista, "sleep 0.03")
    noctalia.runAsync({ "sh", "-c", table.concat(lista, "; ") }, function(_)
      if depois then
        depois()
      end
    end, 15000)
  end

  -- Botão: Shift+Tab devolve o foco à caixa. Atalho (Ctrl+B…): o Ctrl ainda
  -- está apertado quando a digitação começa e viraria Ctrl+*; espera um pouco e
  -- solta os modificadores antes
  local function refoco(refocar)
    if refocar then
      return combo(K.shift, K.tab)
    end
    return "sleep 0.15; ydotool key -d 0 29:0 97:0 42:0 54:0 56:0 100:0"
  end

  local function terminar(original, mexeu)
    if mexeu and original ~= nil then
      noctalia.copyToClipboard(original, "text/plain")
    end
    f.ocupado = false
  end

  -- Envolve a seleção (ou o cursor) com `antes` e `depois`
  function f.envolver(antes, depois, refocar)
    if f.ocupado or not M.disponivel() then
      return
    end
    f.ocupado = true
    local original = noctalia.clipboardText()
    local tamanhoAntes = #lerTexto()
    rodar(function()
      local temSelecao = #lerTexto() < tamanhoAntes
      local seguro = digitavel(antes) and digitavel(depois)
      if temSelecao and seguro then
        -- a seleção está na área de transferência (o recortar acabou de pôr lá)
        rodar(function()
          terminar(original, true)
        end, digitar(antes), combo(K.ctrl, K.v), digitar(depois))
      elseif temSelecao then
        local selecao = noctalia.clipboardText() or ""
        noctalia.copyToClipboard(antes .. selecao .. depois, "text/plain")
        rodar(function()
          terminar(original, true)
        end, combo(K.ctrl, K.v))
      elseif seguro then
        rodar(function()
          terminar(original, false)
        end, digitar(antes .. depois), repetir(K.left, tamanho(depois)))
      else
        noctalia.copyToClipboard(antes .. depois, "text/plain")
        rodar(function()
          terminar(original, true)
        end, combo(K.ctrl, K.v), repetir(K.left, tamanho(depois)))
      end
    end, refoco(refocar), combo(K.ctrl, K.x))
  end

  -- Põe `prefixo` no começo da linha do cursor; se a linha já começa com ele, tira
  function f.prefixar(prefixo, refocar)
    if f.ocupado or not M.disponivel() then
      return
    end
    f.ocupado = true
    local original = noctalia.clipboardText()
    rodar(function()
      local texto = lerTexto()
      local p = texto:find(MARCA, 1, true)
      if p == nil then
        f.ocupado = false
        return
      end
      local inicio = 1
      local i = texto:find("\n", 1, true)
      while i and i < p do
        inicio = i + 1
        i = texto:find("\n", i + 1, true)
      end
      local distancia = tamanho(texto:sub(inicio, p - 1))
      local apagarMarca = repetir(K.backspace, #MARCA)
      local semMarca = texto:sub(1, p - 1) .. texto:sub(p + #MARCA)
      local jaTem = semMarca:sub(inicio, inicio + #prefixo - 1) == prefixo
      if jaTem then
        rodar(function()
          terminar(original, false)
        end, apagarMarca, repetir(K.left, distancia), repetir(K.delete, tamanho(prefixo)))
      elseif digitavel(prefixo) then
        rodar(function()
          terminar(original, false)
        end, apagarMarca, repetir(K.left, distancia), digitar(prefixo))
      else
        noctalia.copyToClipboard(prefixo, "text/plain")
        rodar(function()
          terminar(original, true)
        end, apagarMarca, repetir(K.left, distancia), combo(K.ctrl, K.v))
      end
    end, refoco(refocar), "ydotool key -d 0 " .. K.home .. ":1 " .. K.home .. ":0", digitar(MARCA))
  end

  return f
end

return M
