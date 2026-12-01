"""Tabelas em Markdown (estilo GitHub): ler, alinhar as colunas e desenhar.

No editor, as linhas da tabela ficam em fonte monoespaçada e o Tab/Enter
realinham as colunas (como o "Advanced Tables" do Obsidian). No modo de
leitura, a tabela vira uma grade de verdade (widget_tabela).

    | Nome | Quantidade |
    | ---- | ---------: |
    | Café |          2 |
"""

from __future__ import annotations

import re
import unicodedata

SEPARADOR_CELULA = re.compile(r"^\s*:?-+:?\s*$")
PIPE = re.compile(r"(?<!\\)\|")


def eh_linha(texto: str) -> bool:
    s = texto.strip()
    return len(s) > 1 and s.startswith("|")


def celulas(texto: str) -> list[str]:
    s = texto.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|") and not s.endswith("\\|"):
        s = s[:-1]
    return [c.strip() for c in PIPE.split(s)]


def eh_separador(texto: str) -> bool:
    if not eh_linha(texto):
        return False
    cs = celulas(texto)
    return bool(cs) and all(SEPARADOR_CELULA.match(c) for c in cs)


def comeca_tabela(linhas: list[str], i: int) -> bool:
    """Cabeçalho seguido da linha de separação: aí começa uma tabela de verdade."""
    return eh_linha(linhas[i]) and i + 1 < len(linhas) and eh_separador(linhas[i + 1])


def largura(texto: str) -> int:
    """Colunas na tela (acentos combinados não ocupam; ideogramas e emojis ocupam 2)."""
    total = 0
    for c in texto:
        if unicodedata.combining(c):
            continue
        total += 2 if unicodedata.east_asian_width(c) in "WF" else 1
    return total


def alinhamento(celula_separador: str) -> str:
    c = celula_separador.strip()
    if c.startswith(":") and c.endswith(":") and len(c) > 1:
        return "centro"
    if c.endswith(":"):
        return "direita"
    if c.startswith(":"):
        return "esquerda!"  # esquerda escrita explicitamente (":---")
    return "esquerda"


