--!nonstrict
-- Peças visuais do Jira: cartão de ticket e o detalhe (com apontamento de
-- horas e cronômetro). Usado pela lateral, pelo painel de detalhe e pela
-- janela grande.

local tema = require("./tema.luau")
local datas = require("./datas.luau")
local anim = require("./anim.luau")
local kit = require("./kit.luau")
local jira = require("./jira.luau")
local store = require("./store.luau")

local M = {}

local CORES_CATEGORIA = {
  new = { fundo = "on_surface/0.1", texto = "on_surface_variant" },
  indeterminate = { fundo = tema.alfa("#5aa6ff", 0.2), texto = "#5aa6ff" },
  done = { fundo = tema.alfa("#4fcf8f", 0.2), texto = "#4fcf8f" },
}

local function minusculo(s)
  return store.normalizar(s or "")
end

function M.estiloTipo(tipo, subtarefa)
  local t = minusculo(tipo)
  if t:find("bug") or t:find("defeito") or t:find("erro") then
    return "bug", "#f0606a"
  elseif t:find("epic") or t:find("epico") then
    return "bolt", "#b18cff"
  elseif t:find("hist") or t:find("story") then
    return "bookmark", "#4fcf8f"
  elseif subtarefa or t:find("sub") then
    return "subtask", "#5aa6ff"
  elseif t:find("melhoria") or t:find("improvement") then
    return "arrow-up", "#4fcf8f"
  end
  return "checkbox", "#5aa6ff"
end

function M.corPrioridade(nome)
  local p = minusculo(nome)
  if p == "" then
    return nil
  end
  if p:find("highest") or p:find("mais alta") or p:find("critic") or p:find("block") or p:find("bloque") or p:find("urgent") then
    return "#f0606a"
  elseif p:find("lowest") or p:find("mais baixa") or p:find("trivial") then
    return "#a0a7b4"
  elseif p:find("high") or p:find("alta") then
    return "#f59e4b"
  elseif p:find("medium") or p:find("media") then
    return "#f4cf52"
  elseif p:find("low") or p:find("baixa") then
    return "#5aa6ff"
  end
  return "#a0a7b4"
end

function M.pilulaStatus(key, issue)
  local c = CORES_CATEGORIA[issue.categoria] or CORES_CATEGORIA.new
  return ui.row({ key = key, paddingH = 8, paddingV = 2, radius = 99, fill = c.fundo }, {
    ui.label({ key = key .. "-t", text = kit.maiusculas(issue.status), fontSize = 10, fontWeight = "semibold", color = c.texto, maxLines = 1 }),
  })
end

local function tempoTexto(issue)
  if issue.estimado and issue.estimado > 0 then
    return jira.formatarDuracao(issue.gasto or 0) .. " / " .. jira.formatarDuracao(issue.estimado)
  elseif issue.gasto and issue.gasto > 0 then
    return jira.formatarDuracao(issue.gasto)
  end
  return nil
end

