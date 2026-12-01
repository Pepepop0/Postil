--!nonstrict
-- Menus de contexto (botão direito). No Noctalia o menu nativo só abre a
-- partir do clique direito num ui.button; por isso cada cartão tem uma camada
-- de botão invisível por cima (kit.sobreposto), além dos botões da gaveta e
-- do "+" do topo (kit.icone, opção `menu`).
--
-- O menu nativo só tem texto (sem cor, ícone nem submenu): a cor é um item só,
-- "Mudar cor…", que abre as bolinhas embaixo do cartão (ui.escolherCor).
--
--   kit.icone(key, glyph, onClick, dica, variante, { menu = menus.abridor(menus.nota(n)) })
--   function onMenu(acao, contexto) menus.executar(acao, contexto, ui) end

local store = require("./store.luau")
local tema = require("./tema.luau")
local datas = require("./datas.luau")
local jira = require("./jira.luau")

local M = {}

local function marca(sim)
  return sim and "✓  " or "     "
end

local function itensCor(atual)
  return { { id = "cor", label = "Mudar cor…" .. (atual and ("   (" .. store.rotulo(atual) .. ")") or "") } }
end

local function juntar(...)
  local out = {}
  for _, lista in ipairs({ ... }) do
    for _, it in ipairs(lista) do
      table.insert(out, it)
    end
  end
  return out
end

function M.nota(n)
  return {
    contexto = "n:" .. n.arquivo,
    itens = juntar({
      { kind = "header", label = n.titulo:sub(1, 60) },
      { id = "abrir", label = "Abrir" },
      { id = "janela", label = "Abrir na janela grande" },
      { id = "fixar", label = n.fixada and "Desafixar" or "Fixar no topo" },
      { id = "copiar", label = "Copiar o texto" },
    }, itensCor(n.cor), {
      { kind = "separator" },
      { id = "tarefa", label = "Converter em tarefa" },
      { id = "apagar", label = "Apagar (vai para o Arquivo se tiver texto)" },
    }),
  }
end

function M.tarefa(t)
  local p = t.prioridade or 4
  return {
    contexto = "t:" .. t.id,
    itens = juntar({
      { kind = "header", label = t.titulo:sub(1, 60) },
      { id = "abrir", label = "Abrir" },
      { id = "concluir", label = t.feita and "Reabrir" or (t.repetir and "Feita (vai para a próxima)" or "Concluir") },
      { kind = "header", label = "Prazo" },
      { id = "prazo:hoje", label = "Hoje" },
      { id = "prazo:amanha", label = "Amanhã" },
      { id = "prazo:semana", label = "Próxima semana" },
      { id = "prazo:sem", label = "Sem data" },
      { kind = "header", label = "Prioridade" },
      { id = "prio:1", label = marca(p == 1) .. "P1 · Urgente" },
      { id = "prio:2", label = marca(p == 2) .. "P2 · Alta" },
      { id = "prio:3", label = marca(p == 3) .. "P3 · Média" },
      { id = "prio:4", label = marca(p == 4) .. "P4 · Sem prioridade" },
    }, itensCor(t.cor), {
      { kind = "separator" },
      { id = "nota", label = "Converter em nota" },
      { id = "apagar", label = "Apagar" },
    }),
  }
end

function M.jira(issue)
  local itens = {
    { kind = "header", label = issue.key .. " · " .. issue.resumo:sub(1, 40) },
    { id = "abrir", label = "Abrir e apontar horas" },
    { id = "navegador", label = "Abrir no navegador" },
    { id = "copiar-chave", label = "Copiar a chave (" .. issue.key .. ")" },
    { id = "copiar-link", label = "Copiar o link" },
    { kind = "header", label = "Apontar hoje" },
    { id = "apontar:1800", label = "30 minutos" },
    { id = "apontar:3600", label = "1 hora" },
    { id = "apontar:7200", label = "2 horas" },
  }
  if jira.cronometroLigado() then
    local c = jira.cronometro()
    table.insert(itens, { kind = "separator" })
    table.insert(itens, { id = "cron", label = (c and c.key == issue.key) and "Parar o cronômetro" or "Iniciar cronômetro" })
  end
  return { contexto = "j:" .. issue.key, itens = itens }
end

function M.arquivo(item)
  return {
    contexto = "a:" .. item.id,
    itens = {
      { kind = "header", label = (item.titulo or "Sem título"):sub(1, 60) },
      { id = "restaurar", label = "Restaurar" },
      { id = "apagar", label = "Apagar para sempre" },
    },
  }
end

function M.novo()
  return {
    contexto = "novo",
    itens = {
      { id = "nota", label = "Nova nota" },
      { id = "tarefa", label = "Nova tarefa" },
      { id = "clip", label = "Nova nota da área de transferência" },
      { kind = "separator" },
      { id = "importar", label = "Importar arquivos (.md, .txt)…" },
    },
  }
end

-- Função para o onRightClick de um botão: abre o menu na posição do clique
function M.abridor(menu)
  return function()
    panel.openContextMenu({ items = menu.itens, onActivate = "onMenu", context = menu.contexto, maxVisible = 20 })
  end
end

-- Igual, mas só monta o menu no clique: as listas desenham dezenas de cartões
-- e cada callback do plugin tem 25 ms de CPU
function M.abridorDe(construtor, item)
  return function()
    local menu = construtor(item)
    panel.openContextMenu({ items = menu.itens, onActivate = "onMenu", context = menu.contexto, maxVisible = 20 })
  end
