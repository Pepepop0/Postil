--!nonstrict
-- Tela de Configurações do próprio plugin (engrenagem), usada pela lateral e
-- pela janela grande. Lê e grava pelo config.luau; a chave do Jira vai para o
-- chaveiro do sistema (secret-tool), nunca para arquivo.
--
--   local tela = ajustes.tela(ctx)   -- ctx: { render, avisar(texto, glyph) }
--   tela.abrir(); tela.arvore()

local config = require("./config.luau")
local kit = require("./kit.luau")
local jira = require("./jira.luau")

local M = {}

local SERVICO_CHAVE = "noctalia-jira"

function M.tela(ctx)
  local t = {
    chave = nil, -- nil = verificando, true = salva, false = não há
    chaveDigitada = "",
    chaveRev = 0,
    teste = nil, -- texto do último "Testar conexão"
    testando = false,
    pastaDigitada = nil,
  }

  local function salvar(chave, valor, aviso)
    config.set(chave, valor)
    if aviso then
      ctx.avisar(aviso, "check")
    end
    ctx.render()
  end

  function t.verificarChave()
    t.chave = nil
    noctalia.runAsync({ "secret-tool", "lookup", "service", SERVICO_CHAVE }, function(r)
      t.chave = r.exitCode == 0 and (r.stdout or "") ~= ""
      ctx.render()
    end)
  end

  function t.abrir()
    t.teste = nil
    t.testando = false
    t.pastaDigitada = nil
    t.chaveDigitada = ""
    t.chaveRev += 1
    t.verificarChave()
  end

  local function salvarChave()
    local valor = (t.chaveDigitada or ""):match("^%s*(.-)%s*$")
    if valor == "" then
      ctx.avisar("Cole a chave no campo primeiro", "alert-circle")
      ctx.render()
      return
    end
    -- A chave vai como argumento para o sh (não passa por arquivo nem por log)
    noctalia.runAsync({ "sh", "-c", 'printf %s "$1" | secret-tool store --label="Jira (Noctalia)" service ' .. SERVICO_CHAVE, "sh", valor }, function(r)
      if r.exitCode == 0 then
        jira.esquecerToken()
        jira.esquecerEu()
        t.chaveDigitada = ""
        t.chaveRev += 1
        t.chave = true
        ctx.avisar("Chave salva no chaveiro", "key")
      else
        ctx.avisar("Não deu para salvar (secret-tool instalado?)", "alert-triangle")
      end
      ctx.render()
    end)
  end

  local function testar()
    t.testando = true
    t.teste = nil
    jira.esquecerToken()
    jira.esquecerEu()
    ctx.render()
    jira.eu(function(eu, erro)
      t.testando = false
      if eu and eu.displayName then
        t.teste = "✓ Conectado como " .. eu.displayName
      else
        local msg = erro
        if erro == "semconfig" then
          msg = "Preencha o endereço e o e-mail"
        elseif erro == "semchave" then
          msg = "Falta salvar a chave"
        end
        t.teste = "✗ " .. tostring(msg)
      end
      ctx.render()
    end)
  end

  local function controle(it)
    local v = config.get(it.chave)
    local k = "aj-" .. it.chave
    if it.tipo == "bool" then
      return ui.toggle({ key = k, checked = v == true, onChange = function(s)
        salvar(it.chave, s == "true")
      end })
    elseif it.tipo == "select" then
      local chips = {}
      for _, o in ipairs(it.opcoes) do
        table.insert(chips, kit.chip(k .. "-" .. o[1], { texto = o[2], ativo = v == o[1], onClick = function()
          salvar(it.chave, o[1])
        end }))
      end
      return ui.row({ key = k, gap = 6, align = "center" }, chips)
    elseif it.tipo == "int" or it.tipo == "num" then
      return ui.input({
        key = k .. "-in",
        value = tostring(v):gsub("%.0$", ""),
        controlSize = "sm",
        width = 76,
        onChange = function(texto)
          local n = tonumber((texto:gsub(",", ".")))
          if n == nil then
            return
          end
          if it.tipo == "int" then
            n = math.floor(n + 0.5)
          end
          n = math.clamp(n, it.min or -1e9, it.max or 1e9)
          config.set(it.chave, n)
        end,
      })
    elseif it.tipo == "texto" then
      return ui.input({
        key = k .. "-in",
        value = v or "",
        placeholder = it.dica or "",
        controlSize = "sm",
        onChange = function(texto)
          config.set(it.chave, (texto:gsub("^%s+", ""):gsub("%s+$", "")))
        end,
      })
    elseif it.tipo == "pasta" then
      -- Só aplica no botão: cada letra digitada não deve criar pastas pelo caminho
      local filhos = {
        ui.input({
          key = k .. "-in",
          value = v or "",
          controlSize = "sm",
          flexGrow = 1,
          onChange = function(texto)
            t.pastaDigitada = texto
          end,
        }),
      }
      if t.pastaDigitada and t.pastaDigitada ~= v then
        table.insert(filhos, ui.button({ key = k .. "-ok", text = "Aplicar", variant = "primary", controlSize = "sm", onClick = function()
          salvar(it.chave, t.pastaDigitada, "Pasta das notas trocada")
          t.pastaDigitada = nil
        end }))
      end
      return ui.row({ key = k, gap = 8, align = "center" }, filhos)
    elseif it.tipo == "chave" then
      local status
      if t.chave == nil then
        status = "Verificando o chaveiro…"
      elseif t.chave then
        status = "✓ Há uma chave salva no chaveiro"
      else
        status = "Nenhuma chave salva ainda"
      end
      local linhas = {
        ui.row({ key = k .. "-l", gap = 8, align = "center" }, {
          ui.input({
            key = k .. "-in-" .. t.chaveRev,
            value = "",
            password = true,
            placeholder = t.chave and "Colar uma chave nova…" or "Cole a chave aqui",
            controlSize = "sm",
            flexGrow = 1,
            onChange = function(texto)
              t.chaveDigitada = texto
            end,
          }),
          ui.button({ key = k .. "-salvar", text = "Salvar", glyph = "key", variant = "primary", controlSize = "sm", onClick = salvarChave }),
        }),
        ui.row({ key = k .. "-st", gap = 8, align = "center" }, {
          ui.label({ key = k .. "-st-t", text = status, fontSize = 11, color = t.chave and "#4fcf8f" or "on_surface_variant", flexGrow = 1 }),
          ui.button({ key = k .. "-testar", text = t.testando and "Testando…" or "Testar conexão", glyph = "plug-connected", variant = "outline", controlSize = "sm", enabled = not t.testando, onClick = testar }),
        }),
      }
      if t.teste then
        table.insert(linhas, ui.label({ key = k .. "-teste", text = t.teste, fontSize = 12, fontWeight = "semibold", color = t.teste:sub(1, 3) == "✓" and "#4fcf8f" or "#f0606a", maxLines = 3 }))
      end
      return ui.column({ key = k, gap = 8 }, linhas)
    end
    return nil
  end

  function t.arvore()
    local grupos = {}
    for _, g in ipairs(config.GRUPOS) do
      local linhas = {
        ui.row({ key = "ajg-" .. g.id, gap = 8, align = "center" }, {
          ui.glyph({ key = "ajg-g-" .. g.id, name = g.glyph, size = 16, color = "primary" }),
          ui.label({ key = "ajg-t-" .. g.id, text = g.titulo, fontSize = 14, fontWeight = "semibold" }),
        }),
      }
      for _, it in ipairs(g.itens) do
        if it.se == nil or config.get(it.se) == true then
          local texto = {
            ui.label({ key = "aji-t-" .. it.chave, text = it.rotulo, fontSize = 13, fontWeight = "medium" }),
          }
          if it.descricao then
            table.insert(texto, ui.label({ key = "aji-d-" .. it.chave, text = it.descricao, fontSize = 11, color = "on_surface_variant", maxLines = 3 }))
          end
          local c = controle(it)
          -- Interruptor e número ficam ao lado do texto; o resto embaixo, com a largura toda
          if it.tipo == "bool" or it.tipo == "int" or it.tipo == "num" then
            table.insert(linhas, ui.row({ key = "aji-" .. it.chave, gap = 10, align = "center" }, {
              ui.column({ key = "aji-c-" .. it.chave, gap = 1, flexGrow = 1 }, texto),
              c,
            }))
          else
            table.insert(texto, c)
            table.insert(linhas, ui.column({ key = "aji-" .. it.chave, gap = 6 }, texto))
          end
        end
      end
      table.insert(grupos, ui.column({ key = "ajc-" .. g.id, gap = 12, padding = 14, radius = 16, fill = "on_surface/0.04", border = "outline/0.18", borderWidth = 1 }, linhas))
    end
    table.insert(grupos, ui.label({ key = "aj-onde", text = "Salvo em " .. (noctalia.pluginDataDir() or "?") .. "/config.json", fontSize = 10, color = "on_surface_variant/0.8", maxLines = 2 }))
    return ui.column({ key = "aj", gap = 12 }, grupos)
  end

  return t
end

return M
