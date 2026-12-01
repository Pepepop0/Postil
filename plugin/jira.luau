--!nonstrict
-- Integração com o Jira (Cloud ou Server/Data Center): busca por filtros,
-- detalhe do ticket, apontamento de horas (worklog) e cronômetro.
--
-- Configuração: jira_url e jira_email nas configurações do plugin; a chave
-- (API token no Cloud, Personal Access Token no Server) fica no chaveiro:
--   secret-tool store --label="Jira (Noctalia)" service noctalia-jira
--
-- Cloud (*.atlassian.net): API v3, autenticação básica e-mail + token.
-- Server/Data Center: API v2, "Authorization: Bearer <token>".

local store = require("./store.luau")
local datas = require("./datas.luau")

local M = {}

M.FILTROS = {
  -- Com um quadro configurado (jira_quadro), a sprint ativa dele inteira, na ordem
  -- do quadro (ver M.buscarFiltro). Sem quadro: sprints abertas em que eu participo
  { id = "sprint", texto = "Minha sprint", glyph = "target", jql = "sprint in openSprints() AND (assignee = currentUser() OR reporter = currentUser() OR watcher = currentUser()) ORDER BY priority DESC, updated DESC" },
  { id = "minhas", texto = "Atribuídas", glyph = "user", jql = "assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC" },
  { id = "andamento", texto = "Em andamento", glyph = "progress", jql = "assignee = currentUser() AND statusCategory = \"In Progress\" ORDER BY updated DESC" },
  { id = "apontei", texto = "Apontei", glyph = "clock-hour-4", jql = "worklogAuthor = currentUser() AND worklogDate >= startOfWeek() ORDER BY updated DESC" },
  { id = "reportadas", texto = "Reportadas", glyph = "users", jql = "reporter = currentUser() AND statusCategory != Done ORDER BY updated DESC" },
  { id = "recentes", texto = "Recentes", glyph = "history", jql = "issuekey in issueHistory() ORDER BY lastViewed DESC" },
}

local CAMPOS = "summary,status,priority,issuetype,assignee,updated,timespent,timeoriginalestimate,timeestimate,project,parent"

local aparar = store.aparar
local tokenCache = nil

-- Arquivos do plugin em pluginDataDir() (cronômetro, jornada, registro local)
local function arquivoDados(nome)
  local dir = noctalia.pluginDataDir()
  return dir and (dir .. "/" .. nome) or nil
end

local function lerJson(nome)
  local p = arquivoDados(nome)
  local bruto = p and noctalia.readFile(p)
  if bruto and bruto ~= "" then
    local ok, d = pcall(noctalia.json.decode, bruto)
    if ok and type(d) == "table" then
      return d
    end
  end
  return nil
end

local function gravarJson(nome, dados)
  local p = arquivoDados(nome)
  if p then
    noctalia.writeFile(p, noctalia.json.encode(dados))
  end
end

-- O cronômetro só existe se ligado nas configurações (jira_cronometro)
function M.cronometroLigado()
  return store.config("jira_cronometro", false) == true
end


-- ── configuração ──────────────────────────────────────────────

function M.config()
  local url = aparar(store.config("jira_url", "")):gsub("/+$", "")
  if url ~= "" and not url:match("^https?://") then
    url = "https://" .. url
  end
  local cloud = url:find("atlassian%.net") ~= nil
  local auth = store.config("jira_auth", "auto")
  if auth == "auto" then
    auth = cloud and "basic" or "bearer"
  end
  return {
    url = url,
    email = aparar(store.config("jira_email", "")),
    cloud = cloud,
    versao = cloud and "3" or "2",
    auth = auth,
    max = store.config("jira_max", 30),
    host = url:gsub("^https?://", ""),
  }
end

function M.configurado()
  local c = M.config()
  return c.url ~= "" and (c.auth ~= "basic" or c.email ~= "")
end

-- Filtros prontos + os do usuário (jira_filtros: nome -> JQL)
function M.filtros()
  local lista = {}
  for _, f in ipairs(M.FILTROS) do
    table.insert(lista, f)
  end
  local extras = store.config("jira_filtros", nil)
  if type(extras) == "table" then
    local nomes = {}
    for nome in pairs(extras) do
      table.insert(nomes, nome)
    end
    table.sort(nomes)
    for _, nome in ipairs(nomes) do
      table.insert(lista, { id = "x:" .. nome, texto = nome, glyph = "filter", jql = extras[nome] })
    end
  end
  return lista