-- Linhas do resumo no cartão (estimadas pelo tamanho; o cartão tem altura fixa
-- por causa da camada de clique)
local function linhasResumo(issue)
  return (utf8.len(issue.resumo) or #issue.resumo) > 46 and 2 or 1
end

function M.temMeta(issue)
  return issue.prioridade ~= nil or (issue.gasto or 0) > 0 or (issue.estimado or 0) > 0
end

function M.alturaCartao(issue)
  return 22 + 18 + 4 + 17 * linhasResumo(issue) + (M.temMeta(issue) and (4 + 16) or 0) + 4
end

-- Cartão de ticket. `o`: { escolhido, entrada, cronometro, onClick, onHover, acoes }
function M.cartao(issue, o)
  local k = issue.key
  local realce = anim.valor("sel:j:" .. k, o.escolhido and 1 or 0)
  local glyph, corTipo = M.estiloTipo(issue.tipo, issue.subtarefa)
  local linhaChave = {
    ui.label({ key = "jk-" .. k, text = k, fontSize = 12, fontWeight = "bold", color = "primary" }),
    M.pilulaStatus("js-" .. k, issue),
  }
  if o.cronometro then
    table.insert(linhaChave, ui.row({ key = "jcr-" .. k, gap = 4, align = "center", paddingH = 6, paddingV = 1, radius = 99, fill = tema.alfa("#f0606a", 0.2) }, {
      ui.glyph({ key = "jcr-g-" .. k, name = "player-play", size = 10, color = "#f0606a" }),
      ui.label({ key = "jcr-t-" .. k, text = jira.relogio(os.time() - o.cronometro.inicio), fontSize = 10, fontWeight = "semibold", color = "#f0606a" }),
    }))
  end
  table.insert(linhaChave, ui.spacer({ key = "jsp-" .. k, flexGrow = 1 }))
  table.insert(linhaChave, ui.label({ key = "jq-" .. k, text = datas.relativo(issue.atualizado), fontSize = 11, color = "on_surface_variant" }))

  local meta = {}
  if issue.prioridade then
    local cp = M.corPrioridade(issue.prioridade)
    table.insert(meta, ui.row({ key = "jp-" .. k, gap = 4, align = "center" }, {
      ui.glyph({ key = "jp-g-" .. k, name = "flag-filled", size = 12, color = cp }),
      ui.label({ key = "jp-t-" .. k, text = issue.prioridade, fontSize = 11, color = "on_surface_variant" }),
    }))
  end
  local tt = tempoTexto(issue)
  if tt then
    local filhos = {
      ui.glyph({ key = "jt-g-" .. k, name = "clock-hour-4", size = 12, color = "on_surface_variant" }),
      ui.label({ key = "jt-t-" .. k, text = tt, fontSize = 11, color = "on_surface_variant" }),
    }
    if issue.estimado and issue.estimado > 0 then
      local p = math.min(1, (issue.gasto or 0) / issue.estimado)
      table.insert(filhos, ui.progress({ key = "jt-p-" .. k, progress = p, width = 44, height = 4, radius = 2, fill = (issue.gasto or 0) > issue.estimado and "#f0606a" or "primary", track = "on_surface/0.1" }))
    end
    table.insert(meta, ui.row({ key = "jt-" .. k, gap = 5, align = "center" }, filhos))
  end

  local corpo = {
    ui.row({ key = "jl1-" .. k, gap = 8, align = "center" }, linhaChave),
    ui.label({ key = "jr-" .. k, text = issue.resumo, fontSize = 13, fontWeight = "medium", maxLines = linhasResumo(issue) }),
  }
  if #meta > 0 then
    table.insert(corpo, ui.row({ key = "jm-" .. k, gap = 12, align = "center" }, meta))
  end
  local miolo = { ui.column({ key = "jc-" .. k, gap = 4, flexGrow = 1 }, corpo) }
  if o.acoes then
    table.insert(miolo, kit.gaveta("ja-" .. k, o.acoes, realce))
  end
  return ui.row({
    key = "jira-" .. k,
    gap = 12,
    align = "start",
    height = o.altura,
    paddingV = 11,
    paddingH = 12,
    radius = 14,
    fill = o.escolhido and "primary/0.14" or string.format("on_surface/%.3f", 0.035 + 0.045 * realce),
    border = o.escolhido and "primary/0.5" or "outline/0.18",
    borderWidth = 1,
    opacity = o.entrada or 1,
    onClick = o.onClick,
    onHover = o.onHover,
  }, {
    ui.column({ key = "ji-" .. k, width = 30, height = 30, radius = 9, align = "center", justify = "center", fill = tema.alfa(corTipo, 0.18), tooltip = issue.tipo }, {
      ui.glyph({ key = "ji-g-" .. k, name = glyph, size = 16, color = corTipo }),
    }),
    ui.row({ key = "jmi-" .. k, gap = 0, align = "center", flexGrow = 1 }, miolo),
  })
end

-- Cartões "fantasma" enquanto carrega (pulsam)
function M.esqueleto(key, n)
  local filhos = {}
  local a = 0.35 + 0.25 * (0.5 + 0.5 * math.sin(os.clock() * 4))
  for i = 1, n or 4 do
    table.insert(filhos, ui.row({ key = key .. i, gap = 12, align = "center", paddingV = 12, paddingH = 12, radius = 14, fill = "on_surface/0.035", opacity = a }, {
      ui.box({ key = key .. i .. "-i", width = 30, height = 30, radius = 9, fill = "on_surface/0.08" }),
      ui.column({ key = key .. i .. "-c", gap = 6, flexGrow = 1 }, {
        ui.box({ key = key .. i .. "-l1", width = 120, height = 10, radius = 5, fill = "on_surface/0.1" }),
        ui.box({ key = key .. i .. "-l2", height = 10, radius = 5, fill = "on_surface/0.07" }),
      }),
    }))
  end
  return ui.column({ key = key, gap = 6 }, filhos)
end

-- Explica como ligar o Jira (sem endereço/e-mail ou sem chave)
function M.configurar(key, motivo, onTentar, onConfig)
  local passos = {
    "1. Gere uma chave em id.atlassian.com → Segurança → Tokens de API.",
    "2. Abra as Configurações (engrenagem) → Jira: preencha endereço e e-mail e cole a chave.",
    "3. Aperte “Testar conexão”. A chave fica no chaveiro do sistema.",
  }
  local filhos = {
    ui.column({ key = key .. "-ic", width = 64, height = 64, radius = 32, align = "center", justify = "center", fill = "primary/0.12" }, {
      ui.glyph({ key = key .. "-g", name = motivo == "semchave" and "key" or "plug-connected", size = 28, color = "primary" }),
    }),
    ui.label({ key = key .. "-t", text = motivo == "semchave" and "Falta a chave do Jira" or "Conecte o seu Jira", fontSize = 15, fontWeight = "semibold" }),
  }
  for i, p in ipairs(passos) do
    table.insert(filhos, ui.label({ key = key .. "-p" .. i, text = p, fontSize = 12, color = "on_surface_variant", maxLines = 3 }))
  end
  table.insert(filhos, ui.row({ key = key .. "-b", gap = 8, align = "center" }, {
    ui.button({ key = key .. "-config", text = "Abrir configurações", glyph = "settings", variant = "outline", controlSize = "sm", onClick = onConfig }),
    ui.button({ key = key .. "-tentar", text = "Tentar de novo", glyph = "refresh", variant = "primary", controlSize = "sm", onClick = onTentar }),
  }))
  return ui.column({ key = key, gap = 10, align = "center", paddingV = 20 }, filhos)
end

-- ── detalhe ───────────────────────────────────────────────────

local ATALHOS_TEMPO = { 15, 30, 60, 120, 240, 480 } -- minutos

function M.detalhe(ctx)
  local ed = {
    key = nil,
    issue = nil,
    erro = nil,
    carregando = false,
    worklogs = nil,
    sessao = 0,
    duracao = nil, -- segundos escolhidos
    duracaoTexto = "",
    dias = {}, -- dias escolhidos para apontar: { ["AAAA-MM-DD"] = true }
    semanaOff = 0, -- semana mostrada nos chips de dia (0 = esta)
    comentario = "",
    enviando = false,
  }

  local function carregar()
    if ed.key == nil then
      return
    end
    local key = ed.key
    ed.carregando = true
    jira.issue(key, function(i, erro)
      if ed.key ~= key then
        return
      end
      ed.carregando = false
      if i then
        ed.issue = i
        ed.erro = nil
        noctalia.state.set("jira_issue:" .. key, i)
      else
        ed.erro = erro
      end
      ctx.render()
    end)
    jira.worklogs(key, function(lista)
      if ed.key == key then
        ed.worklogs = lista
        ctx.render()
      end
    end)
  end

  function ed.abrir(key, duracao)
    ed.key = key
    ed.sessao += 1
    ed.issue = noctalia.state.get("jira_issue:" .. key)
    ed.erro = nil
    ed.worklogs = nil
    ed.duracao = duracao
    ed.duracaoTexto = duracao and jira.formatarDuracao(duracao) or ""
    ed.dias = {}
    ed.semanaOff = 0
    -- A planilha pode pedir um dia já escolhido (clique na célula)
    local pre = noctalia.state.get("jira_dias_pre")
    if type(pre) == "table" and #pre > 0 then
      noctalia.state.set("jira_dias_pre", nil)
      for _, d in ipairs(pre) do
        ed.dias[d] = true
      end
      local s = jira.semana(0)
      if pre[1] < s.inicio then
        ed.semanaOff = -math.ceil(datas.diferenca(pre[1], s.inicio) / 7)
      end
    else
      ed.dias[datas.hoje()] = true
    end
    ed.comentario = ""
    ed.enviando = false
    carregar()
  end

  function ed.salvar() end
  function ed.fechar()
    ed.key = nil
  end
  function ed.recarregarDeFora() end

  function ed.tique()
    local c = jira.cronometro()
    if c and c.key == ed.key then
      ctx.render()
    end
  end

  function ed.apontar()
    if ed.enviando or ed.key == nil then
      return
    end
    local seg = ed.duracao or jira.lerDuracao(ed.duracaoTexto)
    if seg == nil or seg <= 0 then
      ctx.avisar("Escolha quanto tempo apontar", "alert-circle")
      ctx.render()
      return
    end
    local dias = {}
    for d in pairs(ed.dias) do
      table.insert(dias, d)
    end
    table.sort(dias)
    if #dias == 0 then
      ctx.avisar("Escolha pelo menos um dia", "alert-circle")
      ctx.render()
      return
    end
    ed.enviando = true
    ctx.render()
    local key = ed.key
    jira.apontarVarios(key, seg, dias, ed.comentario, function(certos, erro)
      ed.enviando = false
      if certos == 0 then
        ctx.avisar("Não apontou: " .. (erro or "erro"), "alert-triangle")
      else
        local texto = "Apontado " .. jira.formatarDuracao(seg) .. " em " .. key
        if #dias > 1 then
          texto = "Apontado " .. jira.formatarDuracao(seg) .. " × " .. certos .. " dias em " .. key
        elseif dias[1] ~= datas.hoje() then
          texto = texto .. " (" .. datas.rotulo(dias[1]) .. ")"
        end
        if erro then
          texto = texto .. " — " .. (#dias - certos) .. " falharam: " .. erro
        end
        ctx.avisar(texto, erro and "alert-triangle" or "clock-hour-4")
        ed.duracao, ed.duracaoTexto, ed.comentario = nil, "", ""
        ed.sessao += 1
        carregar()
        store.bump()
      end
      ctx.render()
    end)
  end

  function ed.alternarCronometro()
    if not jira.cronometroLigado() then
      return
    end
    local c = jira.cronometro()
    if c and c.key == ed.key then
      local r = jira.pararCronometro()
      if r then
        ed.duracao = r.segundos
        ed.duracaoTexto = jira.formatarDuracao(r.segundos)
        ed.sessao += 1
        ctx.avisar("Cronômetro parado: " .. jira.formatarDuracao(r.segundos) .. " — confira e aponte", "player-stop")
      end
    elseif ed.issue then
      if c then
        jira.descartarCronometro()
      end
      jira.iniciarCronometro(ed.issue)
      ctx.avisar("Cronômetro rodando em " .. ed.key, "player-play")
    end
    ctx.render()
  end

  function ed.tecla(chord)
    if chord == "ctrl+Return" then
      ed.apontar()
    elseif chord == "ctrl+r" then
      carregar()
      ctx.render()
    else
      return false
    end
    return true
  end

  local function bloco(key, filhos, destaque)
    return ui.column({
      key = key,
      gap = 10,
      padding = 14,
      radius = 16,
      fill = destaque and "primary/0.07" or "on_surface/0.04",
      border = destaque and "primary/0.3" or "outline/0.18",
      borderWidth = 1,
    }, filhos)
  end

  local function tituloBloco(key, glyph, texto, direita)
    local filhos = {
      ui.glyph({ key = key .. "-g", name = glyph, size = 15, color = "primary" }),
      ui.label({ key = key .. "-t", text = texto, fontSize = 13, fontWeight = "semibold", flexGrow = 1 }),
    }
    if direita then
      table.insert(filhos, direita)
    end
    return ui.row({ key = key, gap = 8, align = "center" }, filhos)
  end

  function ed.arvore(opcoes)
    opcoes = opcoes or {}
    if ed.key == nil then
      return kit.vazio("jd-vazio", "hexagon-letter-j", "Escolha um ticket", "Ou digite a chave (ex.: ARCH-123) no campo de busca.")
    end
    local i = ed.issue
    local s = "jd" .. ed.sessao
    local esquerda = {}
    if opcoes.voltar then
      table.insert(esquerda, ui.row({ key = "jd-voltar", gap = 6, align = "center", paddingH = 8, paddingV = 6, radius = 10, fill = "on_surface/0.05", onClick = ctx.voltar, tooltip = "Voltar (Esc)" }, {
        ui.glyph({ key = "jd-voltar-g", name = "arrow-left", size = 15, color = "on_surface_variant" }),
        ui.label({ key = "jd-voltar-t", text = "Jira", fontSize = 13, fontWeight = "medium", color = "on_surface_variant" }),
      }))
    end
    local topo = {}
    for _, n in ipairs(esquerda) do
      table.insert(topo, n)
    end
    table.insert(topo, ui.spacer({ key = "jd-esp", flexGrow = 1 }))
    table.insert(topo, kit.icone("jd-recarregar", "refresh", function()
      carregar()
      ctx.render()
    end, "Atualizar (Ctrl+R)"))
    table.insert(topo, kit.icone("jd-abrir", "external-link", function()
      jira.abrirNoNavegador(ed.key)
    end, "Abrir no navegador"))
    local filhos = { ui.row({ key = "jd-topo", gap = 2, align = "center" }, topo) }

    if i == nil then
      if ed.erro then
        table.insert(filhos, kit.vazio("jd-erro", "alert-triangle", "Não deu para abrir " .. ed.key, ed.erro, { texto = "Tentar de novo", glyph = "refresh", onClick = function()
          carregar()
          ctx.render()
        end }))
      else
        table.insert(filhos, M.esqueleto("jd-esq", 3))
      end
      return ui.column({ key = "jd-raiz", flexGrow = 1, gap = 14 }, filhos)
    end

    local glyph, corTipo = M.estiloTipo(i.tipo, i.subtarefa)
    table.insert(filhos, ui.row({ key = "jd-chave", gap = 8, align = "center" }, {
      ui.column({ key = "jd-ti", width = 26, height = 26, radius = 8, align = "center", justify = "center", fill = tema.alfa(corTipo, 0.18) }, {
        ui.glyph({ key = "jd-ti-g", name = glyph, size = 14, color = corTipo }),
      }),
      ui.label({ key = "jd-k", text = i.key, fontSize = 13, fontWeight = "bold", color = "primary" }),
      M.pilulaStatus("jd-st", i),
      ui.spacer({ key = "jd-ch-esp", flexGrow = 1 }),
      ui.label({ key = "jd-tipo", text = i.tipo, fontSize = 11, color = "on_surface_variant" }),
    }))
    table.insert(filhos, ui.label({ key = "jd-resumo", text = i.resumo, fontSize = 18, fontWeight = "semibold", maxLines = 4 }))
    local meta = {}
    if i.prioridade then
      table.insert(meta, ui.row({ key = "jd-pr", gap = 4, align = "center" }, {
        ui.glyph({ key = "jd-pr-g", name = "flag-filled", size = 12, color = M.corPrioridade(i.prioridade) }),
        ui.label({ key = "jd-pr-t", text = i.prioridade, fontSize = 12, color = "on_surface_variant" }),
      }))
    end
    table.insert(meta, ui.row({ key = "jd-resp", gap = 4, align = "center" }, {
      ui.glyph({ key = "jd-resp-g", name = "user", size = 12, color = "on_surface_variant" }),
      ui.label({ key = "jd-resp-t", text = i.responsavel or "Sem responsável", fontSize = 12, color = "on_surface_variant", maxLines = 1 }),
    }))
    table.insert(filhos, ui.row({ key = "jd-meta", gap = 14, align = "center" }, meta))

    -- Tempo
    local tempoFilhos = {
      tituloBloco("jd-tempo-h", "clock-hour-4", "Tempo", ui.label({ key = "jd-tempo-r", text = i.restante and ("Restante " .. jira.formatarDuracao(i.restante)) or "", fontSize = 11, color = "on_surface_variant" })),
      ui.row({ key = "jd-tempo-v", gap = 16, align = "center" }, {
        ui.column({ key = "jd-gasto", gap = 0 }, {
          ui.label({ key = "jd-gasto-v", text = jira.formatarDuracao(i.gasto or 0), fontSize = 18, fontWeight = "bold" }),
          ui.label({ key = "jd-gasto-t", text = "gasto", fontSize = 11, color = "on_surface_variant" }),
        }),
        ui.column({ key = "jd-est", gap = 0 }, {
          ui.label({ key = "jd-est-v", text = (i.estimado and i.estimado > 0) and jira.formatarDuracao(i.estimado) or "—", fontSize = 18, fontWeight = "bold", color = "on_surface_variant" }),
          ui.label({ key = "jd-est-t", text = "estimado", fontSize = 11, color = "on_surface_variant" }),
        }),
        ui.column({ key = "jd-hoje", gap = 0 }, {
          ui.label({ key = "jd-hoje-v", text = jira.formatarDuracao(jira.totalDia()), fontSize = 18, fontWeight = "bold", color = "primary" }),
          ui.label({ key = "jd-hoje-t", text = "você hoje (aqui)", fontSize = 11, color = "on_surface_variant" }),
        }),
      }),
    }
    if i.estimado and i.estimado > 0 then
      table.insert(tempoFilhos, ui.progress({ key = "jd-tempo-p", progress = math.min(1, (i.gasto or 0) / i.estimado), height = 6, radius = 3, fill = (i.gasto or 0) > i.estimado and "#f0606a" or "primary", track = "on_surface/0.1" }))
    end
    table.insert(filhos, bloco("jd-tempo", tempoFilhos))

    -- Cronômetro (só com jira_cronometro ligado nas configurações)
    local c = jira.cronometro()
    local cron
    if not jira.cronometroLigado() then
      cron = nil
    elseif c and c.key == ed.key then
      cron = ui.row({ key = "jd-cron", gap = 12, align = "center", paddingH = 14, paddingV = 10, radius = 14, fill = tema.alfa("#f0606a", 0.14), border = tema.alfa("#f0606a", 0.45), borderWidth = 1 }, {
        ui.glyph({ key = "jd-cron-g", name = "player-play", size = 16, color = "#f0606a" }),
        ui.label({ key = "jd-cron-t", text = jira.relogio(os.time() - c.inicio), fontSize = 20, fontWeight = "bold", flexGrow = 1 }),
        ui.button({ key = "jd-cron-parar", text = "Parar e apontar", glyph = "player-stop", variant = "destructive", controlSize = "sm", onClick = ed.alternarCronometro }),
      })
    else
      local texto = "Iniciar cronômetro"
      if c then
        texto = "Iniciar aqui (para o de " .. c.key .. ")"
      end
      cron = ui.button({ key = "jd-cron-iniciar", text = texto, glyph = "player-play", variant = "outline", controlSize = "sm", onClick = ed.alternarCronometro })
    end
    if cron then
      table.insert(filhos, cron)
    end

    -- Apontar horas
    local chipsTempo = {}
    for _, min in ipairs(ATALHOS_TEMPO) do
      local seg = min * 60
      table.insert(chipsTempo, kit.chip("jd-at-" .. min, {
        texto = jira.formatarDuracao(seg),
        ativo = ed.duracao == seg,
        onClick = function()
          ed.duracao = ed.duracao == seg and nil or seg
          ed.duracaoTexto = ed.duracao and jira.formatarDuracao(seg) or ""
          ed.sessao += 1
          ctx.render()
        end,
      }))
    end
    local hoje = datas.hoje()
    local semana = jira.semana(ed.semanaOff)
    local jornada = jira.jornada()
    local chipsDias = {
      kit.chip("jd-sem-ant", { glyph = "chevron-left", tooltip = "Semana anterior", onClick = function()
        ed.semanaOff -= 1
        ctx.render()
      end }),
    }
    for _, d in ipairs(semana.dias) do
      local w = datas.diaDaSemana(d)
      if jornada[w] > 0 or ed.dias[d] or d == hoje then
        table.insert(chipsDias, kit.chip("jd-d-" .. d, {
          texto = jira.DIAS_CURTOS[w] .. " " .. tonumber(d:sub(9, 10)),
          ativo = ed.dias[d] == true,
          tooltip = d == hoje and "Hoje" or datas.rotulo(d),
          onClick = function()
            ed.dias[d] = not ed.dias[d] or nil
            ctx.render()
          end,
        }))
      end
    end
    if ed.semanaOff < 0 then
      table.insert(chipsDias, kit.chip("jd-sem-prox", { glyph = "chevron-right", tooltip = "Próxima semana", onClick = function()
        ed.semanaOff += 1
        ctx.render()
      end }))
    end
    local nDias = 0
    for _ in pairs(ed.dias) do
      nDias += 1
    end
    local seg = ed.duracao or jira.lerDuracao(ed.duracaoTexto)
    local rotuloBotao = "Escolha o tempo"
    if seg and nDias > 1 then
      rotuloBotao = "Apontar " .. jira.formatarDuracao(seg) .. " × " .. nDias .. " dias (" .. jira.formatarDuracao(seg * nDias) .. ")"
    elseif seg then
      rotuloBotao = "Apontar " .. jira.formatarDuracao(seg) .. " em " .. ed.key
    end
    if ed.enviando then
      rotuloBotao = "Apontando…"
    end
    table.insert(filhos, bloco("jd-apontar", {
      tituloBloco("jd-ap-h", "clock-edit", "Apontar horas"),
      ui.row({ key = "jd-ap-chips", gap = 6, align = "center" }, chipsTempo),
      ui.row({ key = "jd-ap-dias", gap = 5, align = "center" }, chipsDias),
      ui.row({ key = "jd-ap-linha", gap = 8, align = "center" }, {
        ui.input({
          key = s .. "-dur",
          value = ed.duracaoTexto,
          placeholder = "ou digite o tempo: 1h30, 45m",
          controlSize = "sm",
          flexGrow = 1,
          onChange = function(v)
            ed.duracaoTexto = v
            ed.duracao = nil
          end,
          onSubmit = function(v)
            ed.duracaoTexto = v
            ed.duracao = nil
            ed.apontar()
          end,
        }),
      }),
      ui.input({
        key = s .. "-com",
        value = ed.comentario,
        placeholder = "O que foi feito? (opcional)",
        controlSize = "sm",
        onChange = function(v)
          ed.comentario = v
        end,
        onSubmit = function(v)
          ed.comentario = v
          ed.apontar()
        end,
      }),
      ui.button({ key = "jd-ap-enviar", text = rotuloBotao, glyph = "clock-hour-4", variant = "primary", enabled = seg ~= nil and nDias > 0 and not ed.enviando, onClick = ed.apontar }),
    }, true))

    -- Apontamentos recentes
    local wl = {}
    if ed.worklogs == nil then
      table.insert(wl, ui.label({ key = "jd-wl-c", text = "Carregando…", fontSize = 12, color = "on_surface_variant" }))
    elseif #ed.worklogs == 0 then
      table.insert(wl, ui.label({ key = "jd-wl-v", text = "Nenhum apontamento ainda.", fontSize = 12, color = "on_surface_variant" }))
    else
      for n = 1, math.min(5, #ed.worklogs) do
        local w = ed.worklogs[n]
        local linha = {
          ui.label({ key = "jd-wl-d" .. n, text = jira.formatarDuracao(w.segundos), fontSize = 12, fontWeight = "bold", color = "primary", width = 54 }),
          ui.column({ key = "jd-wl-c" .. n, gap = 0, flexGrow = 1 }, {
            ui.label({ key = "jd-wl-a" .. n, text = w.autor .. "  ·  " .. datas.relativo(w.inicio), fontSize = 12, maxLines = 1 }),
            ui.label({ key = "jd-wl-m" .. n, text = w.comentario ~= "" and w.comentario or "sem comentário", fontSize = 11, color = "on_surface_variant", maxLines = 1 }),
          }),
        }
        table.insert(wl, ui.row({ key = "jd-wl" .. n, gap = 8, align = "center" }, linha))
      end
    end
    table.insert(filhos, bloco("jd-wl", { tituloBloco("jd-wl-h", "history", "Últimos apontamentos"), ui.column({ key = "jd-wl-l", gap = 8 }, wl) }))

    if i.descricao and i.descricao ~= "" then
      table.insert(filhos, bloco("jd-desc", {
        tituloBloco("jd-desc-h", "align-left", "Descrição"),
        ui.label({ key = "jd-desc-t", text = i.descricao, fontSize = 12, color = "on_surface_variant", maxLines = 14 }),
      }))
    end
    return ui.scroll({ key = "jd-raiz-" .. ed.key, flexGrow = 1, gap = 14 }, filhos)
  end

  return ed
end


-- ── planilha de horas ─────────────────────────────────────────
-- Semana × tickets com as minhas horas, meta por dia (jornada) e totais.
-- ctx: { render, abrirTicket(key, dia) }

local VALIDADE_PLANILHA = 120

function M.planilha(ctx)
  local pl = { off = 0, dados = nil, erro = nil, carregando = false, editandoJornada = false }

  local function chave(semana)
    return "jira_planilha:" .. semana.inicio
  end

  function pl.carregar(forcar)
    local semana = jira.semana(pl.off)
    local k = chave(semana)
    pl.dados = noctalia.state.get(k)
    local quando = noctalia.state.get(k .. ":quando") or 0
    local sujo = noctalia.state.get("jira_planilha_sujo") or 0
    if not forcar and pl.dados and os.time() - quando < VALIDADE_PLANILHA and quando > sujo then
      return
    end
    pl.carregando = true
    pl.erro = nil
    local pedido = semana.inicio
    jira.planilha(semana, function(dados, erro)
      if jira.semana(pl.off).inicio ~= pedido then
        return
      end
      pl.carregando = false
      if dados then
        pl.dados = dados
        noctalia.state.set(k, dados)
        noctalia.state.set(k .. ":quando", os.time())
      end
      pl.erro = erro
      ctx.render()
    end)
  end

  function pl.mudarSemana(delta)
    pl.off = delta == 0 and 0 or (pl.off + delta)
    pl.carregar(false)
    ctx.render()
  end

  local function celula(key, texto, largura, opcoes)
    opcoes = opcoes or {}
    return ui.column({
      key = key,
      width = largura,
      align = "center",
      justify = "center",
      paddingV = 6,
      radius = 6,
      fill = opcoes.fundo or "#00000000",
      onClick = opcoes.onClick,
      tooltip = opcoes.tooltip,
    }, {
      ui.label({ key = key .. "-t", text = texto, fontSize = opcoes.tamanho or 12, fontWeight = opcoes.peso or "normal", color = opcoes.cor or "on_surface", textAlign = "center", maxLines = 1 }),
    })
  end

  local function editorJornada(jornada)
    local colunas = {}
    for _, w in ipairs({ 2, 3, 4, 5, 6, 7, 1 }) do
      table.insert(colunas, ui.column({ key = "pj-" .. w, gap = 4, align = "center", flexGrow = 1 }, {
        ui.label({ key = "pj-l-" .. w, text = jira.DIAS_CURTOS[w], fontSize = 11, fontWeight = "semibold", color = "on_surface_variant" }),
        ui.input({
          key = "pj-in-" .. w,
          value = tostring(jornada[w]):gsub("%.0$", ""),
          controlSize = "sm",
          width = 46,
          onChange = function(v)
            local n = tonumber((v:gsub(",", ".")))
            if n and n >= 0 and n <= 24 then
              jira.definirJornada(w, n)
              ctx.render()
            end
          end,
        }),
      }))
    end
    return ui.column({ key = "pj", gap = 8, padding = 12, radius = 14, fill = "on_surface/0.045", border = "primary/0.35", borderWidth = 1 }, {
      ui.row({ key = "pj-cab", gap = 8, align = "center" }, {
        ui.glyph({ key = "pj-g", name = "adjustments", size = 15, color = "primary" }),
        ui.label({ key = "pj-t", text = "Horas por dia da semana", fontSize = 13, fontWeight = "semibold", flexGrow = 1 }),
        kit.icone("pj-ok", "check", function()
          pl.editandoJornada = false
          ctx.render()
        end, "Pronto", "primary"),
      }),
      ui.label({ key = "pj-d", text = "0 = folga. O padrão (seg a sex) vem das configurações.", fontSize = 11, color = "on_surface_variant" }),
      ui.row({ key = "pj-dias", gap = 4, align = "center" }, colunas),
    })
  end

  function pl.arvore(opcoes)
    opcoes = opcoes or {}
    local largura = opcoes.largura or 404
    local semana = jira.semana(pl.off)
    local hoje = datas.hoje()
    local jornada = jira.jornada()
    local d = pl.dados

    -- Dias mostrados: os de jornada > 0 e os que têm horas
    local dias = {}
    for _, dia in ipairs(semana.dias) do
      local w = datas.diaDaSemana(dia)
      if jornada[w] > 0 or (d and (d.totais[dia] or 0) > 0) then
        table.insert(dias, dia)
      end
    end
    local larguraDia = math.min(64, math.max(38, math.floor((largura - 150) / math.max(1, #dias + 1))))
    local larguraTotal = larguraDia + 8

    local _, mi, di = datas.partes(semana.inicio)
    local _, mf, df = datas.partes(semana.fim)
    local rotuloSemana = di .. " " .. datas.meses[mi] .. " – " .. df .. " " .. datas.meses[mf]
    if pl.off == 0 then
      rotuloSemana = rotuloSemana .. "  ·  esta semana"
    elseif pl.off == -1 then
      rotuloSemana = rotuloSemana .. "  ·  passada"
    end
    local nav = {
      kit.icone("pl-ant", "chevron-left", function()
        pl.mudarSemana(-1)
      end, "Semana anterior"),
      ui.label({ key = "pl-sem", text = rotuloSemana, fontSize = 13, fontWeight = "semibold", flexGrow = 1, textAlign = "center" }),
    }
    table.insert(nav, kit.icone("pl-prox", "chevron-right", function()
      pl.mudarSemana(1)
    end, "Próxima semana", "ghost", { habilitado = pl.off < 0 }))
    if pl.off ~= 0 then
      table.insert(nav, kit.chip("pl-hoje", { texto = "Hoje", onClick = function()
        pl.mudarSemana(0)
      end }))
    end
    table.insert(nav, kit.chip("pl-jornada", { glyph = "adjustments", ativo = pl.editandoJornada, tooltip = "Horas por dia da semana", onClick = function()
      pl.editandoJornada = not pl.editandoJornada
      ctx.render()
    end }))
    table.insert(nav, kit.chip("pl-atualizar", { glyph = pl.carregando and "loader" or "refresh", tooltip = "Atualizar", onClick = function()
      pl.carregar(true)
      ctx.render()
    end }))

    local filhos = { ui.row({ key = "pl-nav", gap = 4, align = "center" }, nav) }
    if pl.editandoJornada then
      table.insert(filhos, editorJornada(jornada))
    end

    if d == nil then
      if pl.erro then
        table.insert(filhos, kit.vazio("pl-erro", "alert-triangle", "Não deu para montar a planilha", pl.erro, { texto = "Tentar de novo", glyph = "refresh", onClick = function()
          pl.carregar(true)
          ctx.render()
        end }))
      else
        table.insert(filhos, M.esqueleto("pl-esq", 4))
      end
      return ui.column({ key = "pl", gap = 12 }, filhos)
    end

    -- Resumo da semana
    local metaSemana = 0
    for _, dia in ipairs(dias) do
      metaSemana += jornada[datas.diaDaSemana(dia)] * 3600
    end
    local falta = metaSemana - d.total
    local resumoTexto = jira.formatarDuracao(d.total) .. " de " .. jira.formatarDuracao(metaSemana)
    if falta > 0 then
      resumoTexto = resumoTexto .. "  ·  faltam " .. jira.formatarDuracao(falta)
    elseif metaSemana > 0 then
      resumoTexto = resumoTexto .. "  ·  meta batida ✓"
    end
    table.insert(filhos, ui.column({ key = "pl-res", gap = 6, padding = 12, radius = 14, fill = "on_surface/0.04", border = "outline/0.18", borderWidth = 1 }, {
      ui.row({ key = "pl-res-l", gap = 8, align = "center" }, {
        ui.glyph({ key = "pl-res-g", name = "calendar-stats", size = 15, color = "primary" }),
        ui.label({ key = "pl-res-t", text = resumoTexto, fontSize = 13, fontWeight = "semibold", flexGrow = 1 }),
      }),
      ui.progress({ key = "pl-res-p", progress = metaSemana > 0 and math.min(1, d.total / metaSemana) or 0, height = 6, radius = 3, fill = falta <= 0 and "#4fcf8f" or "primary", track = "on_surface/0.1" }),
    }))

    -- Cabeçalho, meta, linhas e totais
    local function linhaTabela(key, primeira, celulas, total, opcoes)
      opcoes = opcoes or {}
      local filhosLinha = { primeira }
      for _, c in ipairs(celulas) do
        table.insert(filhosLinha, c)
      end
      table.insert(filhosLinha, total)
      return ui.row({ key = key, gap = 2, align = "center", paddingH = 6, paddingV = opcoes.paddingV or 2, radius = 10, fill = opcoes.fundo or "#00000000", border = opcoes.borda or "#00000000", borderWidth = 1 }, filhosLinha)
    end

    local cab, metaLinha = {}, {}
    for _, dia in ipairs(dias) do
      local w = datas.diaDaSemana(dia)
      local ehHoje = dia == hoje
      table.insert(cab, ui.column({ key = "plh-" .. dia, width = larguraDia, align = "center", gap = 0 }, {
        ui.label({ key = "plh-w-" .. dia, text = jira.DIAS_CURTOS[w], fontSize = 11, fontWeight = "semibold", color = ehHoje and "primary" or "on_surface_variant" }),
        ui.label({ key = "plh-d-" .. dia, text = tostring(tonumber(dia:sub(9, 10))), fontSize = 11, color = ehHoje and "primary" or "on_surface_variant" }),
      }))
      table.insert(metaLinha, celula("plm-" .. dia, jornada[w] > 0 and jira.horasCurtas(jornada[w] * 3600) or "folga", larguraDia, { cor = "on_surface_variant", tamanho = 10 }))
    end
    local tabela = {
      linhaTabela("pl-cab", ui.label({ key = "pl-cab-t", text = "TICKET", fontSize = 10, fontWeight = "semibold", color = "on_surface_variant", flexGrow = 1 }), cab,
        ui.label({ key = "pl-cab-tot", text = "TOTAL", fontSize = 10, fontWeight = "semibold", color = "on_surface_variant", width = larguraTotal, textAlign = "center" })),
      linhaTabela("pl-meta", ui.label({ key = "pl-meta-t", text = "Meta", fontSize = 11, color = "on_surface_variant", flexGrow = 1 }), metaLinha,
        celula("pl-meta-tot", jira.horasCurtas(metaSemana), larguraTotal, { cor = "on_surface_variant", tamanho = 10 })),
      ui.box({ key = "pl-sep1", height = 1, fill = "outline/0.2" }),
    }
    local q = store.normalizar(opcoes.filtro or "")
    for _, l in ipairs(d.linhas) do
      if q == "" or store.normalizar(l.key .. " " .. l.resumo):find(q, 1, true) then
        local cels = {}
        for _, dia in ipairs(dias) do
          local v = l.dias[dia] or 0
          table.insert(cels, celula("plc-" .. l.key .. dia, jira.horasCurtas(v), larguraDia, {
            fundo = dia == hoje and "primary/0.07" or nil,
            peso = v > 0 and "semibold" or "normal",
            tooltip = "Apontar em " .. l.key .. " · " .. datas.rotulo(dia),
            onClick = function()
              ctx.abrirTicket(l.key, dia)
            end,
          }))
        end
        table.insert(tabela, linhaTabela("plr-" .. l.key,
          ui.column({ key = "plr-c-" .. l.key, gap = 0, flexGrow = 1, onClick = function()
            ctx.abrirTicket(l.key, nil)
          end }, {
            ui.label({ key = "plr-k-" .. l.key, text = l.key, fontSize = 12, fontWeight = "bold", color = "primary" }),
            ui.label({ key = "plr-r-" .. l.key, text = l.resumo, fontSize = 10, color = "on_surface_variant", maxLines = 1 }),
          }), cels,
          celula("plr-t-" .. l.key, jira.horasCurtas(l.total), larguraTotal, { peso = "bold" }), { paddingV = 3, fundo = "on_surface/0.025" }))
      end
    end
    if #d.linhas == 0 then
      table.insert(tabela, ui.label({ key = "pl-vazio", text = "Nenhuma hora apontada nesta semana. Abra um ticket e aponte — dá para marcar vários dias de uma vez.", fontSize = 12, color = "on_surface_variant", maxLines = 3 }))
    end
    table.insert(tabela, ui.box({ key = "pl-sep2", height = 1, fill = "outline/0.2" }))
    local tots = {}
    for _, dia in ipairs(dias) do
      local w = datas.diaDaSemana(dia)
      local meta = jornada[w] * 3600
      local v = d.totais[dia] or 0
      local cor, texto = "on_surface_variant", (dia > hoje) and "–" or "0"
      if v > 0 then
        texto = jira.horasCurtas(v)
        cor = (meta > 0 and v >= meta) and "#4fcf8f" or "#f4cf52"
      elseif dia <= hoje and meta > 0 and dia < hoje then
        cor = "#f0606a"
      end
      table.insert(tots, celula("plt-" .. dia, texto, larguraDia, { cor = cor, peso = "bold", fundo = dia == hoje and "primary/0.07" or nil,
        tooltip = meta > 0 and (jira.formatarDuracao(v) .. " de " .. jira.formatarDuracao(meta)) or "Folga" }))
    end
    table.insert(tabela, linhaTabela("pl-tot", ui.label({ key = "pl-tot-t", text = "Total", fontSize = 12, fontWeight = "bold", flexGrow = 1 }), tots,
      celula("pl-tot-v", jira.horasCurtas(d.total), larguraTotal, { peso = "bold", cor = (metaSemana > 0 and d.total >= metaSemana) and "#4fcf8f" or "on_surface" })))
    table.insert(filhos, ui.column({ key = "pl-tabela", gap = 2 }, tabela))
    if pl.erro then
      table.insert(filhos, ui.label({ key = "pl-aviso", text = "Alguns tickets não carregaram: " .. pl.erro, fontSize = 11, color = "#f59e4b", maxLines = 2 }))
    end
    return ui.column({ key = "pl", gap = 12 }, filhos)
  end

  return pl
end

return M
