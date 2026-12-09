#!/usr/bin/env python3
"""Exporta uma nota (.md) como Markdown, texto puro ou PDF.

  python3 exportar.py --formato md|txt|pdf --entrada nota.md --titulo "Título" --saida destino

PDF: o Markdown vira HTML (com o python3-markdown, se estiver instalado; senão
com o conversor daqui) e o Chrome/Chromium imprime, sem cabeçalho nem rodapé do
navegador, num perfil temporário (não mexe no navegador aberto). As imagens
locais (anexos/…) vão embutidas no HTML, então o caminho relativo não importa.

Opções do PDF (todas opcionais; sem elas vale o que ficou salvo em "pdf" no
config.json do plugin — a janela de exportação do app grava lá):

  --tema       claro | escuro | sepia | classico | moderno | nordico
  --destaque   auto (cor da nota) | vermelho | azul | … | #rrggbb
  --papel      A4 | Letter | Legal | A5        --orientacao retrato | paisagem
  --margens    estreita | normal | larga       --fonte pequena | normal | grande
  --imagens    inteira | media | pequena
  --capa / --sem-capa            página de capa com título, data e contagem
  --sumario / --sem-sumario      sumário (quando a nota tem seções)
  --numeros / --sem-numeros      "3 / 12" no rodapé
  --cabecalho / --sem-cabecalho  título e data no alto das páginas
  --info / --sem-info            data e palavras abaixo do título
  --legendas / --sem-legendas    "Figura N" abaixo das imagens
  --quebrar / --sem-quebrar      cada seção (##) começa numa página nova

  --formato previa --saida /pasta/prefixo   gera PNGs das primeiras páginas
  (--paginas-previa N, padrão 2) e imprime o caminho de cada um.
  --listar-temas                            JSON com temas e opções (para a UI)
"""

from __future__ import annotations

import argparse
import base64
import datetime as dt
import html
import json
import mimetypes
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unicodedata

NAVEGADORES = ("google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge")

ESTADO = Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state")
CONFIG = ESTADO / "noctalia/plugins/data/pedro/notas-rapidas/config.json"

CORES = {
    "vermelho": "#e5484d", "laranja": "#f08c2e", "amarelo": "#d9a514", "verde": "#30a46c",
    "azul": "#2f7ae5", "roxo": "#8e4ec6", "rosa": "#d6409f", "cinza": "#6f7785",
}

SANS = 'Inter, "Noto Sans", "Segoe UI", sans-serif'
SERIF = '"Noto Serif", "DejaVu Serif", Georgia, serif'
MONO = '"JetBrains Mono", "Noto Sans Mono", monospace'

# Cada tema: cores (fundo, texto, suave, borda, código, destaque) e fontes.
# "extra" é CSS só daquele tema.
TEMAS: dict[str, dict] = {
    "claro": {
        "nome": "Claro", "descricao": "Limpo, fundo branco",
        "fundo": "#ffffff", "texto": "#1f1f23", "suave": "#71717a", "borda": "#e4e4e7",
        "codigo": "#f4f4f5", "destaque": "#2563eb", "corpo": SANS, "titulos": SANS,
    },
    "escuro": {
        "nome": "Escuro", "descricao": "Como o app, para ler na tela",
        "fundo": "#18181b", "texto": "#e4e4e7", "suave": "#a1a1aa", "borda": "#34343a",
        "codigo": "#232328", "destaque": "#7aa8ff", "corpo": SANS, "titulos": SANS,
    },
    "sepia": {
        "nome": "Sépia", "descricao": "Papel envelhecido, serifada",
        "fundo": "#f7f0e3", "texto": "#3b2f22", "suave": "#857259", "borda": "#e3d5bd",
        "codigo": "#efe4cf", "destaque": "#a0522d", "corpo": SERIF, "titulos": SERIF,
    },
    "classico": {
        "nome": "Clássico", "descricao": "Documento formal, serifada",
        "fundo": "#ffffff", "texto": "#111111", "suave": "#5c5c5c", "borda": "#d6d6d6",
        "codigo": "#f3f3f3", "destaque": "#1d3d6e", "corpo": SERIF, "titulos": SERIF,
        "extra": """
          .titulo-doc { text-align: center; border-bottom: none; }
          .titulo-doc h1 { font-weight: 600; letter-spacing: .01em; }
          .titulo-doc .info { justify-content: center; }
          .titulo-doc::after { content: ""; display: block; width: 60px; height: 2px; background: var(--destaque); margin: 14px auto 0; }
          h2 { font-variant: small-caps; letter-spacing: .03em; }
          p { text-align: justify; hyphens: auto; }
        """,
    },
    "moderno": {
        "nome": "Moderno", "descricao": "Títulos marcados pela cor",
        "fundo": "#ffffff", "texto": "#18181b", "suave": "#6b6b76", "borda": "#e7e7ec",
        "codigo": "#f5f5f8", "destaque": "#6d4aff", "corpo": SANS, "titulos": '"Inter Display", ' + SANS,
        "extra": """
          .titulo-doc { border-bottom: none; padding: 18px 22px; border-radius: 14px;
                        background: color-mix(in srgb, var(--destaque) 10%, var(--fundo)); }
          .titulo-doc h1 { color: var(--destaque); }
          h2 { padding-left: 12px; border-left: 4px solid var(--destaque); }
          h3 { color: var(--destaque); }
          figure img { border-radius: 10px; }
        """,
    },
    "nordico": {
        "nome": "Nórdico", "descricao": "Azul-acinzentado, suave",
        "fundo": "#eceff4", "texto": "#2e3440", "suave": "#5f6b7d", "borda": "#d3d9e3",
        "codigo": "#e2e7ef", "destaque": "#5e81ac", "corpo": SANS, "titulos": SANS,
    },
}