end

function M.filtro(id)
  for _, f in ipairs(M.filtros()) do
    if f.id == id then
      return f
    end
  end
  return M.FILTROS[1]
end

-- Quadro da "Minha sprint": o número dele (aceita o link colado do navegador)
function M.quadro()
  local v = tostring(store.config("jira_quadro", "") or "")
  return v:match("boards/(%d+)") or v:match("rapidView=(%d+)") or v:match("^%s*(%d+)%s*$")
end

local sprintCache = nil -- { quadro, quando, sprint = { id, nome, fim = "AAAA-MM-DD" } }

-- Sprint ativa mais recente do quadro: um quadro pode ter uma sprint antiga que
-- ninguém fechou e continua "ativa". cb(sprint ou nil, erro)
function M.sprintAtual(cb)
  local quadro = M.quadro()
  if quadro == nil then
    cb(nil)
    return
  end
  if sprintCache and sprintCache.quadro == quadro and os.time() - sprintCache.quando < 600 then
    cb(sprintCache.sprint)
    return
  end
  M.requisitar("GET", "/rest/agile/1.0/board/" .. quadro .. "/sprint?state=active", nil, function(dados, erro)
    if erro then
      cb(nil, erro)
      return
    end
    local melhor = nil
    for _, s in ipairs(dados.values or {}) do
      if melhor == nil or (s.startDate or "") > (melhor.startDate or "") then
        melhor = s
      end
    end
    local sprint = melhor and { id = melhor.id, nome = melhor.name, fim = (melhor.endDate or ""):sub(1, 10) } or nil
    sprintCache = { quadro = quadro, quando = os.time(), sprint = sprint }
    cb(sprint)
  end)
end

-- A última sprint encontrada (para mostrar o nome sem outra chamada)
function M.sprintEmCache()
  if sprintCache and sprintCache.quadro == M.quadro() then
    return sprintCache.sprint
  end
  return nil
end

-- ── chave (chaveiro do sistema) ───────────────────────────────

function M.comToken(cb)
  if tokenCache then
    cb(tokenCache)
    return
  end
  local ok = noctalia.runAsync({ "secret-tool", "lookup", "service", "noctalia-jira" }, function(r)
    local t = aparar(r.stdout or "")
    if r.exitCode == 0 and t ~= "" then
      tokenCache = t
      cb(t)
    else
      cb(nil, "semchave")
    end
  end)
  if not ok then
    cb(nil, "semchave")
  end
end

function M.esquecerToken()
  tokenCache = nil
end

M.COMANDO_CHAVE = 'secret-tool store --label="Jira (Noctalia)" service noctalia-jira'

-- ── HTTP ──────────────────────────────────────────────────────

local function codificar(s)
  return (tostring(s):gsub("[^%w%-_%.~]", function(ch)
    return string.format("%%%02X", string.byte(ch))
  end))
end
M.codificar = codificar

local function mensagemErro(resp, corpo)
  local status = resp.status or 0
  if status == 0 then
    return "Sem conexão com o Jira (VPN ligada? URL certa?)"
  elseif status == 401 then
    return "Chave ou e-mail recusados (401). Gere uma chave nova?"
  elseif status == 403 then
    return "Sem permissão (403)"
  elseif status == 404 then
    return "Não encontrado (404) — confira a URL e a chave do ticket"
  elseif status == 429 then
    return "Jira pediu para esperar um pouco (429)"
  end
  if type(corpo) == "table" then
    if type(corpo.errorMessages) == "table" and corpo.errorMessages[1] then
      return corpo.errorMessages[1]
    end
    if type(corpo.errors) == "table" then
      for _, v in pairs(corpo.errors) do
        return tostring(v)
      end
    end
  end
  return "Erro " .. status .. " do Jira"
end

