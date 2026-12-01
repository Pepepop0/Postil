--!nonstrict
-- Dados de notas, tarefas e arquivo. Cada entrada do plugin (painéis, cartão da
-- mesa, serviço, lançador) carrega a própria cópia deste módulo; a fonte de
-- verdade são os arquivos, e "rev" em noctalia.state avisa as outras entradas
-- que algo mudou.
--
-- Na pasta de notas:
--   *.md            uma nota por arquivo (o nome é o título)
--   .notas.json     { notas = { [arquivo] = { cor, fixada, criada } }, arquivo = { … }, rotulos = { [cor] = nome }, ordem }
--   .tarefas.json   { tarefas = { { id, titulo, descricao, prioridade, data, hora, cor, feita, feitaEm, criada,
--                     lembretes = { "HH:MM"… }, repetir = "diario"|"uteis"|"semanal"|"mensal", evento } } }
--   .arquivo/       notas apagadas que tinham texto (só somem de vez pelo Arquivo)

local dirs = require("./dirs.luau")
local datas = require("./datas.luau")
local tema = require("./tema.luau")
local config = require("./config.luau")

local M = {}

local META = ".notas.json"
local TAREFAS = ".tarefas.json"
local PASTA_ARQUIVO = ".arquivo"
local PADRAO_DATA = "^%d%d%d%d%-%d%d%-%d%d %d%d%.%d%d%.%d%d"

M.dir = ""
M.sufixo = ".md"
M.meta = { notas = {}, arquivo = {} }
M.tarefas = {}

local resumos = {} -- arquivo -> resumo em cache (pelo mtime/tamanho)

-- ── utilidades ────────────────────────────────────────────────

-- Também tira espaços não quebráveis (U+00A0), comuns em texto colado
local function aparar(s)
  s = (s or ""):gsub("\194\160", " ")
  return s:match("^%s*(.-)%s*$")
end
M.aparar = aparar

local function caminho(nome)
  return M.dir .. "/" .. nome
end

local function lerJson(nome)
  local bruto = noctalia.readFile(caminho(nome))
  if bruto == nil or bruto == "" then
    return nil
  end
  local ok, dados = pcall(noctalia.json.decode, bruto)
  if ok and type(dados) == "table" then
    return dados
  end
  return nil
end

local function gravarJson(nome, dados)
  local texto = noctalia.json.encode(dados)
  if texto == nil then
    return false
  end
  local ok, err = noctalia.writeFile(caminho(nome), texto)
  if not ok then
    noctalia.notifyError("Notas", err or "Falha ao salvar")
  end
  return ok
end

local function novoId()
  return string.format("%x%04x", os.time(), math.random(0, 0xffff))
end

function M.bump()
  local rev = noctalia.state.get("rev")
  noctalia.state.set("rev", (type(rev) == "number" and rev or 0) + 1)
end

-- Configurações do plugin vêm do config.luau (arquivo próprio); as de cada
-- widget (cartão da mesa, ícone da barra) continuam vindo do Noctalia.
function M.config(chave, padrao)
  if config.tem(chave) then
    local v = config.get(chave)
    if v == nil then
      return padrao
    end
    return v
  end
  local ok, valor = pcall(noctalia.getConfig, chave)
  if ok and valor ~= nil then
    return valor
  end
  return padrao
end

-- ── carregar / salvar ─────────────────────────────────────────

local function normalizarMeta(dados)
  dados = dados or {}
  if type(dados.notas) ~= "table" then
    dados.notas = {}
  end
  if type(dados.arquivo) ~= "table" then
    dados.arquivo = {}
  end
  if type(dados.rotulos) ~= "table" then
    dados.rotulos = {}
  end
  return dados
end

function M.carregar()
  local meta = lerJson(META)
  if meta == nil then
    meta = normalizarMeta({})
    -- Versão antiga: só havia a lista de fixadas
    local fixadas = lerJson(".pinned.json")
    if fixadas ~= nil then
      for nome, sim in pairs(fixadas) do
        if type(nome) == "string" and sim == true then
          meta.notas[nome] = { fixada = true }
        end
      end
    end
  end
  M.meta = normalizarMeta(meta)
  local t = lerJson(TAREFAS)
  M.tarefas = (t and type(t.tarefas) == "table") and t.tarefas or {}
