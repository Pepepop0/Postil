--!nonstrict
-- Troca de tela entre os painéis. O que um painel precisa saber do outro
-- passa por noctalia.state (cada entrada tem sua própria memória Lua):
--   "abrir"       { tipo = "nota"|"tarefa"|"jira", id = arquivo|id|chave, novo = bool, duracao } para o detalhe
--   "ultima_aba"  aba da lateral ("notas", "tarefas", "arquivo")
--   "ultima_visao" visão de tarefas ("hoje", "embreve", "todas", "concluidas")
--   "escolhido"   chave do item destacado na lateral
--   "rev"         contador: alguém mudou os dados

local M = {}

M.LATERAL = "pedro/notas-rapidas:panel"
M.DETALHE = "pedro/notas-rapidas:editor"
M.JANELA = "pedro/notas-rapidas:workspace"

function M.abrirDetalhe(tipo, id, novo, duracao)
  noctalia.state.set("abrir", { tipo = tipo, id = id, novo = novo == true, duracao = duracao })
  noctalia.state.set("escolhido", ((tipo == "nota" and "n:") or (tipo == "jira" and "j:") or "t:") .. id)
  noctalia.togglePanel(M.DETALHE)
end

function M.voltarLateral()
  noctalia.togglePanel(M.LATERAL)
end

-- A janela das notas é um app de verdade (app/notas.py, GTK): arrasta as
-- bordas, maximiza, minimiza. Abrir de novo traz a mesma janela para a frente.
local APP = noctalia.pluginDir() .. "/app/notas.py"

-- opcao/valor: "--abrir" nome.md, "--tarefa" id, "--jira" chave, "--aba" tarefas…
function M.abrirApp(opcao, valor)
  local cmd = { "python3", APP }
  if opcao and valor then
    table.insert(cmd, opcao)
    table.insert(cmd, valor)
  end
  -- Painel por cima (com o teclado) esconderia a janela
  if panel and panel.close then
    panel.close()
  end
  noctalia.runAsync(cmd)
end

-- A lateral do app (janela estreita presa à direita, borda arrastável): mostra/esconde.
-- Com aba ("notas", "tarefas", "arquivo", "jira"), abre nela.

-- Texto como parâmetro GVariant ('...', com \ e ' escapados)
local function variante(texto)
  return "'" .. (texto:gsub("\\", "\\\\"):gsub("'", "\\'")) .. "'"
end

local function acao(nome, parametro)
  if panel and panel.close then
    panel.close()
  end
  local cmd = { "gapplication", "action", "dev.pedro.Notas", nome }
  if parametro then
    table.insert(cmd, variante(parametro))
  end
  noctalia.runAsync(cmd)
end

function M.lateral(aba)
  if aba then
    acao("lateral-aba", aba)
  else
    acao("lateral")
  end
end

-- Abre uma nota, tarefa ou ticket direto na lateral
function M.lateralItem(tipo, id)
  acao("lateral-item", tipo .. ":" .. id)
end

-- Tudo abre no app: nota, tarefa ou ticket direto no lugar certo
local OPCOES = { nota = "--abrir", tarefa = "--tarefa", jira = "--jira" }

function M.abrirJanela(tipo, id)
  if tipo and id and OPCOES[tipo] then
    M.abrirApp(OPCOES[tipo], id)
  else
    M.abrirApp()
  end
end

-- O app numa aba ("notas", "tarefas", "arquivo", "jira")
function M.abrirAba(aba)
  M.abrirApp("--aba", aba)
end

-- A janela grande antiga do Noctalia continua existindo (painel workspace)
function M.abrirPainelGrande()
  noctalia.togglePanel(M.JANELA)
end

return M