def _preencher(texto: str, tamanho: int, alinhar: str) -> str:
    falta = max(0, tamanho - largura(texto))
    if alinhar == "direita":
        return " " * falta + texto
    if alinhar == "centro":
        return " " * (falta // 2) + texto + " " * (falta - falta // 2)
    return texto + " " * falta


def formatar(linhas: list[str]) -> list[str]:
    """Alinha as colunas: todas as células de uma coluna com a mesma largura."""
    if not linhas:
        return linhas
    recuo = re.match(r"^\s*", linhas[0]).group(0)
    linhas_celulas = [celulas(t) for t in linhas]
    sep = 1 if len(linhas) > 1 and eh_separador(linhas[1]) else None
    n = max(len(r) for r in linhas_celulas)
    for r in linhas_celulas:
        r.extend([""] * (n - len(r)))
    alinhar = [alinhamento(c) for c in linhas_celulas[sep]] if sep is not None else ["esquerda"] * n
    tamanhos = []
    for c in range(n):
        maior = max((largura(r[c]) for i, r in enumerate(linhas_celulas) if i != sep), default=0)
        tamanhos.append(max(3, maior))
    saida = []
    for i, r in enumerate(linhas_celulas):
        if i == sep:
            partes = []
            for tam, a in zip(tamanhos, alinhar):
                if a == "centro":
                    partes.append(":" + "-" * (tam - 2) + ":")
                elif a == "direita":
                    partes.append("-" * (tam - 1) + ":")
                elif a == "esquerda!":
                    partes.append(":" + "-" * (tam - 1))
                else:
                    partes.append("-" * tam)
        else:
            partes = [_preencher(texto, tam, a.rstrip("!")) for texto, tam, a in zip(r, tamanhos, alinhar)]
        saida.append(recuo + "| " + " | ".join(partes) + " |")
    return saida


def linha_vazia(colunas: int) -> str:
    return "|" + " |" * colunas


def bloco(linhas: list[str], i: int) -> tuple[int, int]:
    """Linhas [ini, fim) da tabela que contém a linha i."""
    ini = i
    while ini > 0 and eh_linha(linhas[ini - 1]):
        ini -= 1
    fim = i + 1
    while fim < len(linhas) and eh_linha(linhas[fim]):
        fim += 1
    return ini, fim


def pipes(texto: str) -> list[int]:
    return [m.start() for m in PIPE.finditer(texto)]


def coluna_em(texto: str, deslocamento: int) -> int:
    """Em qual célula está o cursor (0 = primeira)."""
    antes = [p for p in pipes(texto) if p < deslocamento]
    if not antes:
        return 0
    if texto.lstrip().startswith("|"):
        return max(0, len(antes) - 1)
    return len(antes)


def inicio_celula(texto: str, coluna: int) -> tuple[int, int]:
    """(início, fim) do conteúdo da célula na linha já formatada."""
    ps = pipes(texto)
    if coluna + 1 >= len(ps):
        return len(texto), len(texto)
    a, z = ps[coluna] + 1, ps[coluna + 1]
    miolo = texto[a:z]
    esquerda = len(miolo) - len(miolo.lstrip())
    conteudo = miolo.strip()
    if not conteudo:
        return a + 1, a + 1
    return a + esquerda, a + esquerda + len(conteudo)


# ── leitura: a tabela como grade ────────────────────────────────

def _markup(texto: str) -> str:
    from gi.repository import GLib

    t = GLib.markup_escape_text(texto.replace("\\|", "|"))
    t = re.sub(r"`([^`]+)`", r"<tt>\1</tt>", t)
    t = re.sub(r"(\*\*|__)(?=\S)(.+?)(?<=\S)\1", r"<b>\2</b>", t)
    t = re.sub(r"(?<![*\w])\*(?=[^\s*])(.+?)(?<=[^\s*])\*(?![*\w])", r"<i>\1</i>", t)
    t = re.sub(r"~~(?=\S)(.+?)(?<=\S)~~", r"<s>\1</s>", t)
    t = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", r'<a href="\2">\1</a>', t)
    return t


def widget_tabela(linhas: list[str]):
    """Grade com cabeçalho, bordas finas e o alinhamento de cada coluna."""
    from gi.repository import Gtk

    linhas_celulas = [celulas(t) for t in linhas]
    sep = 1 if len(linhas) > 1 and eh_separador(linhas[1]) else None
    n = max(len(r) for r in linhas_celulas)
    alinhar = [alinhamento(c).rstrip("!") for c in linhas_celulas[sep]] if sep is not None else ["esquerda"] * n
    alinhar += ["esquerda"] * (n - len(alinhar))
    corpo = [r for i, r in enumerate(linhas_celulas) if i != sep]
    grade = Gtk.Grid(halign=Gtk.Align.START, margin_top=4, margin_bottom=4)
    grade.add_css_class("tabela-md")
    grade.set_overflow(Gtk.Overflow.HIDDEN)
    for i, r in enumerate(corpo):
        for c in range(n):
            texto = r[c] if c < len(r) else ""
            # só textos longos quebram; os curtos ficam numa linha (a âncora dá ao widget a largura mínima)
            rotulo = Gtk.Label(wrap=largura(texto) > 28, max_width_chars=32, selectable=False,
                               xalign={"direita": 1.0, "centro": 0.5}.get(alinhar[c], 0.0))
            rotulo.set_markup(_markup(texto))
            rotulo.add_css_class("celula")
            if i == 0 and sep is not None:
                rotulo.add_css_class("cabeca")
            if c == n - 1:
                rotulo.add_css_class("ultima-coluna")
            if i == len(corpo) - 1:
                rotulo.add_css_class("ultima-linha")
            grade.attach(rotulo, c, i, 1, 1)
    return grade


CSS_TABELAS = """
.tabela-md { border: 1px solid alpha(currentColor, 0.16); border-radius: 10px; }
.tabela-md .celula { padding: 7px 14px; border-right: 1px solid alpha(currentColor, 0.10);
                     border-bottom: 1px solid alpha(currentColor, 0.10); }
.tabela-md .celula.ultima-coluna { border-right: none; }
.tabela-md .celula.ultima-linha { border-bottom: none; }
.tabela-md .celula.cabeca { font-weight: 700; background: alpha(currentColor, 0.06); }
.imagem-nota { border-radius: 10px; }
"""