-- cb(dados, erro); erro "semchave" quando a chave não está no chaveiro
function M.requisitar(metodo, caminho, corpo, cb)
  if not M.configurado() then
    cb(nil, "semconfig")
    return
  end
  M.comToken(function(token, erro)
    if not token then
      cb(nil, erro)
      return
    end
    local c = M.config()
    local req = {
      url = c.url .. caminho,
      method = metodo,
      headers = { "Accept: application/json" },
      follow_redirects = true,
    }
    if corpo ~= nil then
      req.body = noctalia.json.encode(corpo)
      table.insert(req.headers, "Content-Type: application/json")
    end
    if c.auth == "basic" then
      req.basic_username = c.email
      req.basic_password = token
    else
      table.insert(req.headers, "Authorization: Bearer " .. token)
    end
    local aceito = noctalia.http(req, function(resp)
      local dados = nil
      if resp.body and resp.body ~= "" then
        local ok, d = pcall(noctalia.json.decode, resp.body)
        if ok then
          dados = d
        end
      end
      if resp.status and resp.status >= 200 and resp.status < 300 then
        cb(dados or {}, nil)
      else
        if resp.status == 401 then
          tokenCache = nil
        end
        cb(nil, mensagemErro(resp, dados))
      end
    end)
    if not aceito then
      cb(nil, "Não deu para iniciar a requisição")
    end
  end)
end

-- ── datas do Jira ─────────────────────────────────────────────


-- "2026-10-27T09:12:34.000-0300" -> unix
function M.lerData(iso)
  if type(iso) ~= "string" then
    return nil
  end
  local a, m, d, h, mi, s = iso:match("^(%d+)%-(%d+)%-(%d+)T(%d+):(%d+):(%d+)")
  if a == nil then
    return nil
  end
  local campos = { year = tonumber(a), month = tonumber(m), day = tonumber(d), hour = tonumber(h), min = tonumber(mi), sec = tonumber(s) }
  local sinal, oh, om = iso:match("([%+%-])(%d%d):?(%d%d)$")
  if sinal then
    -- hora "de parede" no fuso indicado -> instante
    local fuso = (tonumber(oh) * 3600 + tonumber(om) * 60) * (sinal == "-" and -1 or 1)
    return datas.epochUtc(campos) - fuso
  end
  return datas.epochLocal(campos)
end

-- unix -> "2026-10-27T09:00:00.000-0300" (formato do campo started)
function M.formatarData(t)
  local fuso = datas.fuso()
  local sinal = fuso < 0 and "-" or "+"
  local f = math.abs(fuso)
  return os.date("%Y-%m-%dT%H:%M:%S", t) .. ".000" .. string.format("%s%02d%02d", sinal, math.floor(f / 3600), math.floor((f % 3600) / 60))
end

-- ── durações ──────────────────────────────────────────────────

-- "1h30", "1h 30m", "1.5h", "1,5h", "90m", "90", "1:30", "2d" -> segundos
function M.lerDuracao(texto)
  local s = aparar(texto or ""):lower():gsub(",", ".")
  if s == "" then
    return nil
  end
  local h, m = s:match("^(%d+):(%d%d)$")
  if h then
    return tonumber(h) * 3600 + tonumber(m) * 60
  end
  if s:match("^%d+$") then
    return tonumber(s) * 60 -- número sozinho = minutos
  end
  local total, achou = 0, false
  for n, u in s:gmatch("(%d+%.?%d*)%s*([dhm])") do
    local v = tonumber(n)
    if u == "d" then
      total += v * 8 * 3600 -- dia de trabalho
    elseif u == "h" then
      total += v * 3600
    else
      total += v * 60
    end
    achou = true
  end
  -- "1h30" (minutos sem o m no fim)
  local resto = s:match("h%s*(%d+)$")
  if resto then
    total += tonumber(resto) * 60
  end
  if not achou or total <= 0 then
    return nil
  end
  return math.floor(total + 0.5)
end

function M.formatarDuracao(seg)
  if seg == nil then
    return "—"
  end
  seg = math.floor(seg + 0.5)
  local h = math.floor(seg / 3600)
  local m = math.floor((seg % 3600) / 60)
  if h > 0 and m > 0 then
    return h .. "h " .. m .. "m"
  elseif h > 0 then
    return h .. "h"
  end
  return math.max(m, seg > 0 and 1 or 0) .. "m"
end

-- "0:42:07"
function M.relogio(seg)
  seg = math.max(0, math.floor(seg))
  return string.format("%d:%02d:%02d", math.floor(seg / 3600), math.floor((seg % 3600) / 60), seg % 60)
end

-- ── modelo ────────────────────────────────────────────────────

