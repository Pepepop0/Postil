--!nonstrict
-- Vidro fosco por baixo de um widget da área de trabalho.
--
-- O KWin não desfoca o Noctalia, mas atrás de um widget da área de trabalho só
-- existe o wallpaper: o vidro.py desfoca o pedaço dele que fica atrás da caixa
-- do widget. O nome do arquivo muda quando o wallpaper, a posição ou o tamanho
-- mudam, porque o Noctalia não recarrega uma imagem que já carregou.
--
-- O widget precisa saber quem é: a configuração `id` da instância tem o nome
-- dela em [desktop_widgets.widget.<id>] (o Noctalia não conta), e o fundo do
-- próprio Noctalia fica desligado (background = false), senão aparece por cima.
--
--   local vidro = require("./vidro.luau")
--   local v = vidro.novo(function() render() end)
--   desktopWidget.render(v.envolver(conteudo))   -- conteudo: caixa menos 2×v.MARGEM

local M = {}

local SCRIPT = noctalia.pluginDir() .. "/vidro.py"
local PASTA = (noctalia.pluginDataDir() or "/tmp") .. "/vidro"
local VERSAO = 3 -- sobe quando o visual do vidro.py muda (gera arquivos novos)
local RAIO = 20

M.MARGEM = 10

-- djb2: só para um nome de arquivo curto e estável
local function hash(texto)
  local h = 5381
  for i = 1, #texto do
    h = (h * 33 + string.byte(texto, i)) % 4294967296
  end
  return string.format("%08x", h)
end

-- Caixa e monitor desta instância, lidos da configuração efetiva
local function caixa()
  local id = noctalia.getConfig("id")
  if type(id) ~= "string" or id == "" then
    return nil
  end
  local todos = noctalia.getSetting("desktop_widgets.widget")
  local w = type(todos) == "table" and todos[id] or nil
  if type(w) ~= "table" or (w.box_width or 0) <= 0 or (w.box_height or 0) <= 0 then
    return nil
  end
  return w
end

local function escala(output)
  for _, o in ipairs(noctalia.outputs()) do
    if o.name == output then
      return o.scale or 1
    end
  end
  return 1
end

function M.novo(aoFicarPronto)
  local v = { gerando = nil, falhou = {}, cache = nil, quando = -1 }
  local calcular

  -- { largura, altura, caminho (nil enquanto gera) }. Guardado por 2 s: alguns
  -- widgets redesenham a cada quadro durante as animações.
  function v.estado()
    local agora = os.time()
    if v.quando >= 0 and agora - v.quando < 2 and v.cache ~= nil and v.cache.caminho ~= nil then
      return v.cache
    end
    v.cache = calcular()
    v.quando = agora
    return v.cache
  end

  calcular = function()
    local w = caixa()
    if w == nil then
      return nil
    end
    local wallpaper = noctalia.wallpaperPath(w.output)
    local largura, altura = w.box_width, w.box_height
    if wallpaper == nil then
      return { largura = largura, altura = altura }
    end
    local telaL = w.placement_width or 0
    local telaA = w.placement_height or 0
    if telaL <= 0 then
      for _, o in ipairs(noctalia.outputs()) do
        if o.name == w.output then
          telaL, telaA = o.width, o.height
        end
      end
    end
    local fill = tostring(noctalia.getSetting("wallpaper.fill_mode") or "crop")
    local s = escala(w.output)
    local args = {
      "python3", SCRIPT,
      "--wallpaper", wallpaper,
      "--screen", tostring(telaL), tostring(telaA),
      "--fill", fill,
      "--box", tostring(w.cx), tostring(w.cy), tostring(largura), tostring(altura),
      "--radius", tostring(RAIO),
      "--scale", tostring(s),
    }
    local caminho = PASTA .. "/" .. hash(table.concat(args, "|") .. "|" .. VERSAO) .. ".png"
    if noctalia.fileExists(caminho) then
      return { largura = largura, altura = altura, caminho = caminho }
    end
    if v.gerando ~= caminho and not v.falhou[caminho] then
      v.gerando = caminho
      table.insert(args, "--out")
      table.insert(args, caminho)
      noctalia.runAsync(args, function(r)
        v.gerando = nil
        if r.exitCode ~= 0 then
          v.falhou[caminho] = true
          print("[vidro] " .. noctalia.string.trim(r.stderr or ""))
        end
        v.quando = -1
        aoFicarPronto()
      end, 30000)
    end
    return { largura = largura, altura = altura }
  end

  -- Conteúdo por cima do vidro (espaçamento negativo empilha os dois)
  function v.envolver(conteudo, e)
    e = e or v.estado()
    if e == nil then
      return conteudo
    end
    local fundo
    if e.caminho then
      fundo = ui.image({ key = "vidro-" .. e.caminho, path = e.caminho, width = e.largura, height = e.altura, fit = "stretch" })
    else
      -- Enquanto gera (ou sem wallpaper): preto translúcido no mesmo formato
      fundo = ui.box({ key = "vidro-provisorio", width = e.largura, height = e.altura, radius = RAIO, fill = "#000000", opacity = 0.45 })
    end
    return ui.column({ key = "vidro-raiz", width = e.largura, height = e.altura, gap = -e.altura }, {
      fundo,
      ui.row({ key = "vidro-conteudo", width = e.largura, height = e.altura, padding = M.MARGEM, align = "center", justify = "center" }, {
        conteudo,
      }),
    })
  end

  return v
end

return M
