--!nonstrict
-- Configurações próprias do plugin, independentes das do Noctalia: ficam em
-- pluginDataDir()/config.json e são editadas na tela de Configurações do
-- próprio plugin (engrenagem). Assim o plugin funciona igual em qualquer
-- máquina, sem nada no config.toml de quem usa.
--
-- Todas as entradas (painéis, serviço, cartão, barra) leem a mesma fonte;
-- "config_rev" em noctalia.state avisa quando alguém salvou.

local M = {}

M.PADROES = {
  notes_dir = "$XDG_DOCUMENTS_DIR/Notes",
  extension = "md",
  abrir_em = "ultima",
  densidade = "confortavel",
  linhas_previa = 2,
  estilo_cor = "ambos",
  animacoes = true,
  velocidade_animacao = "normal",
  mostrar_atalhos = true,
  ordem_notas = "recentes",
  abrir_em_previa = false,
  concluidas_em_hoje = true,
  som_concluir = false,
  lembretes = true,
  lembrete_antecedencia = 0,
  resumo_matinal = true,
  apagar_vazias = true,
  confirmar_exclusao = true,
  limpar_arquivo_dias = 0,
  jira_url = "",
  jira_email = "",
  jira_auth = "auto",
  jira_max = 30,
  jira_quadro = "", -- número do quadro (ou o link dele) para a "Minha sprint"
  jira_horas_padrao = 8,
  jira_cronometro = false,
  jira_arredondar = "5",
  jira_filtros = {}, -- nome -> JQL (filtros extras do Jira; só no config.json)
}