local function normalizar(raw)
  local f = raw.fields or {}
  local st = f.status or {}
  local cat = st.statusCategory or {}
  return {
    key = raw.key,
    id = raw.id,
    resumo = f.summary or "",
    status = st.name or "",
    categoria = cat.key or "new", -- new | indeterminate | done
    tipo = f.issuetype and f.issuetype.name or "",
    subtarefa = f.issuetype and f.issuetype.subtask == true,
    prioridade = f.priority and f.priority.name or nil,
    responsavel = f.assignee and f.assignee.displayName or nil,
    atualizado = M.lerData(f.updated),
    gasto = f.timespent,
    estimado = f.timeoriginalestimate,
    restante = f.timeestimate,
    projeto = f.project and f.project.name or nil,
    pai = f.parent and f.parent.key or nil,
  }
end

-- Texto de uma descrição (string no v2, documento ADF no v3)
local function textoAdf(no, out)
  if type(no) ~= "table" then
    return
  end
  if no.type == "text" and no.text then
    table.insert(out, no.text)
  elseif no.type == "hardBreak" then
    table.insert(out, "\n")
  end
  if type(no.content) == "table" then
    for _, filho in ipairs(no.content) do
      textoAdf(filho, out)
    end
    if no.type == "paragraph" or no.type == "heading" or no.type == "listItem" then
      table.insert(out, "\n")
    end
  end
end

function M.textoDescricao(desc)
  if type(desc) == "string" then
    return desc
  end
  local out = {}
  textoAdf(desc, out)
  return aparar(table.concat(out))
end

local function adf(texto)
  return { type = "doc", version = 1, content = { { type = "paragraph", content = { { type = "text", text = texto } } } } }
end

-- ── chamadas ──────────────────────────────────────────────────

-- cb(lista, erro)
function M.buscar(jql, cb, limite)
  local c = M.config()
  local caminho = (c.cloud and "/rest/api/3/search/jql" or "/rest/api/2/search")
    .. "?jql=" .. codificar(jql) .. "&fields=" .. codificar(CAMPOS) .. "&maxResults=" .. (limite or c.max or 30)
  M.requisitar("GET", caminho, nil, function(dados, erro)
    if erro then
      cb(nil, erro)
      return
    end
    local lista = {}
    for _, raw in ipairs(dados.issues or {}) do
      table.insert(lista, normalizar(raw))
    end
    cb(lista, nil)
  end)
end

-- Busca de um filtro pelo id; a "Minha sprint" com quadro resolve a sprint antes
function M.buscarFiltro(id, cb, limite)
  local f = M.filtro(id)
  if f.id ~= "sprint" or M.quadro() == nil then
    M.buscar(f.jql, cb, limite)
    return
  end
  M.sprintAtual(function(sprint, erro)
    if erro then
      cb(nil, erro)
    elseif sprint == nil then
      cb({}, nil) -- o quadro está sem sprint ativa
    else
      M.buscar("sprint = " .. sprint.id .. " AND issuetype not in subTaskIssueTypes() ORDER BY Rank ASC", cb, limite)
    end
  end)
end

function M.issue(key, cb)
  local c = M.config()
  M.requisitar("GET", "/rest/api/" .. c.versao .. "/issue/" .. codificar(key) .. "?fields=" .. codificar(CAMPOS .. ",description"), nil, function(dados, erro)
    if erro then
      cb(nil, erro)
      return
    end
    local i = normalizar(dados)
    i.descricao = M.textoDescricao((dados.fields or {}).description)
    cb(i, nil)
  end)
end

-- Últimos apontamentos do ticket (mais recentes primeiro)
function M.worklogs(key, cb)
  local c = M.config()
  M.requisitar("GET", "/rest/api/" .. c.versao .. "/issue/" .. codificar(key) .. "/worklog?maxResults=200", nil, function(dados, erro)
    if erro then
      cb(nil, erro)
      return
    end
    local lista = {}
    for _, w in ipairs(dados.worklogs or {}) do
      table.insert(lista, {
        autorId = w.author and (w.author.accountId or w.author.name or w.author.key) or nil,
        autor = w.author and w.author.displayName or "",
        segundos = w.timeSpentSeconds or 0,
        inicio = M.lerData(w.started),
        comentario = M.textoDescricao(w.comment),
      })
    end
    table.sort(lista, function(a, b)
      return (a.inicio or 0) > (b.inicio or 0)
    end)
    cb(lista, nil)
  end)
end

local euCache = nil

function M.esquecerEu()
  euCache = nil
end

function M.eu(cb)
  if euCache then
    cb(euCache, nil)
    return
  end
  local c = M.config()
  M.requisitar("GET", "/rest/api/" .. c.versao .. "/myself", nil, function(dados, erro)
    if dados then
      euCache = dados
    end
    cb(dados, erro)
  end)
