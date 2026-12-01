--!nonstrict
-- Peças visuais compartilhadas pela lateral, pelo detalhe e pela janela grande.
--
-- O Noctalia só aplica uma propriedade quando ela vem no nó e nunca a limpa:
-- por isso todo nó que muda de aparência recebe sempre as mesmas propriedades
-- (um "transparente" explícito em vez de omitir) e uma `key` estável.

local tema = require("./tema.luau")
local datas = require("./datas.luau")
local anim = require("./anim.luau")
local store = require("./store.luau")

local M = {}

M.TRANSPARENTE = "#00000000"

local function texto(props)
  return ui.label(props)
end

local maiusculasAcentos = {
  ["á"] = "Á", ["à"] = "À", ["â"] = "Â", ["ã"] = "Ã", ["é"] = "É", ["ê"] = "Ê",
  ["í"] = "Í", ["ó"] = "Ó", ["ô"] = "Ô", ["õ"] = "Õ", ["ú"] = "Ú", ["ç"] = "Ç",
}

-- string.upper não conhece acentos
function M.maiusculas(s)
  s = s:upper()
  for de, para in pairs(maiusculasAcentos) do
    s = s:gsub(de, para)
  end
  return s
end

-- Botão só com ícone
function M.icone(key, glyph, onClick, tooltip, variante, opcoes)
  opcoes = opcoes or {}
  return ui.button({
    key = key,
    glyph = glyph,
    variant = variante or "ghost",
    controlSize = opcoes.tamanho or "sm",
    tooltip = tooltip,
    enabled = opcoes.habilitado ~= false,
    opacity = opcoes.opacidade or 1,
    onClick = onClick,
    onRightClick = opcoes.menu, -- menu de contexto (ver menus.luau)
  })
end

-- Pílula com ícone/texto; `cor` é um hex ou papel do tema
function M.chip(key, opcoes)
  local cor = opcoes.cor
  local ativo = opcoes.ativo
  local filhos = {}
  if opcoes.glyph then
    table.insert(filhos, ui.glyph({ key = key .. "-g", name = opcoes.glyph, size = opcoes.tamanhoIcone or 13, color = cor or "on_surface_variant" }))
  end
  if opcoes.texto then
    table.insert(filhos, texto({
      key = key .. "-t",
      text = opcoes.texto,
      fontSize = 12,
      fontWeight = ativo and "semibold" or "normal",
      color = ativo and "on_surface" or "on_surface_variant",
    }))
  end
  local hexCor = cor and cor:sub(1, 1) == "#" and cor or nil
  local fundo, borda
  if ativo then
    fundo = hexCor and tema.alfa(hexCor, 0.2) or "primary/0.2"
    borda = hexCor and tema.alfa(hexCor, 0.6) or "primary/0.6"
  else
    fundo = "on_surface/0.05"
    borda = "outline/0.18"
  end
  return ui.row({
    key = key,
    gap = 5,
    align = "center",
    paddingH = opcoes.texto and 10 or 7,
    paddingV = 5,
    radius = 4,
    fill = fundo,
    border = borda,
    borderWidth = 1,
    tooltip = opcoes.tooltip,
    opacity = opcoes.opacidade or 1,
    onClick = opcoes.onClick,
  }, filhos)
end

-- Abas segmentadas: { { id, texto, glyph, contagem } }
function M.segmentado(key, opcoes, atual, onEscolher)
  local filhos = {}
  for _, o in ipairs(opcoes) do
    local ativo = o.id == atual
    local a = anim.valor(key .. ":" .. o.id, ativo and 1 or 0)
    local conteudo = {}
    if o.glyph then
      table.insert(conteudo, ui.glyph({ key = key .. o.id .. "-g", name = o.glyph, size = 14, color = ativo and "on_primary" or "on_surface_variant" }))
    end
    table.insert(conteudo, texto({
      key = key .. o.id .. "-t",
      text = o.texto,
      fontSize = 13,
      fontWeight = ativo and "semibold" or "medium",
      color = ativo and "on_primary" or "on_surface_variant",
    }))
    if o.contagem and o.contagem > 0 then
      table.insert(conteudo, ui.row({
        key = key .. o.id .. "-n",
        paddingH = 6,
        paddingV = 1,
        radius = 4,
        fill = ativo and "on_primary/0.22" or "on_surface/0.08",
      }, {
        texto({ key = key .. o.id .. "-nt", text = tostring(o.contagem), fontSize = 10, fontWeight = "semibold", color = ativo and "on_primary" or "on_surface_variant" }),
      }))
    end
    table.insert(filhos, ui.row({
      key = key .. "-" .. o.id,
      flexGrow = 1,
      gap = 6,
      align = "center",
      justify = "center",
      paddingV = 8,
      radius = 5,
      fill = string.format("primary/%.3f", 0.95 * a),
      onClick = function()
        onEscolher(o.id)
      end,
    }, conteudo))
  end
  return ui.row({ key = key, gap = 4, padding = 4, radius = 6, fill = "on_surface/0.05" }, filhos)