-- Telas de configuração: grupos com os campos (tipo: bool, select, int, num, texto, pasta, chave)
M.GRUPOS = {
  {
    id = "aparencia", titulo = "Aparência", glyph = "palette",
    itens = {
      { chave = "abrir_em", tipo = "select", rotulo = "Abrir a lateral em", opcoes = { { "ultima", "Última aba" }, { "notas", "Notas" }, { "tarefas", "Tarefas" } } },
      { chave = "densidade", tipo = "select", rotulo = "Densidade da lista", opcoes = { { "confortavel", "Confortável" }, { "compacta", "Compacta" } } },
      { chave = "linhas_previa", tipo = "int", rotulo = "Linhas de prévia", descricao = "Linhas do texto embaixo do título (0 esconde)", min = 0, max = 4 },
      { chave = "estilo_cor", tipo = "select", rotulo = "Cor das notas", opcoes = { { "ambos", "Faixa e fundo" }, { "barra", "Só faixa" }, { "fundo", "Só fundo" } } },
      { chave = "animacoes", tipo = "bool", rotulo = "Animações" },
      { chave = "velocidade_animacao", tipo = "select", rotulo = "Velocidade das animações", opcoes = { { "rapida", "Rápida" }, { "normal", "Normal" }, { "suave", "Suave" } }, se = "animacoes" },
      { chave = "mostrar_atalhos", tipo = "bool", rotulo = "Atalhos no rodapé" },
    },
  },
  {
    id = "notas", titulo = "Notas", glyph = "notes",
    itens = {
      { chave = "notes_dir", tipo = "pasta", rotulo = "Pasta das notas", descricao = "Notas (.md), tarefas e arquivo ficam aqui" },
      { chave = "ordem_notas", tipo = "select", rotulo = "Ordem padrão", opcoes = { { "recentes", "Recentes" }, { "nome", "Nome" }, { "criacao", "Criação" } } },
      { chave = "abrir_em_previa", tipo = "bool", rotulo = "Abrir notas já formatadas", descricao = "Mostra o markdown formatado ao abrir; Ctrl+E edita" },
      { chave = "apagar_vazias", tipo = "bool", rotulo = "Apagar direto notas vazias", descricao = "Sem texto não vão para o Arquivo (dá para desfazer)" },
      { chave = "confirmar_exclusao", tipo = "bool", rotulo = "Confirmar antes de apagar para sempre" },
      { chave = "limpar_arquivo_dias", tipo = "int", rotulo = "Limpar o Arquivo após (dias)", descricao = "0 = nunca", min = 0, max = 365 },
    },
  },
  {
    id = "tarefas", titulo = "Tarefas e lembretes", glyph = "bell",
    itens = {
      { chave = "concluidas_em_hoje", tipo = "bool", rotulo = "Mostrar concluídas em Hoje" },
      { chave = "som_concluir", tipo = "bool", rotulo = "Som ao concluir" },
      { chave = "lembretes", tipo = "bool", rotulo = "Notificações de lembrete", descricao = "Avisa na hora de cada lembrete das tarefas" },
      { chave = "lembrete_antecedencia", tipo = "int", rotulo = "Avisar com antecedência (min)", min = 0, max = 240, se = "lembretes" },
      { chave = "resumo_matinal", tipo = "bool", rotulo = "Resumo às 8h", descricao = "Uma notificação com as tarefas do dia", se = "lembretes" },
    },
  },
  {
    id = "jira", titulo = "Jira", glyph = "hexagon-letter-j",
    itens = {
      { chave = "jira_url", tipo = "texto", rotulo = "Endereço", descricao = "Ex.: https://suaempresa.atlassian.net", dica = "https://…atlassian.net" },
      { chave = "jira_email", tipo = "texto", rotulo = "E-mail da conta", descricao = "Da conta Atlassian (Jira Cloud)" },
      { chave = "jira_token", tipo = "chave", rotulo = "Chave (API token)", descricao = "Fica no chaveiro do sistema, nunca em arquivo. Gere em id.atlassian.com → Segurança." },
      { chave = "jira_horas_padrao", tipo = "num", rotulo = "Horas por dia (padrão)", descricao = "Meta de seg a sex; ajuste por dia na planilha (⚙)", min = 0, max = 24 },
      { chave = "jira_quadro", tipo = "texto", rotulo = "Quadro da \"Minha sprint\"", descricao = "Cole o link do quadro no Jira (…/boards/123) ou só o número. Vazio = sprints abertas em que você participa", dica = "https://…/boards/123" },
      { chave = "jira_cronometro", tipo = "bool", rotulo = "Cronômetro nos tickets" },
      { chave = "jira_arredondar", tipo = "select", rotulo = "Arredondar o cronômetro", opcoes = { { "1", "1 min" }, { "5", "5 min" }, { "15", "15 min" }, { "30", "30 min" } }, se = "jira_cronometro" },
      { chave = "jira_max", tipo = "int", rotulo = "Tickets por filtro", min = 5, max = 100 },
      { chave = "jira_auth", tipo = "select", rotulo = "Autenticação", opcoes = { { "auto", "Automática" }, { "basic", "E-mail + chave" }, { "bearer", "Bearer (Server)" } } },
    },
  },
}

local valores = nil
local revLida = -1
local lidoEm = 0 -- o app de janela também grava o config.json: relê a cada 5 s

local function caminho()
  local dir = noctalia.pluginDataDir()
  return dir and (dir .. "/config.json") or nil
end

function M.carregar()
  valores = {}
  local p = caminho()
  local bruto = p and noctalia.readFile(p)
  if bruto and bruto ~= "" then
    local ok, d = pcall(noctalia.json.decode, bruto)
    if ok and type(d) == "table" then
      valores = d
    end
  end
  local rev = noctalia.state.get("config_rev")
  revLida = type(rev) == "number" and rev or 0
  lidoEm = os.time()
end

function M.get(chave)
  local rev = noctalia.state.get("config_rev")
  if valores == nil or (type(rev) == "number" and rev ~= revLida) or os.time() - lidoEm >= 5 then
    M.carregar()
  end
  local v = valores[chave]
  if v == nil then
    v = M.PADROES[chave]
  end
  return v
end

function M.tem(chave)
  return M.PADROES[chave] ~= nil
end

function M.set(chave, valor)
  M.carregar()
  valores[chave] = valor
  local p = caminho()
  if p then
    noctalia.writeFile(p, noctalia.json.encode(valores))
  end
  local rev = noctalia.state.get("config_rev")
  rev = (type(rev) == "number" and rev or 0) + 1
  noctalia.state.set("config_rev", rev)
  revLida = rev
end

return M
