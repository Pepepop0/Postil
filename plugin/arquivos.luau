--!nonstrict
-- Exportar uma nota (.md, .txt ou PDF) e importar arquivos como notas.
--
-- A escolha do arquivo usa o zenity (janela de salvar/abrir do GTK). Quem chama
-- fecha o painel antes: o painel fica por cima das janelas e com o teclado só
-- para ele, então a janela de escolha ficaria escondida e sem teclado.
--
--   arquivos.exportar(nomeDaNota, titulo, "pdf")
--   arquivos.importar(function(quantas) ... end)

local store = require("./store.luau")

local M = {}

local SCRIPT = noctalia.pluginDir() .. "/exportar.py"
local NAVEGADORES = { "google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge" }

M.FORMATOS = {
  { id = "md", texto = "Markdown", glyph = "markdown", extensao = "md" },
  { id = "txt", texto = "Texto", glyph = "file-text", extensao = "txt" },
  { id = "pdf", texto = "PDF", glyph = "file-type-pdf", extensao = "pdf" },
}

function M.disponivel()
  return noctalia.commandExists("zenity")
end

function M.temPdf()
  for _, n in ipairs(NAVEGADORES) do
    if noctalia.commandExists(n) then
      return true
    end
  end
  return false
end

-- Janela do zenity; cb(texto escolhido ou nil se cancelou)
local function zenity(args, cb)
  local cmd = { "env", "GTK_THEME=Adwaita:dark", "zenity" }
  for _, a in ipairs(args) do
    table.insert(cmd, a)
  end
  noctalia.runAsync(cmd, function(r)
    local saida = noctalia.string.trim(r.stdout or "")
    cb((r.exitCode == 0 and saida ~= "") and saida or nil)
  end, 3600000)
end

local function nomeDeArquivo(titulo)
  local limpo = titulo:gsub('[/\\:*?"<>|]', "-"):gsub("^%s+", ""):gsub("%s+$", "")
  return limpo ~= "" and limpo or "nota"
end

function M.exportar(nota, titulo, formato)
  local f = nil
  for _, x in ipairs(M.FORMATOS) do
    if x.id == formato then
      f = x
    end
  end
  if f == nil then
    return
  end
  local sugestao = noctalia.expandPath("~/Downloads") .. "/" .. nomeDeArquivo(titulo) .. "." .. f.extensao
  zenity({
    "--file-selection", "--save", "--confirm-overwrite",
    "--title=Exportar nota como " .. f.texto,
    "--filename=" .. sugestao,
    "--file-filter=" .. f.texto .. " | *." .. f.extensao,
  }, function(destino)
    if destino == nil then
      return
    end
    if not destino:lower():match("%." .. f.extensao .. "$") then
      destino ..= "." .. f.extensao
    end
    noctalia.runAsync({ "python3", SCRIPT, "--formato", f.id, "--entrada", store.dir .. "/" .. nota, "--titulo", titulo, "--saida", destino }, function(r)
      if r.exitCode == 0 then
        noctalia.notify("Nota exportada", (destino:gsub("^" .. noctalia.expandPath("~"), "~")))
      else
        noctalia.notify("Não deu para exportar", noctalia.string.trim(r.stderr or "erro desconhecido"))
      end
    end, 120000)
  end)
end

-- Cada arquivo escolhido vira uma nota (o nome do arquivo, sem a extensão, é o título)
function M.importar(aoTerminar)
  zenity({
    "--file-selection", "--multiple", "--separator=\n",
    "--title=Importar notas",
    "--filename=" .. noctalia.expandPath("~/Downloads") .. "/",
    "--file-filter=Markdown e texto | *.md *.markdown *.txt",
    "--file-filter=Todos os arquivos | *",
  }, function(escolhidos)
    if escolhidos == nil then
      return
    end
    local quantas, primeira = 0, nil
    for caminho in escolhidos:gmatch("[^\n]+") do
      local conteudo = noctalia.readFile(caminho)
      if conteudo then
        local nome = caminho:match("([^/]+)$") or caminho
        local titulo = nome:gsub("%.[%w]+$", "")
        local criada = store.criarNota(titulo, conteudo)
        if criada then
          quantas += 1
          primeira = primeira or criada
        end
      end
    end
    store.bump()
    if quantas == 0 then
      noctalia.notify("Nada importado", "Não deu para ler os arquivos escolhidos")
    else
      noctalia.notify("Notas importadas", quantas == 1 and "1 nota nova em Notas" or (quantas .. " notas novas em Notas"))
    end
    if aoTerminar then
      aoTerminar(quantas, primeira)
    end
  end)
end

return M