end

function M.animarSegmento(key, opcoes, atual)
  for _, o in ipairs(opcoes) do
    anim.para(key .. ":" .. o.id, o.id == atual and 1 or 0, 180)
  end
end

-- Campo de texto sem moldura dentro de uma cápsula
function M.campo(key, opcoes)
  local filhos = {
    ui.glyph({ key = key .. "-g", name = opcoes.glyph or "search", size = 16, color = opcoes.corIcone or "on_surface_variant" }),
    ui.input({
      key = key .. "-in-" .. (opcoes.rev or 0),
      value = opcoes.valor or "",
      placeholder = opcoes.placeholder,
      fontSize = 14,
      frameVisible = false,
      focus = opcoes.foco,
      flexGrow = 1,
      onChange = opcoes.onChange,
      onSubmit = opcoes.onSubmit,
    }),
  }
  if opcoes.valor and opcoes.valor ~= "" and opcoes.onLimpar then
    table.insert(filhos, M.icone(key .. "-x", "x", opcoes.onLimpar, "Limpar"))
  end
  return ui.row({
    key = key,
    gap = 8,
    align = "center",
    paddingH = 14,
    height = 46,
    radius = 6,
    fill = "on_surface/0.06",
    border = opcoes.destaque and "primary/0.5" or "outline/0.2",
    borderWidth = 1,
  }, filhos)
end

function M.secao(key, titulo, cor, direita)
  local filhos = {
    texto({ key = key .. "-t", text = titulo, fontSize = 11, fontWeight = "semibold", color = cor or "on_surface_variant", flexGrow = 1 }),
  }
  if direita then
    table.insert(filhos, direita)
  end
  return ui.row({ key = key, align = "center", paddingH = 4, gap = 6 }, filhos)
end

-- Bolinha de seleção de cor; `id` nil = sem cor
function M.bolinhaCor(key, id, ativo, onClick, tamanho)
  tamanho = tamanho or 22
  local hex = tema.hex(id)
  local filhos = {}
  if hex == nil then
    table.insert(filhos, ui.glyph({ key = key .. "-g", name = "x", size = math.floor(tamanho * 0.55), color = "on_surface_variant" }))
  elseif ativo then
    table.insert(filhos, ui.glyph({ key = key .. "-g", name = "check", size = math.floor(tamanho * 0.6), color = "#1a1a1a" }))
  end
  local cor = tema.cor(id)
  return ui.column({
    key = key,
    width = tamanho,
    height = tamanho,
    radius = math.min(4, tamanho / 2),
    align = "center",
    justify = "center",
    fill = hex or "on_surface/0.06",
    border = ativo and "on_surface" or (hex and tema.alfa(hex, 0.0) or "outline/0.35"),
    borderWidth = ativo and 2 or 1,
    tooltip = cor and store.rotulo(id) or "Sem cor",
    onClick = onClick,
  }, filhos)
end

-- Amostra de cor para filtro: sólida; cores sem nenhum item ficam apagadas
function M.amostraFiltro(key, id, ativo, usada, onClick, tamanho)
  tamanho = tamanho or 20
  local cor = tema.cor(id)
  return ui.column({
    key = key,
    width = tamanho,
    height = tamanho,
    radius = math.min(4, tamanho / 2),
    align = "center",
    justify = "center",
    fill = cor.hex,
    border = ativo and "on_surface" or tema.alfa(cor.hex, 0),
    borderWidth = 2,
    opacity = (usada or ativo) and 1 or 0.5,
    tooltip = store.rotulo(id) .. (usada and "" or " — nenhuma ainda"),
    onClick = onClick,
  }, {
    ui.glyph({ key = key .. "-g", name = "check", size = math.floor(tamanho * 0.6), color = "#15151b", opacity = ativo and 1 or 0 }),
  })