end

-- Executa a escolha. `ui` = { abrir(tipo, id), janela(tipo, id), avisar(texto, glyph, desfazer),
-- recarregar(), concluir(tarefa), apagar(tipo, id), novaNota(conteudo), novaTarefa(), restaurar(id), alternarCronometro(issue) }
function M.executar(acao, contexto, ui)
  local tipo, id = tostring(contexto):match("^(%a):(.+)$")
  store.carregar()
  if contexto == "novo" then
    if acao == "nota" then
      ui.novaNota("")
    elseif acao == "tarefa" then
      ui.novaTarefa()
    elseif acao == "importar" and ui.importar then
      ui.importar()
    elseif acao == "clip" then
      local clip = noctalia.clipboardText()
      if type(clip) == "string" and store.aparar(clip) ~= "" then
        ui.novaNota(clip)
      else
        ui.avisar("A área de transferência está vazia", "alert-circle")
      end
    end
  elseif tipo == "n" then
    local cor = acao:match("^cor:(.*)$")
    if acao == "cor" then
      if ui.escolherCor then
        ui.escolherCor("nota", id)
      else
        ui.abrir("nota", id)
      end
      return
    elseif acao == "abrir" then
      ui.abrir("nota", id)
    elseif acao == "janela" then
      ui.janela("nota", id)
    elseif acao == "fixar" then
      local f = store.alternarFixada(id)
      ui.avisar(f and "Fixada no topo" or "Desafixada", f and "pinned" or "pinned-off")
    elseif acao == "copiar" then
      noctalia.copyToClipboard(store.lerNota(id), "text/plain")
      ui.avisar("Texto copiado", "copy")
    elseif cor then
      store.definirCor(id, cor ~= "" and cor or nil)
      ui.avisar(cor ~= "" and ("Cor: " .. store.rotulo(cor)) or "Sem cor", "palette")
    elseif acao == "tarefa" then
      local t, desfazer = store.notaParaTarefa(id)
      if t then
        ui.avisar("Convertida em tarefa (Tarefas → Todas)", "arrows-exchange", desfazer)
      end
    elseif acao == "apagar" then
      ui.apagar("nota", id)
    end
  elseif tipo == "t" then
    local t = store.tarefa(id)
    if t == nil then
      return
    end
    local prazo = acao:match("^prazo:(.+)$")
    local prio = acao:match("^prio:(%d)$")
    local cor = acao:match("^cor:(.*)$")
    if acao == "cor" then
      if ui.escolherCor then
        ui.escolherCor("tarefa", id)
      else
        ui.abrir("tarefa", id)
      end
      return
    elseif acao == "abrir" then
      ui.abrir("tarefa", id)
    elseif acao == "concluir" then
      ui.concluir(t)
    elseif prazo then
      local hoje = datas.hoje()
      local datasPorId = { hoje = hoje, amanha = datas.somar(hoje, 1), semana = datas.proximoDia(2, datas.somar(hoje, 1)) }
      if prazo == "sem" then
        store.atualizarTarefa(id, { data = false, hora = false })
        ui.avisar("Sem prazo", "calendar")
      else
        store.atualizarTarefa(id, { data = datasPorId[prazo] })
        ui.avisar("Prazo: " .. datas.rotulo(datasPorId[prazo], t.hora), "calendar-event")
      end
    elseif prio then
      store.atualizarTarefa(id, { prioridade = tonumber(prio) })
      ui.avisar("Prioridade: " .. tema.prioridades[tonumber(prio)].nome, "flag")
    elseif cor then
      store.atualizarTarefa(id, { cor = cor ~= "" and cor or false })
      ui.avisar(cor ~= "" and ("Cor: " .. store.rotulo(cor)) or "Sem cor", "palette")
    elseif acao == "nota" then
      if store.tarefaParaNota(id) then
        ui.avisar("Convertida em nota", "arrows-exchange")
      end
    elseif acao == "apagar" then
      ui.apagar("tarefa", id)
    end
  elseif tipo == "j" then
    local seg = tonumber(acao:match("^apontar:(%d+)$") or "")
    if acao == "abrir" then
      ui.abrir("jira", id)
    elseif acao == "navegador" then
      jira.abrirNoNavegador(id)
    elseif acao == "copiar-chave" then
      noctalia.copyToClipboard(id, "text/plain")
      ui.avisar("Chave copiada: " .. id, "copy")
    elseif acao == "copiar-link" then
      noctalia.copyToClipboard(jira.urlTicket(id), "text/plain")
      ui.avisar("Link copiado", "copy")
    elseif seg then
      ui.avisar("Apontando " .. jira.formatarDuracao(seg) .. " em " .. id .. "…", "clock-hour-4")
      jira.apontar(id, seg, nil, "", function(_, erro)
        if erro then
          ui.avisar("Não apontou: " .. erro, "alert-triangle")
        else
          noctalia.state.set("jira_planilha_sujo", os.time())
          ui.avisar("Apontado " .. jira.formatarDuracao(seg) .. " em " .. id, "clock-hour-4")
        end
        ui.recarregar()
      end)
      return
    elseif acao == "cron" and ui.alternarCronometro then
      ui.alternarCronometro(id)
    end
  elseif tipo == "a" then
    if acao == "restaurar" then
      ui.restaurar(id)
    elseif acao == "apagar" then
      ui.apagar("arquivo", id)
    end
  end
  ui.recarregar()
end

return M