end

-- Aponta horas. `dia` = "AAAA-MM-DD"; hoje começa em (agora - duração), outro dia às 9h.
function M.apontar(key, segundos, dia, comentario, cb)
  local c = M.config()
  local inicio
  if dia == nil or dia == datas.hoje() then
    inicio = os.time() - segundos
  else
    local a, m, d = datas.partes(dia)
    inicio = datas.epochLocal({ year = a, month = m, day = d, hour = 9, min = 0, sec = 0 })
  end
  local corpo = { timeSpentSeconds = segundos, started = M.formatarData(inicio) }
  comentario = aparar(comentario or "")
  if comentario ~= "" then
    corpo.comment = c.versao == "3" and adf(comentario) or comentario
  end
  M.requisitar("POST", "/rest/api/" .. c.versao .. "/issue/" .. codificar(key) .. "/worklog", corpo, function(dados, erro)
    if not erro then
      M.registrarLocal(key, segundos, dia or datas.hoje())
    end
    cb(dados, erro)
  end)
end

-- Aponta o mesmo tempo em vários dias (um worklog por dia), um de cada vez.
-- cb(quantosDeramCerto, primeiroErro)
function M.apontarVarios(key, segundos, dias, comentario, cb)
  local ok, erro1 = 0, nil
  local i = 0
  local function proximo()
    i += 1
    if i > #dias then
      noctalia.state.set("jira_planilha_sujo", os.time())
      cb(ok, erro1)
      return
    end
    M.apontar(key, segundos, dias[i], comentario, function(_, erro)
      if erro then
        erro1 = erro1 or erro
      else
        ok += 1
      end
      proximo()
    end)
  end
  proximo()
end

-- ── jornada e planilha de horas ───────────────────────────────

M.DIAS_CURTOS = { "Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb" } -- por wday (1 = domingo)

-- Horas esperadas por dia da semana: { [wday] = horas }. Padrão: jira_horas_padrao de seg a sex.
function M.jornada()
  local padrao = tonumber(store.config("jira_horas_padrao", 8)) or 8
  local j = {}
  for w = 1, 7 do
    j[w] = (w >= 2 and w <= 6) and padrao or 0
  end
  local salvo = lerJson("jornada.json")
  if salvo then
    for w = 1, 7 do
      local v = tonumber(salvo[tostring(w)])
      if v then
        j[w] = v
      end
    end
  end
  return j
end

function M.definirJornada(wday, horas)
  local salvo = lerJson("jornada.json") or {}
  salvo[tostring(wday)] = horas
  gravarJson("jornada.json", salvo)
end

-- Semana (segunda a domingo) a `deslocamento` semanas de hoje
function M.semana(deslocamento)
  local hoje = datas.hoje()
  local w = datas.diaDaSemana(hoje) -- 1 = domingo
  local segunda = datas.somar(hoje, -((w + 5) % 7) + 7 * (deslocamento or 0))
  local dias = {}
  for i = 0, 6 do
    table.insert(dias, datas.somar(segunda, i))
  end
  return { inicio = segunda, fim = dias[7], dias = dias }
end