end

function M.salvarMeta()
  return gravarJson(META, M.meta)
end

function M.salvarTarefas()
  return gravarJson(TAREFAS, { versao = 1, tarefas = M.tarefas })
end

function M.configurar()
  M.dir = dirs.resolveNotesDir()
  local ext = aparar(M.config("extension", "md")):gsub("^%.", "")
  M.sufixo = "." .. (ext ~= "" and ext or "md")
  noctalia.mkdirAll(M.dir)
  noctalia.mkdirAll(caminho(PASTA_ARQUIVO))
  M.carregar()
end

-- ── notas ─────────────────────────────────────────────────────

function M.nomeBase(arquivo)
  return arquivo:sub(1, #arquivo - #M.sufixo)
end

function M.nomePadrao(arquivo)
  return M.nomeBase(arquivo):match(PADRAO_DATA) ~= nil
end

function M.ehNota(nome)
  return #nome > #M.sufixo and nome:sub(-#M.sufixo) == M.sufixo and nome:sub(1, 1) ~= "."
end

-- Tira a marcação de uma linha de markdown para virar texto corrido
function M.semMarkdown(linha)
  local s = linha
  s = s:gsub("^%s*#+%s*", "")
  s = s:gsub("^%s*[-*+]%s+%[[ xX]%]%s*", "")
  s = s:gsub("^%s*[-*+]%s+", "")
  s = s:gsub("^%s*%d+[.)]%s+", "")
  s = s:gsub("^%s*>%s*", "")
  s = s:gsub("%*%*", ""):gsub("__", ""):gsub("`", ""):gsub("~~", "")
  s = s:gsub("%[([^%]]*)%]%([^%)]*%)", "%1")
  return aparar(s)
end

-- Texto corrido de várias linhas de markdown: "a  ·  b  ·  c"
function M.previa(texto)
  local partes = {}
  for linha in ((texto or "") .. "\n"):gmatch("(.-)\n") do
    local limpa = M.semMarkdown(linha)
    if limpa ~= "" and not linha:match("^%s*```") then
      table.insert(partes, limpa)
    end
  end
  return table.concat(partes, "  ·  ")
end

local function resumir(arquivo, texto)
  local linhas = {}
  local emCodigo = false
  for linha in (texto .. "\n"):gmatch("(.-)\n") do
    if linha:match("^%s*```") then
      emCodigo = not emCodigo
    elseif not linha:match("^%s*[-|:]+%s*$") then
      local limpa = emCodigo and aparar(linha) or M.semMarkdown(linha)
      if limpa ~= "" then
        table.insert(linhas, limpa)
      end
    end
  end
  local titulo
  if M.nomePadrao(arquivo) then
    titulo = table.remove(linhas, 1) or "Nova nota"
  else
    titulo = M.nomeBase(arquivo)
  end
  local sub = table.concat(linhas, "  ·  ")
  if utf8.len(sub) and utf8.len(sub) > 240 then
    sub = sub:sub(1, utf8.offset(sub, 240) - 1) .. "…"
  end
  return titulo, sub
end

function M.resumo(arquivo)
  local info = noctalia.fileInfo(caminho(arquivo))
  if info == nil then
    return nil
  end
  local cache = resumos[arquivo]
  if cache and cache.mtime == info.mtime and cache.tamanho == info.size then
    return cache
  end
  local texto = noctalia.readFile(caminho(arquivo)) or ""
  local titulo, sub = resumir(arquivo, texto)
  local palavras = select(2, texto:gsub("%S+", ""))
  cache = {
    arquivo = arquivo,
    mtime = info.mtime,
    tamanho = info.size,
    titulo = titulo,
    subtitulo = sub,
    vazio = aparar(texto) == "",
    palavras = palavras,
  }
  resumos[arquivo] = cache
  return cache
end

function M.lerNota(arquivo)
  return noctalia.readFile(caminho(arquivo)) or ""
end

function M.infoNota(arquivo)
  return M.meta.notas[arquivo] or {}
end

-- Notas da lista (com resumo e metadados), fixadas primeiro
function M.notas()
  local lista = {}
  for _, nome in ipairs(noctalia.listDir(M.dir) or {}) do
    if M.ehNota(nome) then
      local r = M.resumo(nome)
      if r then
        local info = M.infoNota(nome)
        table.insert(lista, {
          arquivo = nome,
          titulo = r.titulo,
          subtitulo = r.subtitulo,
          vazio = r.vazio,
          palavras = r.palavras,
          mtime = r.mtime,
          criada = info.criada or r.mtime,
          cor = info.cor,
          fixada = info.fixada == true,
        })
      end
    end
  end
  local ordem = M.ordemNotas()
  table.sort(lista, function(a, b)
    if a.fixada ~= b.fixada then
      return a.fixada
    end
    if ordem == "nome" then
      return a.titulo:lower() < b.titulo:lower()
    elseif ordem == "criacao" and a.criada ~= b.criada then
      return a.criada > b.criada
    elseif a.mtime ~= b.mtime then
      return a.mtime > b.mtime
    end
    return a.arquivo < b.arquivo
  end)
  return lista
end

-- ── nomes das cores ───────────────────────────────────────────
-- Cada cor pode ganhar um nome próprio (vermelho = "Trabalho", rosa = "Pessoal");
-- vale para filtros, cartões, tarefas e para o #nome da captura rápida.

function M.temRotulo(id)
  return id ~= nil and aparar(M.meta.rotulos[id] or "") ~= ""
end

function M.rotulo(id)
  if id == nil then
    return nil
  end
  if M.temRotulo(id) then
    return aparar(M.meta.rotulos[id])
  end
  local c = tema.cor(id)
  return c and c.nome or id
end

function M.definirRotulo(id, nome)
  M.carregar()
  local n = aparar(nome)
  M.meta.rotulos[id] = n ~= "" and n or nil
  M.salvarMeta()
  M.bump()
end

local acentos = { ["á"] = "a", ["à"] = "a", ["â"] = "a", ["ã"] = "a", ["é"] = "e", ["ê"] = "e", ["í"] = "i", ["ó"] = "o", ["ô"] = "o", ["õ"] = "o", ["ú"] = "u", ["ç"] = "c" }
function M.normalizar(s)
  s = (s or ""):lower()
  for de, para in pairs(acentos) do
    s = s:gsub(de, para)
  end
  return s
end

-- "#trabalho" -> "vermelho" (procura pelo nome dado à cor; espaços viram nada)
function M.corPorRotulo(texto)
  local alvo = M.normalizar(texto):gsub("[%s_%-]", "")
  for id, nome in pairs(M.meta.rotulos) do
    if M.normalizar(nome):gsub("[%s_%-]", "") == alvo then
      return id
    end
  end
  return nil
end

-- Preferências de visualização guardadas junto dos dados (.notas.json "prefs")
function M.preferencia(chave, padrao)
  local p = type(M.meta.prefs) == "table" and M.meta.prefs[chave]
  if p == nil then
    return padrao
  end
  return p
end

function M.definirPreferencia(chave, valor)
  M.carregar()
  if type(M.meta.prefs) ~= "table" then
    M.meta.prefs = {}
  end
  M.meta.prefs[chave] = valor
  M.salvarMeta()
  M.bump()
end

M.ORDENS = { "recentes", "nome", "criacao" }

-- Ordem escolhida no botão da lista (guardada em .notas.json); senão, a da configuração
function M.ordemNotas()
  return M.meta.ordem or M.config("ordem_notas", "recentes")
end

function M.trocarOrdem()
  M.carregar()
  local atual = M.ordemNotas()
  local prox = M.ORDENS[1]
  for i, o in ipairs(M.ORDENS) do
    if o == atual then
      prox = M.ORDENS[i % #M.ORDENS + 1]
    end
  end
  M.meta.ordem = prox
  M.salvarMeta()
  M.bump()
  return prox
end

local function nomeLivre(base, pasta)
  local prefixo = pasta and (pasta .. "/") or ""
  local nome = base .. M.sufixo
  local n = 2
  while noctalia.fileExists(caminho(prefixo .. nome)) do
    nome = base .. " (" .. n .. ")" .. M.sufixo
    n += 1
  end
  return nome
end

local function limparTitulo(titulo)
  local t = aparar((titulo or ""):gsub("[/\\%c]", " "):gsub("^%.+", ""))
  if utf8.len(t) and utf8.len(t) > 80 then
    t = t:sub(1, utf8.offset(t, 81) - 1)
  end
  return aparar(t)
end

function M.criarNota(titulo, conteudo, cor)
  M.carregar()
  local base = limparTitulo(titulo)
  if base == "" then
    base = noctalia.formatTime("%Y-%m-%d %H.%M.%S")
  end
  local nome = nomeLivre(base)
  local ok, err = noctalia.writeFile(caminho(nome), conteudo or "")
  if not ok then
    noctalia.notifyError("Notas", err or "Falha ao criar a nota")
    return nil
  end
  M.meta.notas[nome] = { criada = os.time(), cor = cor }
  M.salvarMeta()
  M.bump()
  return nome
end

function M.salvarConteudo(arquivo, texto)
  local ok, err = noctalia.writeFile(caminho(arquivo), texto)
  if not ok then
    noctalia.notifyError("Notas", err or "Falha ao salvar")
  end
  return ok
end

-- Renomeia pelo título; devolve o novo nome (ou o mesmo, se nada mudou)
function M.renomearNota(arquivo, titulo)
  local base = limparTitulo(titulo)
  if base == "" or base == M.nomeBase(arquivo) then
    return arquivo
  end
  M.carregar()
  local novo = nomeLivre(base)
  local ok, err = noctalia.renameFile(caminho(arquivo), caminho(novo))
  if not ok then
    noctalia.notifyError("Notas", err or "Falha ao renomear")
    return arquivo
  end
  M.meta.notas[novo] = M.meta.notas[arquivo]
  M.meta.notas[arquivo] = nil
  M.salvarMeta()
  resumos[arquivo] = nil
  M.bump()
  return novo
end

local function mexerInfo(arquivo, fn)
  M.carregar()
  local info = M.meta.notas[arquivo] or {}
  fn(info)
  M.meta.notas[arquivo] = info
  M.salvarMeta()
  M.bump()
end

function M.definirCor(arquivo, cor)
  mexerInfo(arquivo, function(info)
    info.cor = cor
  end)
end

function M.alternarFixada(arquivo)
  local agora
  mexerInfo(arquivo, function(info)
    info.fixada = not info.fixada or nil
    agora = info.fixada == true
  end)
  return agora
end

-- Apaga uma nota: sem texto some (com desfazer); com texto vai para o Arquivo.
-- Devolve "apagada" ou "arquivada" e uma função que desfaz.
function M.apagarNota(arquivo)
  M.carregar()
  local texto = M.lerNota(arquivo)
  local info = M.meta.notas[arquivo]
  local r = M.resumo(arquivo) or {}
  if aparar(texto) == "" and M.config("apagar_vazias", true) then
    noctalia.removeFile(caminho(arquivo))
    M.meta.notas[arquivo] = nil
    M.salvarMeta()
    M.bump()
    return "apagada", function()
      M.carregar()
      noctalia.writeFile(caminho(arquivo), texto)
      M.meta.notas[arquivo] = info
      M.salvarMeta()
      M.bump()
    end
  end
  local destino = nomeLivre(M.nomeBase(arquivo), PASTA_ARQUIVO)
  local ok, err = noctalia.renameFile(caminho(arquivo), caminho(PASTA_ARQUIVO .. "/" .. destino))
  if not ok then
    noctalia.notifyError("Notas", err or "Falha ao arquivar")
    return nil
  end
  local item = {
    id = novoId(),
    tipo = "nota",
    arquivo = destino,
    original = arquivo,
    titulo = r.titulo or M.nomeBase(arquivo),
    subtitulo = r.subtitulo or "",
    cor = info and info.cor,
    info = info,
    em = os.time(),
  }
  table.insert(M.meta.arquivo, item)
  M.meta.notas[arquivo] = nil
  M.salvarMeta()
  resumos[arquivo] = nil
  M.bump()
  return "arquivada", function()
    M.restaurar(item.id)
  end
end

-- ── tarefas ───────────────────────────────────────────────────

function M.tarefa(id)
  for i, t in ipairs(M.tarefas) do
    if t.id == id then
      return t, i
    end
  end
  return nil
end

function M.adicionarTarefa(dados)
  M.carregar()
  local t = {
    id = novoId(),
    titulo = aparar(dados.titulo),
    descricao = dados.descricao or "",
    prioridade = dados.prioridade or 4,
    data = dados.data,
    hora = dados.hora,
    cor = dados.cor,
    lembretes = (dados.lembretes and #dados.lembretes > 0) and dados.lembretes or nil,
    repetir = dados.repetir,
    evento = dados.evento or nil,
    feita = false,
    criada = os.time(),
  }
  if t.titulo == "" then
    t.titulo = "Nova tarefa"
  end
  -- Repete mas não tem data: começa na primeira ocorrência a partir de hoje
  if t.repetir and t.data == nil then
    local hoje = datas.hoje()
    t.data = hoje
    if not M.repeteEm(t, hoje) then
      t.data = M.proximaOcorrencia(t, hoje)
    end
  end
  table.insert(M.tarefas, t)
  M.salvarTarefas()
  M.bump()
  return t
end

-- ── tempo: repetição, lembretes e eventos ─────────────────────

M.REPETICOES = {
  { id = "diario", nome = "Todo dia" },
  { id = "uteis", nome = "Dias úteis" },
  { id = "semanal", nome = "Toda semana" },
  { id = "mensal", nome = "Todo mês" },
}

function M.nomeRepeticao(id)
  for _, r in ipairs(M.REPETICOES) do
    if r.id == id then
      return r.nome
    end
  end
  return nil
end

-- O dia cai no padrão de repetição da tarefa? (nunca antes da data de início)
function M.repeteEm(t, dia)
  if not t.repetir then
    return false
  end
  local base = t.data or dia
  if dia < base then
    return false
  end
  if t.repetir == "diario" then
    return true
  elseif t.repetir == "uteis" then
    local w = datas.diaDaSemana(dia)
    return w >= 2 and w <= 6
  elseif t.repetir == "semanal" then
    return datas.diaDaSemana(dia) == datas.diaDaSemana(base)
  elseif t.repetir == "mensal" then
    return dia:sub(9, 10) == base:sub(9, 10)
  end
  return false
end

-- Primeira ocorrência depois de `dia`
function M.proximaOcorrencia(t, dia)
  local d = dia
  for _ = 1, 400 do
    d = datas.somar(d, 1)
    if M.repeteEm(t, d) then
      return d
    end
  end
  return datas.somar(dia, 1)
end

-- Data que vale hoje: uma tarefa que repete e ficou para trás volta para hoje
-- se hoje é dia dela (não vira "atrasada" todo dia)
function M.dataEfetiva(t)
  local hoje = datas.hoje()
  if t.repetir and t.data and t.data < hoje and M.repeteEm(t, hoje) then
    return hoje
  end
  return t.data
end

-- Horários da tarefa: a hora + os lembretes, sem repetir, em ordem
function M.horarios(t)
  local visto, out = {}, {}
  local function add(h)
    if type(h) == "string" and h ~= "" and not visto[h] then
      visto[h] = true
      table.insert(out, h)
    end
  end
  add(t.hora)
  for _, h in ipairs(t.lembretes or {}) do
    add(h)
  end
  table.sort(out)
  return out
end

-- Evento (sem repetir) cujo dia já passou: sai das listas de pendentes
function M.eventoPassado(t)
  return t.evento == true and not t.repetir and t.data ~= nil and t.data < datas.hoje()
end

-- `false` limpa um campo (data/hora/cor/lembretes/repetir/evento)
function M.atualizarTarefa(id, campos)
  M.carregar()
  local t = M.tarefa(id)
  if t == nil then
    return nil
  end
  for k, v in pairs(campos) do
    if v == false and (k == "data" or k == "hora" or k == "cor" or k == "lembretes" or k == "repetir" or k == "evento") then
      t[k] = nil
    else
      t[k] = v
    end
  end
  M.salvarTarefas()
  M.bump()
  return t
end

-- Concluir uma tarefa que repete não a fecha: ela pula para a próxima
-- ocorrência. Devolve (tarefa, próximaData) nesse caso.
function M.concluirTarefa(id, feita)
  M.carregar()
  local t = M.tarefa(id)
  if t == nil then
    return nil
  end
  if feita and t.repetir then
    local hoje = datas.hoje()
    local base = M.dataEfetiva(t) or hoje
    if base < hoje then
      base = hoje
    end
    t.data = M.proximaOcorrencia(t, base)
    t.ultimaConclusao = os.time()
    t.feita = false
    t.feitaEm = nil
    M.salvarTarefas()
    M.bump()
    return t, t.data
  end
  return M.atualizarTarefa(id, { feita = feita, feitaEm = feita and os.time() or false })
end

-- Sem descrição some (com desfazer); com descrição vai para o Arquivo
function M.apagarTarefa(id)
  M.carregar()
  local t, i = M.tarefa(id)
  if t == nil then
    return nil
  end
  table.remove(M.tarefas, i)
  local tipo = "apagada"
  local item
  if aparar(t.descricao) ~= "" then
    tipo = "arquivada"
    item = {
      id = novoId(),
      tipo = "tarefa",
      tarefa = t,
      titulo = t.titulo,
      subtitulo = M.previa(t.descricao),
      cor = t.cor,
      em = os.time(),
    }
    table.insert(M.meta.arquivo, item)
    M.salvarMeta()
  end
  M.salvarTarefas()
  M.bump()
  return tipo, function()
    if item then
      M.restaurar(item.id)
    else
      M.carregar()
      table.insert(M.tarefas, math.min(i, #M.tarefas + 1), t)
      M.salvarTarefas()
      M.bump()
    end
  end
end

local function ordemTarefas(a, b)
  local da, db = M.dataEfetiva(a) or "9999", M.dataEfetiva(b) or "9999"
  if da ~= db then
    return da < db
  end
  if (a.hora or "99") ~= (b.hora or "99") then
    return (a.hora or "99") < (b.hora or "99")
  end
  if (a.prioridade or 4) ~= (b.prioridade or 4) then
    return (a.prioridade or 4) < (b.prioridade or 4)
  end
  return (a.criada or 0) < (b.criada or 0)
end

-- Grupos para cada visão: { { titulo, tarefas = {…}, cor } }
function M.visao(nome)
  local hoje = datas.hoje()
  local grupos = {}
  local function grupo(titulo, cor)
    local g = { titulo = titulo, cor = cor, tarefas = {} }
    table.insert(grupos, g)
    return g
  end
  local pendentes, feitas, eventosPassados = {}, {}, {}
  for _, t in ipairs(M.tarefas) do
    if t.feita then
      table.insert(feitas, t)
    elseif M.eventoPassado(t) then
      table.insert(eventosPassados, t)
    else
      table.insert(pendentes, t)
    end
  end
  table.sort(pendentes, ordemTarefas)
  table.sort(feitas, function(a, b)
    return (a.feitaEm or 0) > (b.feitaEm or 0)
  end)

  if nome == "hoje" then
    local atrasadas, deHoje = grupo("Atrasadas", "#f0606a"), grupo("Hoje", nil)
    for _, t in ipairs(pendentes) do
      local d = M.dataEfetiva(t)
      if d and d < hoje then
        table.insert(atrasadas.tarefas, t)
      elseif d == hoje then
        table.insert(deHoje.tarefas, t)
      end
    end
    if M.config("concluidas_em_hoje", true) then
      local g = grupo("Concluídas hoje", nil)
      g.feitas = true
      for _, t in ipairs(feitas) do
        if t.feitaEm and os.date("%Y-%m-%d", t.feitaEm) == hoje then
          table.insert(g.tarefas, t)
        end
      end
    end
  elseif nome == "embreve" then
    local porData = {}
    for _, t in ipairs(pendentes) do
      local d = M.dataEfetiva(t)
      if d and d > hoje then
        local g = porData[d]
        if g == nil then
          g = grupo(datas.cabecalho(d), nil)
          porData[d] = g
        end
        table.insert(g.tarefas, t)
      end
    end
  elseif nome == "agenda" then
    -- Linha do tempo de hoje: cada tarefa uma vez, no próximo horário dela
    local agora = os.date("%H:%M")
    local itens = {}
    for _, t in ipairs(pendentes) do
      if M.dataEfetiva(t) == hoje then
        local hs = M.horarios(t)
        if #hs > 0 then
          local prox = nil
          for _, h in ipairs(hs) do
            if h >= agora then
              prox = h
              break
            end
          end
          table.insert(itens, { t = t, h = prox or hs[#hs], passou = prox == nil })
        end
      end
    end
    table.sort(itens, function(a, b)
      if a.passou ~= b.passou then
        return not a.passou
      end
      return a.h < b.h
    end)
    local porHora = {}
    for _, it in ipairs(itens) do
      local chave = it.passou and "passou" or it.h
      local g = porHora[chave]
      if g == nil then
        g = grupo(it.passou and "Já passou" or it.h, it.passou and nil or "#5aa6ff")
        porHora[chave] = g
      end
      table.insert(g.tarefas, it.t)
    end
  elseif nome == "todas" then
    local atrasadas = grupo("Atrasadas", "#f0606a")
    local deHoje = grupo("Hoje", nil)
    local proximas = grupo("Próximos dias", nil)
    local semData = grupo("Sem data", nil)
    for _, t in ipairs(pendentes) do
      local d = M.dataEfetiva(t)
      if d == nil then
        table.insert(semData.tarefas, t)
      elseif d < hoje then
        table.insert(atrasadas.tarefas, t)
      elseif d == hoje then
        table.insert(deHoje.tarefas, t)
      else
        table.insert(proximas.tarefas, t)
      end
    end
  elseif nome == "concluidas" then
    local g = grupo("Concluídas", nil)
    g.feitas = true
    g.tarefas = feitas
    local ev = grupo("Eventos passados", nil)
    ev.feitas = true
    ev.tarefas = eventosPassados
  end

  local out = {}
  for _, g in ipairs(grupos) do
    if #g.tarefas > 0 then
      table.insert(out, g)
    end
  end
  return out
end

function M.contarHoje()
  local hoje = datas.hoje()
  local n, atrasadas = 0, 0
  for _, t in ipairs(M.tarefas) do
    local d = M.dataEfetiva(t)
    if not t.feita and not M.eventoPassado(t) and d and d <= hoje then
      n += 1
      if d < hoje then
        atrasadas += 1
      end
    end
  end
  return n, atrasadas
end

function M.contarPendentes()
  local n = 0
  for _, t in ipairs(M.tarefas) do
    if not t.feita then
      n += 1
    end
  end
  return n
end

-- ── conversões ────────────────────────────────────────────────

-- Joga uma nota para as tarefas (título vira a tarefa, o texto vira a descrição)
function M.notaParaTarefa(arquivo)
  M.carregar()
  local texto = M.lerNota(arquivo)
  local r = M.resumo(arquivo) or { titulo = M.nomeBase(arquivo) }
  local descricao = texto
  if M.nomePadrao(arquivo) then
    -- o título veio da primeira linha: tira ela da descrição
    descricao = texto:gsub("^%s*[^\n]*\n?", "", 1)
  end
  local info = M.meta.notas[arquivo] or {}
  local t = M.adicionarTarefa({ titulo = r.titulo, descricao = aparar(descricao), cor = info.cor })
  M.carregar()
  noctalia.removeFile(caminho(arquivo))
  M.meta.notas[arquivo] = nil
  M.salvarMeta()
  resumos[arquivo] = nil
  M.bump()
  return t, function()
    M.carregar()
    noctalia.writeFile(caminho(arquivo), texto)
    M.meta.notas[arquivo] = info
    M.salvarMeta()
    local _, i = M.tarefa(t.id)
    if i then
      table.remove(M.tarefas, i)
      M.salvarTarefas()
    end
    M.bump()
  end
end

function M.tarefaParaNota(id)
  M.carregar()
  local t, i = M.tarefa(id)
  if t == nil then
    return nil
  end
  local nome = M.criarNota(t.titulo, t.descricao or "", t.cor)
  M.carregar()
  local _, j = M.tarefa(id)
  if j then
    table.remove(M.tarefas, j)
    M.salvarTarefas()
  end
  M.bump()
  return nome
end

-- ── arquivo ───────────────────────────────────────────────────

function M.arquivo()
  local lista = {}
  for _, item in ipairs(M.meta.arquivo) do
    table.insert(lista, item)
  end
  table.sort(lista, function(a, b)
    return (a.em or 0) > (b.em or 0)
  end)
  return lista
end

local function itemArquivo(id)
  for i, item in ipairs(M.meta.arquivo) do
    if item.id == id then
      return item, i
    end
  end
  return nil
end

function M.restaurar(id)
  M.carregar()
  local item, i = itemArquivo(id)
  if item == nil then
    return nil
  end
  local resultado
  if item.tipo == "nota" then
    local nome = nomeLivre(M.nomeBase(item.original or item.arquivo))
    local ok, err = noctalia.renameFile(caminho(PASTA_ARQUIVO .. "/" .. item.arquivo), caminho(nome))
    if not ok then
      noctalia.notifyError("Notas", err or "Falha ao restaurar")
      return nil
    end
    M.meta.notas[nome] = item.info or { cor = item.cor }
    resultado = nome
  else
    table.insert(M.tarefas, item.tarefa)
    M.salvarTarefas()
    resultado = item.tarefa.id
  end
  table.remove(M.meta.arquivo, i)
  M.salvarMeta()
  M.bump()
  return resultado
end

local function removerDeVez(item)
  if item.tipo == "nota" then
    noctalia.removeFile(caminho(PASTA_ARQUIVO .. "/" .. item.arquivo))
  end
end

function M.apagarDeVez(id)
  M.carregar()
  local item, i = itemArquivo(id)
  if item == nil then
    return
  end
  removerDeVez(item)
  table.remove(M.meta.arquivo, i)
  M.salvarMeta()
  M.bump()
end

function M.esvaziarArquivo()
  M.carregar()
  for _, item in ipairs(M.meta.arquivo) do
    removerDeVez(item)
  end
  M.meta.arquivo = {}
  M.salvarMeta()
  M.bump()
end

-- Apaga do arquivo o que tem mais de `dias` dias (0 = nunca)
function M.limparArquivo(dias)
  if dias == nil or dias <= 0 then
    return 0
  end
  M.carregar()
  local limite = os.time() - dias * 86400
  local ficam, n = {}, 0
  for _, item in ipairs(M.meta.arquivo) do
    if (item.em or 0) < limite then
      removerDeVez(item)
      n += 1
    else
      table.insert(ficam, item)
    end
  end
  if n > 0 then
    M.meta.arquivo = ficam
    M.salvarMeta()
    M.bump()
  end
  return n
end

-- Texto de uma nota arquivada (para pré-visualizar no Arquivo)
function M.lerArquivada(item)
  if item.tipo == "nota" then
    return noctalia.readFile(caminho(PASTA_ARQUIVO .. "/" .. item.arquivo)) or ""
  end
  return item.tarefa and item.tarefa.descricao or ""
end

return M