PAPEIS = {"A4": "A4", "Letter": "Carta", "Legal": "Ofício", "A5": "A5"}
TAMANHOS = {"A4": (210, 297), "Letter": (216, 279), "Legal": (216, 356), "A5": (148, 210)}  # mm
MARGENS = {"estreita": (12, 12), "normal": (20, 18), "larga": (28, 26)}  # mm: vertical, horizontal
FONTES = {"pequena": "10pt", "normal": "11pt", "grande": "12.5pt"}
IMAGENS = {"inteira": "100%", "media": "75%", "pequena": "50%"}

PADRAO = {
    "tema": "claro", "destaque": "auto", "papel": "A4", "orientacao": "retrato", "margens": "normal",
    "fonte": "normal", "imagens": "inteira", "capa": False, "sumario": True, "numeros": True,
    "cabecalho": False, "info": True, "legendas": False, "quebrar": False,
}
BOOLEANAS = ("capa", "sumario", "numeros", "cabecalho", "info", "legendas", "quebrar")

MESES = ("janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto",
         "setembro", "outubro", "novembro", "dezembro")


def opcoes_salvas() -> dict:
    try:
        dados = json.loads(CONFIG.read_text(encoding="utf-8")).get("pdf")
        return dados if isinstance(dados, dict) else {}
    except (OSError, ValueError, AttributeError):
        return {}


def normalizar(op: dict) -> dict:
    """Junta ao padrão e descarta valores que não existem."""
    o = dict(PADRAO)
    o.update({k: v for k, v in op.items() if k in PADRAO and v is not None})
    validos = {"tema": TEMAS, "papel": PAPEIS, "margens": MARGENS, "fonte": FONTES, "imagens": IMAGENS,
               "orientacao": ("retrato", "paisagem")}
    for chave, opcoes in validos.items():
        if o[chave] not in opcoes:
            o[chave] = PADRAO[chave]
    for chave in BOOLEANAS:
        o[chave] = bool(o[chave])
    return o


def com_titulo(texto: str, titulo: str) -> str:
    """Garante um título no topo (na nota, o título é o nome do arquivo)."""
    primeira = next((l for l in texto.splitlines() if l.strip()), "")
    if titulo and not primeira.lstrip().startswith("#"):
        return f"# {titulo}\n\n{texto.lstrip()}"
    return texto


def separar_titulo(md: str, titulo: str) -> tuple[str, str]:
    """Tira o "# Título" do começo (o PDF desenha o título à parte)."""
    linhas = md.lstrip().splitlines()
    if linhas and re.match(r"^#\s+", linhas[0]):
        return re.sub(r"^#\s+", "", linhas[0]).strip(), "\n".join(linhas[1:]).lstrip("\n")
    return titulo, md


def data_extenso(d: dt.date) -> str:
    return f"{d.day} de {MESES[d.month - 1]} de {d.year}"