end

-- Chip de cor com nome ("● Trabalho"), para cores que ganharam nome
function M.chipCor(key, id, ativo, usada, onClick)
  local hex = tema.hex(id)
  return ui.row({
    key = key,
    gap = 6,
    align = "center",
    paddingH = 10,
    paddingV = 4,
    radius = 4,
    fill = ativo and tema.alfa(hex, 0.24) or tema.alfa(hex, 0.1),
    border = ativo and tema.alfa(hex, 0.75) or tema.alfa(hex, 0.3),
    borderWidth = 1,
    opacity = (usada or ativo) and 1 or 0.55,
    tooltip = usada and nil or "Nenhum item com essa cor ainda",
    onClick = onClick,
  }, {
    ui.box({ key = key .. "-b", width = 10, height = 10, radius = 3, fill = hex }),
    texto({ key = key .. "-t", text = store.rotulo(id), fontSize = 12, fontWeight = ativo and "semibold" or "medium", color = "on_surface" }),
  })
end

-- Etiqueta pequena com o nome da cor, para os cartões
function M.etiquetaCor(key, id)
  if id == nil or not store.temRotulo(id) then
    return nil
  end
  local hex = tema.hex(id)
  return ui.row({ key = key, gap = 4, align = "center", paddingH = 6, paddingV = 1, radius = 4, fill = tema.alfa(hex, 0.16) }, {
    ui.box({ key = key .. "-b", width = 6, height = 6, radius = 3, fill = hex }),
    texto({ key = key .. "-t", text = store.rotulo(id), fontSize = 10, fontWeight = "semibold", color = hex }),
  })
end

-- Editor dos nomes das cores (vermelho = "Trabalho"…). Salva a cada letra.
function M.editorRotulos(key, onFechar)
  local linhas = {
    ui.row({ key = key .. "-cab", gap = 8, align = "center" }, {
      ui.glyph({ key = key .. "-cab-g", name = "tags", size = 16, color = "primary" }),
      texto({ key = key .. "-cab-t", text = "Nomes das cores", fontSize = 14, fontWeight = "semibold", flexGrow = 1 }),
      M.icone(key .. "-fechar", "check", onFechar, "Pronto", "primary"),
    }),
    texto({ key = key .. "-dica", text = "Dê nomes às cores para usá-las como etiquetas (ex.: vermelho = Trabalho). Ao criar tarefas, “#trabalho” já aplica a cor.", fontSize = 11, color = "on_surface_variant", maxLines = 3 }),
  }
  for _, c in ipairs(tema.cores) do
    table.insert(linhas, ui.row({ key = key .. "-" .. c.id, gap = 10, align = "center" }, {
      ui.box({ key = key .. "-" .. c.id .. "-b", width = 18, height = 18, radius = 4, fill = c.hex }),
      ui.input({
        key = key .. "-" .. c.id .. "-in",
        value = store.temRotulo(c.id) and store.rotulo(c.id) or "",
        placeholder = c.nome,
        controlSize = "sm",
        flexGrow = 1,
        onChange = function(v)
          store.definirRotulo(c.id, v)
        end,
      }),
    }))
  end
  return ui.column({ key = key, gap = 8, padding = 12, radius = 6, fill = "on_surface/0.045", border = "primary/0.35", borderWidth = 1 }, linhas)
end

function M.seletorCores(key, atual, onEscolher, tamanho)
  local filhos = { M.bolinhaCor(key .. "-nenhuma", nil, atual == nil, function()
    onEscolher(nil)
  end, tamanho) }
  for _, cor in ipairs(tema.cores) do
    table.insert(filhos, M.bolinhaCor(key .. "-" .. cor.id, cor.id, atual == cor.id, function()
      onEscolher(cor.id)
    end, tamanho))
  end
  return ui.row({ key = key, gap = 8, align = "center" }, filhos)
end