-- Minhas horas na semana, por ticket e por dia.
-- cb({ linhas = { { key, resumo, dias = { [data] = seg }, total } }, totais = { [data] = seg }, total }, erro)
function M.planilha(semana, cb)
  M.eu(function(eu, erroEu)
    if not eu then
      cb(nil, erroEu)
      return
    end
    local meuId = eu.accountId or eu.name or eu.key
    local jql = string.format('worklogAuthor = currentUser() AND worklogDate >= "%s" AND worklogDate <= "%s" ORDER BY key ASC', semana.inicio, semana.fim)
    local c = M.config()
    local caminho = (c.cloud and "/rest/api/3/search/jql" or "/rest/api/2/search")
      .. "?jql=" .. codificar(jql) .. "&fields=summary&maxResults=100"
    M.requisitar("GET", caminho, nil, function(dados, erro)
      if erro then
        cb(nil, erro)
        return
      end
      local issues = dados.issues or {}
      local resultado = { linhas = {}, totais = {}, total = 0 }
      if #issues == 0 then
        cb(resultado, nil)
        return
      end
      local inicioT = datas.epochLocal({ year = tonumber(semana.inicio:sub(1, 4)), month = tonumber(semana.inicio:sub(6, 7)), day = tonumber(semana.inicio:sub(9, 10)), hour = 0, min = 0, sec = 0 })
      local fimT = inicioT + 7 * 86400
      local faltam = #issues
      local erro1 = nil
      for _, raw in ipairs(issues) do
        local linha = { key = raw.key, resumo = (raw.fields or {}).summary or "", dias = {}, total = 0 }
        table.insert(resultado.linhas, linha)
        local extra = c.cloud and ("&startedAfter=" .. (inicioT * 1000) .. "&startedBefore=" .. (fimT * 1000)) or ""
        M.requisitar("GET", "/rest/api/" .. c.versao .. "/issue/" .. codificar(raw.key) .. "/worklog?maxResults=1000" .. extra, nil, function(wl, erroW)
          if wl then
            for _, w in ipairs(wl.worklogs or {}) do
              local autor = w.author and (w.author.accountId or w.author.name or w.author.key)
              local t = M.lerData(w.started)
              if autor == meuId and t and t >= inicioT and t < fimT then
                local dia = os.date("%Y-%m-%d", t)
                local seg = w.timeSpentSeconds or 0
                linha.dias[dia] = (linha.dias[dia] or 0) + seg
                linha.total += seg
                resultado.totais[dia] = (resultado.totais[dia] or 0) + seg
                resultado.total += seg
              end
            end
          else
            erro1 = erro1 or erroW
          end
          faltam -= 1
          if faltam == 0 then
            cb(resultado, erro1)
          end
        end)
      end
    end)
  end)
end

-- "2h", "1h30", "45m" (compacto, para a planilha)
function M.horasCurtas(seg)
  if seg == nil or seg <= 0 then
    return ""
  end
  local h = math.floor(seg / 3600)
  local m = math.floor((seg % 3600) / 60 + 0.5)
  if m == 60 then
    h, m = h + 1, 0
  end
  if h > 0 and m > 0 then
    return h .. "h" .. string.format("%02d", m)
  elseif h > 0 then
    return h .. "h"
  end
  return m .. "m"
end

function M.urlTicket(key)
  return M.config().url .. "/browse/" .. key
end

function M.abrirNoNavegador(key)
  noctalia.runAsync({ "xdg-open", M.urlTicket(key) })
end

-- ── cronômetro (persistente) e registro local ─────────────────

-- { key, resumo, inicio } ou nil (sempre nil com o cronômetro desligado)
function M.cronometro()
  if not M.cronometroLigado() then
    return nil
  end
  local d = lerJson("cronometro.json")
  if d and d.key and d.inicio then
    return d
  end
  return nil
end

function M.iniciarCronometro(issue)
  local d = { key = issue.key, resumo = issue.resumo, inicio = os.time() }
  gravarJson("cronometro.json", d)
  store.bump()
  return d
end

-- Para e devolve { key, resumo, segundos } (arredondado ao passo configurado)
function M.pararCronometro()
  local d = M.cronometro()
  if d == nil then
    return nil
  end
  gravarJson("cronometro.json", {})
  store.bump()
  local seg = os.time() - d.inicio
  local passo = (tonumber(store.config("jira_arredondar", "5")) or 5) * 60
  if passo > 60 then
    seg = math.max(passo, math.floor(seg / passo + 0.5) * passo)
  else
    seg = math.max(60, math.floor(seg / 60 + 0.5) * 60)
  end
  return { key = d.key, resumo = d.resumo, segundos = seg }
end

function M.descartarCronometro()
  gravarJson("cronometro.json", {})
  store.bump()
end

function M.registrarLocal(key, segundos, dia)
  local d = lerJson("apontamentos.json") or { itens = {} }
  table.insert(d.itens, { key = key, segundos = segundos, dia = dia, em = os.time() })
  -- guarda só os últimos 60 dias
  local limite = datas.somar(datas.hoje(), -60)
  local ficam = {}
  for _, it in ipairs(d.itens) do
    if (it.dia or "") >= limite then
      table.insert(ficam, it)
    end
  end
  d.itens = ficam
  gravarJson("apontamentos.json", d)
end

-- Total apontado por aqui num dia (padrão: hoje)
function M.totalDia(dia)
  dia = dia or datas.hoje()
  local d = lerJson("apontamentos.json")
  local total = 0
  for _, it in ipairs(d and d.itens or {}) do
    if it.dia == dia then
      total += it.segundos or 0
    end
  end
  return total
end

return M