def contar_palavras(md: str) -> int:
    sem_imagens = re.sub(r"!\[[^\]]*\]\([^)]*\)", " ", md)
    sem_links = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", sem_imagens)
    return len(re.findall(r"\w+", sem_links))


def cor_da_nota(entrada: Path) -> str | None:
    try:
        meta = json.loads((entrada.parent / ".notas.json").read_text(encoding="utf-8"))
        return (meta.get("notas", {}).get(entrada.name) or {}).get("cor")
    except (OSError, ValueError, AttributeError):
        return None


def resolver_destaque(valor: str, tema: dict, entrada: Path | None) -> str:
    if valor == "auto":
        valor = (cor_da_nota(entrada) if entrada else None) or ""
    if valor in CORES:
        return CORES[valor]
    if re.fullmatch(r"#[0-9a-fA-F]{6}", valor or ""):
        return valor
    return tema["destaque"]


# ── texto puro ──────────────────────────────────────────────────


def para_texto(md: str) -> str:
    saida = []
    em_codigo = False
    for linha in md.splitlines():
        if linha.strip().startswith("```"):
            em_codigo = not em_codigo
            continue
        if not em_codigo:
            linha = re.sub(r"^(\s*)[-*+] \[[xX]\] ", r"\1☑ ", linha)
            linha = re.sub(r"^(\s*)[-*+] \[ \] ", r"\1☐ ", linha)
            linha = re.sub(r"^(\s*)[-*+] ", r"\1• ", linha)
            linha = re.sub(r"^#{1,6}\s+", "", linha)
            linha = re.sub(r"^>\s?", "  ", linha)
            linha = re.sub(r"!\[([^\]]*)\]\(([^)]+)\)", r"\1 (\2)", linha)
            linha = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", r"\1 (\2)", linha)
            linha = re.sub(r"(\*\*|__)(.+?)\1", r"\2", linha)
            linha = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?!\w)", r"\1", linha)
            linha = re.sub(r"(?<!\w)_(?!\s)(.+?)(?<!\s)_(?!\w)", r"\1", linha)
            linha = re.sub(r"~~(.+?)~~", r"\1", linha)
            linha = re.sub(r"==(.+?)==", r"\1", linha)
            linha = re.sub(r"`([^`]+)`", r"\1", linha)
            if re.fullmatch(r"\s*([-*_])\1{2,}\s*", linha):
                linha = "─" * 40
        saida.append(linha)
    return "\n".join(saida).strip() + "\n"


# ── HTML (para o PDF) ───────────────────────────────────────────

IMAGEM = re.compile(r"!\[([^\]]*)\]\(\s*<?([^)>]+?)>?(?:\s+\"[^\"]*\")?\s*\)")


def slug(texto: str) -> str:
    t = unicodedata.normalize("NFKD", re.sub(r"<[^>]+>", "", texto)).encode("ascii", "ignore").decode()
    return re.sub(r"[^a-z0-9]+", "-", t.lower()).strip("-") or "secao"


def inline(t: str) -> str:
    t = html.escape(t, quote=False)
    guardados: list[str] = []

    def guardar(valor: str) -> str:
        guardados.append(valor)
        return f"\x00{len(guardados) - 1}\x00"

    t = re.sub(r"`([^`]+)`", lambda m: guardar(f"<code>{m.group(1)}</code>"), t)
    t = IMAGEM.sub(lambda m: guardar(f'<img alt="{html.escape(m.group(1))}" src="{html.escape(m.group(2).strip())}">'), t)
    t = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", lambda m: guardar(f'<a href="{m.group(2)}">{m.group(1)}</a>'), t)
    t = re.sub(r"(?<![\"'=>])\b(https?://[^\s<]+[^\s<.,;:!?)\]])", lambda m: guardar(f'<a href="{m.group(1)}">{m.group(1)}</a>'), t)
    t = re.sub(r"(\*\*|__)(.+?)\1", r"<strong>\2</strong>", t)
    t = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?!\w)", r"<em>\1</em>", t)
    t = re.sub(r"(?<!\w)_(?!\s)(.+?)(?<!\s)_(?!\w)", r"<em>\1</em>", t)
    t = re.sub(r"~~(.+?)~~", r"<del>\1</del>", t)
    t = re.sub(r"==(.+?)==", r"<mark>\1</mark>", t)
    for _ in range(2):  # um guardado pode estar dentro de outro (imagem dentro de link)
        t = re.sub(r"\x00(\d+)\x00", lambda m: guardados[int(m.group(1))], t)
    return t