-- "Dropdown" de cor embaixo de um cartão (o menu nativo do botão direito só
-- tem texto, sem cor nem submenu): as bolinhas de verdade, com o nome no hover
function M.gavetaCor(chave, atual, aplicar, fechar)
  local k = "gc-" .. chave
  return ui.row({ key = k, gap = 10, align = "center", paddingH = 14, paddingV = 10, radius = 6, fill = "on_surface/0.05", border = "outline/0.2", borderWidth = 1 }, {
    ui.glyph({ key = k .. "-g", name = "palette", size = 15, color = "on_surface_variant" }),
    M.seletorCores(k .. "-s", atual, aplicar, 22),
    ui.spacer({ key = k .. "-sp", flexGrow = 1 }),
    M.icone(k .. "-x", "x", fechar, "Fechar"),
  })
end

-- Checkbox redondo de tarefa, com a cor da prioridade
function M.checkbox(key, prioridade, feita, onClick, tamanho)
  tamanho = tamanho or 22
  local hex = tema.prioridades[prioridade or 4].hex
  local p = anim.valor("chk:" .. key, feita and 1 or 0)
  local base = hex or "#a0a7b4"
  return ui.column({
    key = "chk-" .. key,
    width = tamanho,
    height = tamanho,
    radius = math.min(4, tamanho / 2),
    align = "center",
    justify = "center",
    fill = tema.alfa(base, (hex and 0.14 or 0.06) + 0.86 * p),
    border = tema.alfa(base, hex and 1 or 0.7),
    borderWidth = 2,
    tooltip = feita and "Reabrir" or "Concluir",
    onClick = onClick,
  }, {
    ui.glyph({ key = "chk-g-" .. key, name = "check", size = math.floor(tamanho * 0.6), color = "#15151b", opacity = p }),
  })
end

-- Linha "📅 Hoje · 15:00" colorida pelo tipo de prazo
function M.prazo(key, data, hora)
  if data == nil then
    return nil
  end
  local tipo = datas.tipoPrazo(data, hora)
  local cor = tema.prazo[tipo] or "on_surface_variant"
  return ui.row({ key = key, gap = 4, align = "center" }, {
    ui.glyph({ key = key .. "-g", name = tipo == "atrasada" and "alarm" or "calendar-event", size = 12, color = cor }),
    texto({ key = key .. "-t", text = datas.rotulo(data, hora), fontSize = 11, fontWeight = "medium", color = cor }),
  })
end

-- Estado vazio ilustrado
function M.vazio(key, glyph, titulo, sub, acao)
  local filhos = {
    ui.column({ key = key .. "-c", width = 72, height = 72, radius = 10, align = "center", justify = "center", fill = "primary/0.12" }, {
      ui.glyph({ key = key .. "-g", name = glyph, size = 32, color = "primary" }),
    }),
    texto({ key = key .. "-t", text = titulo, fontSize = 15, fontWeight = "semibold", textAlign = "center" }),
  }
  if sub then
    table.insert(filhos, texto({ key = key .. "-s", text = sub, fontSize = 12, color = "on_surface_variant", textAlign = "center", maxLines = 3 }))
  end
  if acao then
    table.insert(filhos, ui.button({ key = key .. "-b", text = acao.texto, glyph = acao.glyph, variant = "primary", controlSize = "sm", onClick = acao.onClick }))
  end
  return ui.column({ key = key, gap = 10, align = "center", justify = "center", paddingV = 40, flexGrow = 1 }, filhos)
end

-- Aviso flutuante "Nota arquivada · Desfazer", com a barra de tempo
function M.aviso(key, aviso)
  if aviso == nil then
    return nil
  end
  local a = anim.valor("aviso", 1)
  local filhos = {
    ui.glyph({ key = key .. "-g", name = aviso.glyph or "check", size = 16, color = "primary" }),
    texto({ key = key .. "-t", text = aviso.texto, fontSize = 13, flexGrow = 1, maxLines = 1 }),
  }
  if aviso.desfazer then
    table.insert(filhos, ui.button({ key = key .. "-d", text = "Desfazer", glyph = "arrow-back-up", variant = "ghost", controlSize = "sm", onClick = aviso.onDesfazer }))
  end
  return ui.column({ key = key, gap = 0, radius = 6, fill = "surface_variant", border = "primary/0.35", borderWidth = 1, opacity = a }, {
    ui.row({ key = key .. "-r", gap = 10, align = "center", paddingH = 14, paddingV = 6 }, filhos),
    ui.progress({ key = key .. "-p", progress = aviso.restante or 1, height = 3, radius = 2, fill = "primary/0.7", track = M.TRANSPARENTE }),
  })
end

-- Dica de atalhos no rodapé: { { "Enter", "abrir" }, … }
function M.atalhos(key, itens)
  local filhos = {}
  for i, it in ipairs(itens) do
    table.insert(filhos, ui.row({ key = key .. i, gap = 4, align = "center" }, {
      ui.row({ key = key .. i .. "-k", paddingH = 5, paddingV = 1, radius = 3, fill = "on_surface/0.08" }, {
        texto({ key = key .. i .. "-kt", text = it[1], fontSize = 10, fontWeight = "semibold", color = "on_surface_variant" }),
      }),
      texto({ key = key .. i .. "-t", text = it[2], fontSize = 10, color = "on_surface_variant" }),
    }))
  end
  return ui.row({ key = key, gap = 10, align = "center", justify = "center" }, filhos)
end

-- ── cartões ───────────────────────────────────────────────────

-- Camada invisível por cima de um cartão: o Noctalia só entrega clique direito
-- a botões, então um botão transparente do tamanho do cartão (sobreposto com
-- espaçamento negativo) recebe o clique, o direito (menu) e o hover. As faixas
-- `esquerda`/`direita` ficam descobertas para os controles de baixo (checkbox,
-- botões da gaveta) continuarem clicáveis.
function M.sobreposto(key, cartao, altura, o)
  local camada = {}
  if (o.esquerda or 0) > 0 then
    table.insert(camada, ui.box({ key = key .. "-e", width = o.esquerda, fill = M.TRANSPARENTE }))
  end
  table.insert(camada, ui.button({
    key = key .. "-b",
    text = " ",
    variant = "ghost",
    flexGrow = 1,
    height = altura,
    opacity = 0.01,
    onClick = o.onClick,
    onRightClick = o.onRightClick,
    onHover = o.onHover,
  }))
  table.insert(camada, ui.box({ key = key .. "-d", width = math.max(0, o.direita or 0), fill = M.TRANSPARENTE }))
  return ui.column({ key = key, gap = -altura }, {
    cartao,
    ui.row({ key = key .. "-camada", height = altura, gap = 0 }, camada),
  })
end

M.ALTURA_NOTA_DIA = 34