def _celulas(linha: str) -> list[str]:
    s = linha.strip()
    s = s[1:] if s.startswith("|") else s
    s = s[:-1] if s.endswith("|") and not s.endswith("\\|") else s
    return [c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", s)]


def _tabela(linhas: list[str]) -> str:
    cabeca = _celulas(linhas[0])
    alinhamentos = []
    for c in _celulas(linhas[1]):
        esq, dir_ = c.startswith(":"), c.endswith(":")
        alinhamentos.append("center" if esq and dir_ else "right" if dir_ else "left")

    def estilo(i: int) -> str:
        a = alinhamentos[i] if i < len(alinhamentos) else "left"
        return "" if a == "left" else f' style="text-align:{a}"'

    partes = ["<table><thead><tr>"]
    partes += [f"<th{estilo(i)}>{inline(c)}</th>" for i, c in enumerate(cabeca)]
    partes.append("</tr></thead><tbody>")
    for linha in linhas[2:]:
        cs = _celulas(linha)
        cs += [""] * (len(cabeca) - len(cs))
        partes.append("<tr>" + "".join(f"<td{estilo(i)}>{inline(c)}</td>" for i, c in enumerate(cs[: len(cabeca)])) + "</tr>")
    partes.append("</tbody></table>")
    return "".join(partes)


def para_html_simples(md: str) -> str:
    """Conversor pequeno: títulos, ênfase, listas (aninhadas, com tarefas),
    citações, código, tabelas, imagens sozinhas na linha (viram figura) e links."""
    saida: list[str] = []
    paragrafo: list[str] = []
    listas: list[tuple[int, str]] = []  # (recuo, "ul"/"ol")
    linhas = md.splitlines()
    i = 0

    def fechar_paragrafo():
        if paragrafo:
            saida.append("<p>" + "<br>".join(inline(l) for l in paragrafo) + "</p>")
            paragrafo.clear()

    def fechar_listas(ate: int = -1):
        while listas and listas[-1][0] > ate:
            saida.append(f"</li></{listas.pop()[1]}>")

    def fechar_tudo():
        fechar_paragrafo()
        fechar_listas()

    while i < len(linhas):
        linha = linhas[i]
        i += 1
        if linha.strip().startswith("```"):
            fechar_tudo()
            lingua = linha.strip()[3:].strip()
            corpo = []
            while i < len(linhas) and not linhas[i].strip().startswith("```"):
                corpo.append(html.escape(linhas[i]))
                i += 1
            i += 1
            classe = f' class="language-{html.escape(lingua)}"' if lingua else ""
            saida.append(f"<pre><code{classe}>" + "\n".join(corpo) + "</code></pre>")
            continue
        if not linha.strip():
            fechar_paragrafo()
            # uma linha em branco não encerra a lista se o próximo item continua nela
            proxima = next((l for l in linhas[i:] if l.strip()), "")
            if not re.match(r"^\s*([-*+]|\d+[.)])\s+", proxima):
                fechar_listas()
            continue
        m = re.match(r"^(#{1,6})\s+(.*?)\s*#*\s*$", linha)
        if m:
            fechar_tudo()
            n = len(m.group(1))
            conteudo = inline(m.group(2))
            saida.append(f'<h{n} id="{slug(conteudo)}">{conteudo}</h{n}>')
            continue
        if re.fullmatch(r"\s*([-*_])(\s*\1){2,}\s*", linha):
            fechar_tudo()
            saida.append("<hr>")
            continue
        if linha.lstrip().startswith("|") and i < len(linhas) and re.fullmatch(r"\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*", linhas[i]):
            fechar_tudo()
            bloco = [linha, linhas[i]]
            i += 1
            while i < len(linhas) and linhas[i].lstrip().startswith("|"):
                bloco.append(linhas[i])
                i += 1
            saida.append(_tabela(bloco))
            continue
        if linha.lstrip().startswith(">"):
            fechar_tudo()
            bloco = [re.sub(r"^\s*>\s?", "", linha)]
            while i < len(linhas) and linhas[i].lstrip().startswith(">"):
                bloco.append(re.sub(r"^\s*>\s?", "", linhas[i]))
                i += 1
            saida.append(f"<blockquote>{para_html_simples(chr(10).join(bloco))}</blockquote>")
            continue
        if IMAGEM.fullmatch(linha.strip()) and not listas:
            fechar_paragrafo()
            saida.append(f"<figure>{inline(linha.strip())}</figure>")
            continue
        m = re.match(r"^(\s*)([-*+]|\d+[.)])\s+(.*)", linha)
        if m:
            fechar_paragrafo()
            recuo = len(m.group(1).replace("\t", "    "))
            tipo = "ol" if m.group(2)[0].isdigit() else "ul"
            fechar_listas(recuo)
            if listas and listas[-1][0] == recuo and listas[-1][1] != tipo:
                fechar_listas(recuo - 1)
            if listas and listas[-1][0] == recuo:
                saida.append("</li>")
            else:
                inicio = f' start="{int(m.group(2)[:-1])}"' if tipo == "ol" and int(m.group(2)[:-1]) != 1 else ""
                saida.append(f"<{tipo}{inicio}>")
                listas.append((recuo, tipo))
            item = m.group(3)
            t = re.match(r"^\[([ xX])\]\s+(.*)", item)
            if t:
                feita = t.group(1) in "xX"
                saida.append(f'<li class="tarefa{" feita" if feita else ""}"><span class="caixa">{"✓" if feita else ""}</span>{inline(t.group(2))}')
            else:
                saida.append(f"<li>{inline(item)}")
            continue
        if listas and re.match(r"^\s+\S", linha):
            # continuação de um item de lista (texto ou imagem recuados)
            saida.append("<br>" + inline(linha.strip()))
            continue
        fechar_listas()
        paragrafo.append(linha)
    fechar_tudo()
    return "\n".join(saida)


def embutir_imagens(corpo: str, base: Path | None) -> str:
    """Troca o src das imagens locais (ex.: anexos/x.png) por data: URI.

    O HTML é impresso de uma pasta temporária, então caminhos relativos à nota
    não resolveriam; embutir também evita depender do acesso a file:// do Chrome.
    """
    if base is None:
        return corpo

    def trocar(m):
        src = html.unescape(m.group(2))
        if re.match(r"^(data:|https?:)", src, re.I):
            return m.group(0)
        caminho = Path(src[7:]) if src.startswith("file://") else Path(src).expanduser()
        if not caminho.is_absolute():
            caminho = base / caminho
        if not caminho.is_file():
            return m.group(0)
        tipo = mimetypes.guess_type(caminho.name)[0] or "image/png"
        dados = base64.b64encode(caminho.read_bytes()).decode("ascii")
        return f'{m.group(1)}data:{tipo};base64,{dados}{m.group(3)}'

    return re.sub(r'(<img\b[^>]*?\bsrc=")([^"]+)(")', trocar, corpo)


def figuras(corpo: str, legendas: bool) -> str:
    """Imagem com texto alternativo ganha legenda; com "legendas", todas são numeradas."""
    n = 0

    def legendar(m):
        nonlocal n
        n += 1
        alt = re.search(r'alt="([^"]*)"', m.group(1))
        texto = alt.group(1).strip() if alt else ""
        if legendas:
            texto = f"<b>Figura {n}</b>" + (f" — {texto}" if texto else "")
        return f"<figure>{m.group(1)}" + (f"<figcaption>{texto}</figcaption>" if texto else "") + "</figure>"

    corpo = re.sub(r"<p>\s*(<img\b[^>]*>)\s*</p>", r"<figure>\1</figure>", corpo)
    return re.sub(r"<figure>\s*(<img\b[^>]*>)\s*</figure>", legendar, corpo)


def sumario(corpo: str) -> str:
    itens = re.findall(r'<h([23]) id="([^"]+)">(.*?)</h\1>', corpo)
    if len(itens) < 2:
        return ""
    linhas = "".join(f'<li class="n{n}"><a href="#{id_}">{re.sub(r"<[^>]+>", "", texto)}</a></li>' for n, id_, texto in itens)
    return f'<nav class="sumario"><div class="rotulo">Sumário</div><ol>{linhas}</ol></nav>'


def css(op: dict, destaque: str, titulo: str, data: str) -> str:
    t = TEMAS[op["tema"]]
    vertical, horizontal = MARGENS[op["margens"]]
    papel = op["papel"] + (" landscape" if op["orientacao"] == "paisagem" else "")
    largura, altura = TAMANHOS[op["papel"]]
    if op["orientacao"] == "paisagem":
        largura, altura = altura, largura
    util = altura - 2 * vertical  # altura do conteúdo de uma página
    rodape = 'content: counter(page) " / " counter(pages);' if op["numeros"] else ""
    caixa_margem = f'font: 8.5pt {SANS}; color: {t["suave"]};'
    topo = ""
    if op["cabecalho"]:
        topo = (f'@top-left {{ content: "{_css_texto(titulo)}"; {caixa_margem} }}'
                f'@top-right {{ content: "{_css_texto(data)}"; {caixa_margem} }}')
    return f"""
:root {{
  --fundo: {t["fundo"]}; --texto: {t["texto"]}; --suave: {t["suave"]}; --borda: {t["borda"]};
  --codigo: {t["codigo"]}; --destaque: {destaque};
}}
@page {{
  size: {papel}; margin: {vertical}mm {horizontal}mm; background: var(--fundo);
  {topo}
  @bottom-right {{ {rodape} {caixa_margem} }}
}}
@page :first {{ @top-left {{ content: none; }} @top-right {{ content: none; }} }}
@page capa {{ @bottom-right {{ content: none; }} @top-left {{ content: none; }} @top-right {{ content: none; }} }}
html {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; background: var(--fundo); }}
body {{ margin: 0; font-family: {t["corpo"]}; font-size: {FONTES[op["fonte"]]}; line-height: 1.6; color: var(--texto);
        background: var(--fundo); orphans: 3; widows: 3; }}
h1, h2, h3, h4, h5, h6 {{ font-family: {t["titulos"]}; line-height: 1.25; margin: 1.4em 0 .5em; break-after: avoid; }}
h1 {{ font-size: 2em; }} h2 {{ font-size: 1.45em; }} h3 {{ font-size: 1.2em; }} h4 {{ font-size: 1.05em; }}
p {{ margin: .55em 0; }}
a {{ color: var(--destaque); text-decoration: none; }}
strong {{ font-weight: 650; }}
mark {{ background: color-mix(in srgb, var(--destaque) 25%, transparent); color: inherit; padding: 0 .15em; border-radius: 3px; }}
code {{ font-family: {MONO}; font-size: .86em; background: var(--codigo); padding: .1em .35em; border-radius: 4px; }}
pre {{ background: var(--codigo); padding: .85em 1em; border-radius: 8px; white-space: pre-wrap; overflow-wrap: anywhere;
       border: 1px solid var(--borda); break-inside: avoid; }}
pre code {{ background: none; padding: 0; font-size: .82em; }}
blockquote {{ margin: .9em 0; padding: .3em 1em; border-left: 3px solid var(--destaque); color: var(--suave);
              background: color-mix(in srgb, var(--destaque) 5%, transparent); border-radius: 0 6px 6px 0; }}
blockquote p {{ margin: .3em 0; }}
ul, ol {{ padding-left: 1.4em; }} li {{ margin: .22em 0; }}
li::marker {{ color: var(--destaque); }}
li.tarefa {{ list-style: none; margin-left: -1.4em; }}
li.tarefa .caixa {{ display: inline-flex; align-items: center; justify-content: center; width: .95em; height: .95em;
                   border: 1.5px solid var(--suave); border-radius: 4px; margin-right: .5em; vertical-align: -.1em;
                   font-size: .75em; font-weight: 700; color: var(--fundo); }}
li.tarefa.feita .caixa {{ background: var(--destaque); border-color: var(--destaque); }}
li.tarefa.feita {{ color: var(--suave); text-decoration: line-through; }}
hr {{ border: none; border-top: 1px solid var(--borda); margin: 1.6em 0; }}
table {{ border-collapse: collapse; width: 100%; margin: 1em 0; font-size: .92em; break-inside: avoid; }}
th, td {{ border: 1px solid var(--borda); padding: .4em .7em; text-align: left; }}
th {{ background: var(--codigo); font-weight: 650; }}
tr:nth-child(even) td {{ background: color-mix(in srgb, var(--codigo) 45%, transparent); }}
del {{ color: var(--suave); }}
figure {{ margin: .6em 0 1.3em; break-inside: avoid; text-align: center; }}
img {{ max-width: {IMAGENS[op["imagens"]]}; max-height: {util - 25}mm; height: auto; border: 1px solid var(--borda); border-radius: 6px; }}
p img, li img {{ display: block; margin: .5em 0; }}
main > :has(+ figure) {{ break-after: avoid; }}
figcaption {{ font-size: .85em; color: var(--suave); margin-top: .45em; }}
.titulo-doc {{ margin: 0 0 1.6em; padding-bottom: .9em; border-bottom: 1px solid var(--borda); }}
.titulo-doc h1 {{ margin: 0; }}
.info {{ display: flex; gap: .5em; flex-wrap: wrap; margin-top: .5em; font-size: .88em; color: var(--suave); }}
.info span + span::before {{ content: "·"; margin-right: .5em; }}
.capa {{ page: capa; break-after: page; height: {util - 8}mm; display: flex; flex-direction: column;
         justify-content: center; padding: 0 6mm; }}
.capa .faixa {{ width: 64px; height: 6px; border-radius: 3px; background: var(--destaque); margin-bottom: 26px; }}
.capa h1 {{ font-size: 2.9em; margin: 0 0 .35em; line-height: 1.12; border: none; }}
.capa .info {{ font-size: 1.05em; }}
.sumario {{ margin: 0 0 1.8em; padding: 1em 1.3em; border: 1px solid var(--borda); border-radius: 10px; break-inside: avoid; }}
.sumario .rotulo {{ font-size: .78em; font-weight: 700; letter-spacing: .08em; text-transform: uppercase; color: var(--suave); margin-bottom: .4em; }}
.sumario ol {{ margin: 0; padding-left: 1.3em; }}
.sumario li.n3 {{ margin-left: 1.3em; list-style-type: circle; }}
.sumario a {{ color: var(--texto); }}
{"main h2:not(:first-child) { break-before: page; }" if op["quebrar"] else ""}
{t.get("extra", "")}
"""


def _css_texto(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ")


def para_html(md: str, titulo: str, base: Path | None = None, op: dict | None = None, entrada: Path | None = None) -> str:
    op = normalizar(op or {})
    titulo, corpo_md = separar_titulo(md, titulo)
    try:
        import markdown  # type: ignore

        corpo = markdown.markdown(corpo_md, extensions=["extra", "sane_lists", "toc"])
        corpo = re.sub(r"<li>\[ \] ", '<li class="tarefa"><span class="caixa"></span>', corpo)
        corpo = re.sub(r"<li>\[[xX]\] ", '<li class="tarefa feita"><span class="caixa">✓</span>', corpo)
    except ImportError:
        corpo = para_html_simples(corpo_md)
    corpo = figuras(embutir_imagens(corpo, base), op["legendas"])

    tema = TEMAS[op["tema"]]
    destaque = resolver_destaque(op["destaque"], tema, entrada)
    data = data_extenso(dt.date.today())
    palavras = contar_palavras(corpo_md)
    info = f'<div class="info"><span>{data}</span><span>{palavras} palavra{"s" if palavras != 1 else ""}</span></div>'
    t = html.escape(titulo)
    if op["capa"]:
        topo = f'<section class="capa"><div class="faixa"></div><h1>{t}</h1>{info}</section>'
    else:
        topo = f'<header class="titulo-doc"><h1>{t}</h1>{info if op["info"] else ""}</header>'
    nav = sumario(corpo) if op["sumario"] else ""
    return (
        f'<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><title>{t}</title>'
        f"<style>{css(op, destaque, titulo, data)}</style></head>"
        f"<body>{topo}{nav}<main>{corpo}</main></body></html>"
    )


def _imprimir(pagina: Path, saida: Path, pasta: Path) -> None:
    navegador = next((shutil.which(n) for n in NAVEGADORES if shutil.which(n)), None)
    if navegador is None:
        raise RuntimeError("precisa do Google Chrome ou do Chromium para gerar PDF")
    saida.unlink(missing_ok=True)
    r = subprocess.run(
        [navegador, "--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check",
         "--no-pdf-header-footer", "--generate-pdf-document-outline", f"--user-data-dir={pasta / 'perfil'}",
         f"--print-to-pdf={saida}", pagina.as_uri()],
        capture_output=True, text=True, timeout=90,
    )
    if not saida.is_file() or saida.stat().st_size == 0:
        raise RuntimeError("o navegador não gerou o PDF: " + (r.stderr.strip().splitlines() or ["?"])[-1])


def para_pdf(md: str, titulo: str, saida: Path, base: Path | None = None, op: dict | None = None,
             entrada: Path | None = None) -> None:
    with tempfile.TemporaryDirectory(prefix="nota-pdf-") as pasta:
        pagina = Path(pasta) / "nota.html"
        pagina.write_text(para_html(md, titulo, base, op, entrada), encoding="utf-8")
        _imprimir(pagina, saida, Path(pasta))


def previa(md: str, titulo: str, prefixo: Path, base: Path | None, op: dict, entrada: Path | None,
           paginas: int) -> list[Path]:
    """PNGs das primeiras páginas (para a janela de exportação mostrar)."""
    if not shutil.which("pdftoppm"):
        raise RuntimeError("precisa do pdftoppm (poppler-utils) para a prévia")
    with tempfile.TemporaryDirectory(prefix="nota-previa-") as pasta:
        pdf = Path(pasta) / "previa.pdf"
        para_pdf(md, titulo, pdf, base, op, entrada)
        prefixo.parent.mkdir(parents=True, exist_ok=True)
        for velho in prefixo.parent.glob(prefixo.name + "-*.png"):
            velho.unlink(missing_ok=True)
        subprocess.run(["pdftoppm", "-png", "-r", "60", "-f", "1", "-l", str(paginas), str(pdf), str(prefixo)],
                       check=True, capture_output=True, timeout=60)
        total = re.search(r"Pages:\s+(\d+)", subprocess.run(["pdfinfo", str(pdf)], capture_output=True, text=True).stdout or "") \
            if shutil.which("pdfinfo") else None
        if total:
            print(f"paginas:{total.group(1)}")
        return sorted(prefixo.parent.glob(prefixo.name + "-*.png"))


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--formato", choices=["md", "txt", "pdf", "html", "previa"])
    p.add_argument("--entrada")
    p.add_argument("--titulo", default="")
    p.add_argument("--saida")
    p.add_argument("--listar-temas", action="store_true")
    p.add_argument("--paginas-previa", type=int, default=2)
    p.add_argument("--tema", choices=list(TEMAS))
    p.add_argument("--destaque")
    p.add_argument("--papel", choices=list(PAPEIS))
    p.add_argument("--orientacao", choices=["retrato", "paisagem"])
    p.add_argument("--margens", choices=list(MARGENS))
    p.add_argument("--fonte", choices=list(FONTES))
    p.add_argument("--imagens", choices=list(IMAGENS))
    for chave in BOOLEANAS:
        p.add_argument(f"--{chave}", dest=chave, action="store_true", default=None)
        p.add_argument(f"--sem-{chave}", dest=chave, action="store_false")
    a = p.parse_args()

    if a.listar_temas:
        temas = {k: {c: v[c] for c in ("nome", "descricao", "fundo", "texto", "suave", "borda", "destaque")} for k, v in TEMAS.items()}
        print(json.dumps({"temas": temas, "cores": CORES, "papeis": PAPEIS, "padrao": normalizar(opcoes_salvas())},
                         ensure_ascii=False))
        return 0
    if not (a.formato and a.entrada and a.saida):
        p.error("--formato, --entrada e --saida são obrigatórios")

    try:
        entrada = Path(a.entrada).expanduser().resolve()
        md = com_titulo(entrada.read_text(encoding="utf-8"), a.titulo)
        saida = Path(a.saida).expanduser()
        saida.parent.mkdir(parents=True, exist_ok=True)
        op = opcoes_salvas()
        op.update({k: v for k, v in vars(a).items() if k in PADRAO and v is not None})
        if a.formato == "md":
            saida.write_text(md if md.endswith("\n") else md + "\n", encoding="utf-8")
        elif a.formato == "txt":
            saida.write_text(para_texto(md), encoding="utf-8")
        elif a.formato == "html":
            saida.write_text(para_html(md, a.titulo, entrada.parent, op, entrada), encoding="utf-8")
        elif a.formato == "previa":
            for png in previa(md, a.titulo, saida, entrada.parent, op, entrada, max(1, a.paginas_previa)):
                print(png)
            return 0
        else:
            para_pdf(md, a.titulo, saida, entrada.parent, op, entrada)
        print(saida)
        return 0
    except Exception as erro:
        print(str(erro), file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