-- Altura da linha de tarefa: 1 linha de título + descrição e linha de detalhes, se houver
function M.alturaTarefa(t, o)
  local m = tema.medidas(o.densidade)
  local h = 22 -- título (ou o checkbox, que é mais alto)
  local desc = t.descricao and t.descricao ~= "" and store.previa(t.descricao) or ""
  if desc ~= "" and (o.linhas or 2) > 0 then
    h += 3 + 16
  end
  local temMeta = (store.dataEfetiva(t) and not t.feita) or (t.feita and t.feitaEm) or t.cor or t.repetir or (#store.horarios(t) > 1 and not t.feita)
  if temMeta then
    h += 3 + 16
  end
  return h + 2 * (m.padCartao - 2) + 2
end

function M.alturaArquivo(linhas)
  return 20 + 18 + 2 + 16 * (linhas or 1) + 2 + 15 + 2
end

-- Faixa à direita que a camada deixa descoberta: a gaveta de ações (conforme
-- abre) mais o padding e a borda do cartão
function M.livreGaveta(nAcoes, realce, pad, largura)
  largura = largura or (nAcoes * M.LARGURA_ICONE + (nAcoes - 1) * 2)
  return math.floor((largura + 8) * realce + 0.5) + pad + 1
end

-- Faixa à esquerda de uma linha de tarefa: o checkbox continua clicável
function M.livreCheckbox(densidade)
  return tema.medidas(densidade).padCartaoH - 2 + 1 + 22 + 4
end

-- Altura fixa do cartão de nota (a camada de clique precisa saber o tamanho)
function M.alturaCartaoNota(densidade, linhas)
  local m = tema.medidas(densidade)
  local h = 2 * m.padCartao + 20
  if (linhas or 2) > 0 then
    h += 3 + 17 * linhas
  end
  return h
end

-- Gaveta de botões: entra no cartão abrindo a própria largura (0 → cheia) e
-- empurra o texto, em vez de reservar o espaço o tempo todo. `p` vai de 0 a 1
-- (a animação de seleção); `largura` = largura dos botões, se não forem só ícones.
M.LARGURA_ICONE = 32
function M.gaveta(key, acoes, p, largura)
  largura = largura or (#acoes * M.LARGURA_ICONE + (#acoes - 1) * 2)
  local w = math.floor((largura + 8) * p + 0.5)
  return ui.row({
    key = key,
    gap = 2,
    align = "center",
    justify = "end",
    width = w,
    opacity = p * p,
    visible = w > 0,
  }, acoes)
end


-- Cartão de nota. `o`: { escolhido, entrada (0..1), estilo, linhas, compacta, onClick, onHover, acoes }
function M.cartaoNota(nota, o)
  local m = tema.medidas(o.densidade)
  local hex = tema.hex(nota.cor)
  local realce = anim.valor("sel:n:" .. nota.arquivo, o.escolhido and 1 or 0)
  local estilo = o.estilo or "ambos"
  local filhos = {}
  if estilo ~= "fundo" then
    table.insert(filhos, ui.box({ key = "barra-" .. nota.arquivo, width = 4, radius = 2, fill = hex or M.TRANSPARENTE }))
  end
  local tituloLinha = {}
  if nota.fixada then
    table.insert(tituloLinha, ui.glyph({ key = "fix-" .. nota.arquivo, name = "pinned", size = 13, color = hex or "primary" }))
  end
  table.insert(tituloLinha, texto({ key = "tit-" .. nota.arquivo, text = nota.titulo, fontSize = m.titulo, fontWeight = "semibold", maxLines = 1, flexGrow = 1 }))
  local etiqueta = M.etiquetaCor("etq-" .. nota.arquivo, nota.cor)
  if etiqueta then
    table.insert(tituloLinha, etiqueta)
  end
  table.insert(tituloLinha, texto({ key = "quando-" .. nota.arquivo, text = datas.relativo(nota.mtime), fontSize = m.meta, color = "on_surface_variant" }))
  local corpo = { ui.row({ key = "tl-" .. nota.arquivo, gap = 6, align = "center" }, tituloLinha) }
  local linhas = o.linhas or 2
  if linhas > 0 then
    local sub = nota.subtitulo ~= "" and nota.subtitulo or "Sem texto"
    table.insert(corpo, texto({
      key = "sub-" .. nota.arquivo,
      text = sub,
      fontSize = m.sub,
      color = nota.subtitulo ~= "" and "on_surface_variant" or "on_surface_variant/0.55",
      maxLines = linhas,
    }))
  end
  local miolo = { ui.column({ key = "corpo-" .. nota.arquivo, gap = 3, flexGrow = 1 }, corpo) }
  if o.acoes then
    table.insert(miolo, M.gaveta("acoes-" .. nota.arquivo, o.acoes, realce, o.larguraAcoes))
  end
  table.insert(filhos, ui.row({ key = "miolo-" .. nota.arquivo, gap = 0, align = "center", flexGrow = 1 }, miolo))
  return ui.row({
    key = "nota-" .. nota.arquivo,
    gap = 12,
    align = "stretch",
    height = o.altura,
    paddingV = m.padCartao,
    paddingH = m.padCartaoH,
    radius = m.raio,
    fill = tema.fundoCartao(hex, estilo, false, realce),
    border = o.escolhido and "primary/0.55" or tema.bordaCartao(hex, estilo, false),
    borderWidth = 1,
    opacity = o.entrada or 1,
    onClick = o.onClick,
    onHover = o.onHover,
  }, filhos)
end

-- Linha compacta de nota, para a visão "por dia" ("• Título — começo do texto   14:32")
function M.linhaNotaDia(nota, o)
  local k = nota.arquivo
  local hex = tema.hex(nota.cor)
  local realce = anim.valor("sel:n:" .. k, o.escolhido and 1 or 0)
  local filhos = {
    ui.box({ key = "nd-p-" .. k, width = 8, height = 8, radius = 4, fill = hex or "on_surface_variant/0.55" }),
    texto({ key = "nd-t-" .. k, text = nota.titulo, fontSize = 13, fontWeight = "medium", maxLines = 1, maxWidth = (o.linhas or 2) > 0 and 190 or nil }),
  }
  if (o.linhas or 2) > 0 and nota.subtitulo ~= "" then
    table.insert(filhos, texto({ key = "nd-s-" .. k, text = nota.subtitulo, fontSize = 12, color = "on_surface_variant", maxLines = 1, flexGrow = 1 }))
  else
    table.insert(filhos, ui.spacer({ key = "nd-e-" .. k, flexGrow = 1 }))
  end
  local etiqueta = M.etiquetaCor("nd-etq-" .. k, nota.cor)
  if etiqueta then
    table.insert(filhos, etiqueta)
  end
  table.insert(filhos, texto({ key = "nd-h-" .. k, text = os.date("%H:%M", o.quando or nota.mtime), fontSize = 11, color = "on_surface_variant" }))
  if o.acoes then
    table.insert(filhos, M.gaveta("nd-a-" .. k, o.acoes, realce))
  end
  return ui.row({
    key = "notad-" .. k,
    gap = 10,
    align = "center",
    height = M.ALTURA_NOTA_DIA,
    paddingV = 7,
    paddingH = 12,
    radius = 5,
    fill = o.escolhido and "primary/0.14" or string.format("on_surface/%.3f", 0.045 * realce),
    border = o.escolhido and "primary/0.45" or M.TRANSPARENTE,
    borderWidth = 1,
    opacity = o.entrada or 1,
    onClick = o.onClick,
    onHover = o.onHover,
  }, filhos)
end

-- Linha de tarefa
function M.linhaTarefa(t, o)
  local m = tema.medidas(o.densidade)
  local hex = tema.hex(t.cor)
  local realce = anim.valor("sel:t:" .. t.id, o.escolhido and 1 or 0)
  local feita = t.feita or o.concluindo
  local corpo = {
    texto({ key = "tt-" .. t.id, text = t.titulo, fontSize = m.titulo, fontWeight = "medium", maxLines = 1, opacity = feita and 0.55 or 1 }),
  }
  local desc = t.descricao and t.descricao ~= "" and store.previa(t.descricao) or nil
  if desc == "" then
    desc = nil
  end
  if desc and (o.linhas or 2) > 0 then
    table.insert(corpo, texto({ key = "td-" .. t.id, text = desc, fontSize = m.sub, color = "on_surface_variant", maxLines = 1, opacity = feita and 0.55 or 1 }))
  end
  local meta = {}
  local prazo = M.prazo("tp-" .. t.id, store.dataEfetiva(t), t.hora)
  if prazo and not t.feita then
    table.insert(meta, prazo)
  end
  local horarios = store.horarios(t)
  if #horarios > 1 and not t.feita then
    table.insert(meta, ui.row({ key = "tl-" .. t.id, gap = 4, align = "center" }, {
      ui.glyph({ key = "tl-g-" .. t.id, name = "bell", size = 12, color = "#5aa6ff" }),
      texto({ key = "tl-t-" .. t.id, text = table.concat(horarios, " · "), fontSize = m.meta, color = "#5aa6ff" }),
    }))
  end
  if t.repetir then
    table.insert(meta, ui.row({ key = "tr-" .. t.id, gap = 4, align = "center" }, {
      ui.glyph({ key = "tr-g-" .. t.id, name = "repeat", size = 12, color = "#b18cff" }),
      texto({ key = "tr-t-" .. t.id, text = store.nomeRepeticao(t.repetir), fontSize = m.meta, color = "#b18cff" }),
    }))
  end
  if t.feita and t.feitaEm then
    table.insert(meta, texto({ key = "tf-" .. t.id, text = "Concluída " .. datas.relativo(t.feitaEm), fontSize = m.meta, color = "on_surface_variant" }))
  end
  if hex then
    table.insert(meta, ui.row({ key = "tc-" .. t.id, gap = 4, align = "center" }, {
      ui.box({ key = "tcb-" .. t.id, width = 8, height = 8, radius = 4, fill = hex }),
      texto({ key = "tct-" .. t.id, text = store.rotulo(t.cor), fontSize = m.meta, color = "on_surface_variant" }),
    }))
  end
  if #meta > 0 then
    table.insert(corpo, ui.row({ key = "tm-" .. t.id, gap = 12, align = "center" }, meta))
  end
  local filhos = {
    ui.column({ key = "tchk-" .. t.id, paddingV = 1 }, {
      t.evento and ui.column({ key = "tev-" .. t.id, width = 22, height = 22, radius = 4, align = "center", justify = "center", fill = tema.alfa("#5aa6ff", 0.18), tooltip = "Evento", onClick = o.onClick }, {
        ui.glyph({ key = "tev-g-" .. t.id, name = "calendar-event", size = 13, color = "#5aa6ff" }),
      }) or M.checkbox(t.id, t.prioridade, feita, o.onConcluir),
    }),
    ui.row({ key = "tmiolo-" .. t.id, gap = 0, align = "center", flexGrow = 1 }, {
      ui.column({ key = "tcorpo-" .. t.id, gap = 3, flexGrow = 1 }, corpo),
      o.acoes and M.gaveta("tacoes-" .. t.id, o.acoes, realce, o.larguraAcoes) or ui.spacer({ key = "tsp-" .. t.id, width = 0 }),
    }),
  }
  return ui.row({
    key = "tarefa-" .. t.id,
    gap = 12,
    align = "start",
    height = o.altura,
    paddingV = m.padCartao - 2,
    paddingH = m.padCartaoH - 2,
    radius = m.raioPequeno + 2,
    fill = o.escolhido and "primary/0.14" or (hex and tema.alfa(hex, 0.06 + 0.06 * realce) or string.format("on_surface/%.3f", 0.045 * realce)),
    border = o.escolhido and "primary/0.5" or M.TRANSPARENTE,
    borderWidth = 1,
    opacity = (o.entrada or 1) * (o.saida or 1),
    onClick = o.onClick,
    onHover = o.onHover,
  }, filhos)
end

-- Item do Arquivo
function M.itemArquivo(item, o)
  local hex = tema.hex(item.cor)
  local realce = anim.valor("sel:a:" .. item.id, o.escolhido and 1 or 0)
  local filhos = {
    ui.column({ key = "ai-" .. item.id, width = 34, height = 34, radius = 5, align = "center", justify = "center", fill = hex and tema.alfa(hex, 0.18) or "on_surface/0.06" }, {
      ui.glyph({ key = "aig-" .. item.id, name = item.tipo == "nota" and "notes" or "checkbox", size = 17, color = hex or "on_surface_variant" }),
    }),
    ui.row({ key = "amiolo-" .. item.id, gap = 0, align = "center", flexGrow = 1 }, {
    ui.column({ key = "ac-" .. item.id, gap = 2, flexGrow = 1 }, {
      texto({ key = "at-" .. item.id, text = item.titulo or "Sem título", fontSize = 14, fontWeight = "semibold", maxLines = 1 }),
      texto({ key = "as-" .. item.id, text = (item.subtitulo ~= nil and item.subtitulo ~= "") and item.subtitulo or "Sem texto", fontSize = 12, color = "on_surface_variant", maxLines = o.linhas or 1 }),
      texto({ key = "aq-" .. item.id, text = (item.tipo == "nota" and "Nota" or "Tarefa") .. " · arquivada " .. datas.relativo(item.em), fontSize = 11, color = "on_surface_variant/0.8" }),
    }),
    o.acoes and M.gaveta("aa-" .. item.id, o.acoes, realce, o.larguraAcoes) or ui.spacer({ key = "asp-" .. item.id, width = 0 }),
    }),
  }
  return ui.row({
    key = "arq-" .. item.id,
    gap = 12,
    align = "center",
    height = o.altura,
    paddingV = 10,
    paddingH = 12,
    radius = 6,
    fill = string.format("on_surface/%.3f", 0.035 + 0.05 * realce),
    border = o.escolhido and "primary/0.5" or "outline/0.18",
    borderWidth = 1,
    opacity = o.entrada or 1,
    onClick = o.onClick,
    onHover = o.onHover,
  }, filhos)
end

return M
