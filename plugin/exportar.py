#!/usr/bin/env python3
"""Exporta uma nota (.md) como Markdown, texto puro ou PDF.

  python3 exportar.py --formato md|txt|pdf --entrada nota.md --titulo "Título" --saida destino

PDF: o Markdown vira HTML (com o python3-markdown, se estiver instalado; senão
com o conversor simples daqui) e o Chrome/Chromium imprime, sem cabeçalho nem
rodapé, num perfil temporário (não mexe no navegador aberto).
"""

from __future__ import annotations

import argparse
import base64
import html
import mimetypes
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

NAVEGADORES = ("google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge")

CSS = """
@page { size: A4; margin: 20mm 18mm; }
body { font-family: Inter, "Noto Sans", "Segoe UI", sans-serif; font-size: 11pt; line-height: 1.55; color: #1f1f23; }
h1, h2, h3, h4 { line-height: 1.25; margin: 1.3em 0 .5em; }
h1 { font-size: 22pt; margin-top: 0; padding-bottom: .25em; border-bottom: 1px solid #e4e4e7; }
h2 { font-size: 16pt; } h3 { font-size: 13pt; } h4 { font-size: 11.5pt; }
p { margin: .55em 0; }
a { color: #2563eb; text-decoration: none; }
code { font-family: "JetBrains Mono", "Noto Sans Mono", monospace; font-size: 9.5pt; background: #f4f4f5; padding: .1em .35em; border-radius: 4px; }
pre { background: #f4f4f5; padding: .8em 1em; border-radius: 8px; overflow-wrap: anywhere; white-space: pre-wrap; }
pre code { background: none; padding: 0; }
blockquote { margin: .8em 0; padding: .2em 1em; border-left: 3px solid #d4d4d8; color: #52525b; }
ul, ol { padding-left: 1.4em; } li { margin: .2em 0; }
li.tarefa { list-style: none; margin-left: -1.2em; }
hr { border: none; border-top: 1px solid #e4e4e7; margin: 1.4em 0; }
table { border-collapse: collapse; } th, td { border: 1px solid #e4e4e7; padding: .3em .6em; }
del { color: #71717a; }
img { display: block; max-width: 100%; height: auto; margin: .5em 0 1em; border: 1px solid #e4e4e7; border-radius: 6px; break-inside: avoid; page-break-inside: avoid; }
"""


def com_titulo(texto: str, titulo: str) -> str:
    """Garante um título no topo (na nota, o título é o nome do arquivo)."""
    primeira = next((l for l in texto.splitlines() if l.strip()), "")
    if titulo and not primeira.lstrip().startswith("#"):
        return f"# {titulo}\n\n{texto.lstrip()}"
    return texto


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
            linha = re.sub(r"`([^`]+)`", r"\1", linha)
            if re.fullmatch(r"\s*([-*_])\1{2,}\s*", linha):
                linha = "─" * 40
        saida.append(linha)
    return "\n".join(saida).strip() + "\n"


# ── HTML (para o PDF) ───────────────────────────────────────────


def inline(t: str) -> str:
    t = html.escape(t, quote=False)
    codigos: list[str] = []

    def guardar(m):
        codigos.append(m.group(1))
        return f"\x00{len(codigos) - 1}\x00"

    t = re.sub(r"`([^`]+)`", guardar, t)
    t = re.sub(r"!\[([^\]]*)\]\(([^)\s]+)\)", r'<img alt="\1" src="\2">', t)
    t = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", r'<a href="\2">\1</a>', t)
    t = re.sub(r"(\*\*|__)(.+?)\1", r"<strong>\2</strong>", t)
    t = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?!\w)", r"<em>\1</em>", t)
    t = re.sub(r"(?<!\w)_(?!\s)(.+?)(?<!\s)_(?!\w)", r"<em>\1</em>", t)
    t = re.sub(r"~~(.+?)~~", r"<del>\1</del>", t)
    return re.sub(r"\x00(\d+)\x00", lambda m: f"<code>{codigos[int(m.group(1))]}</code>", t)


def para_html_simples(md: str) -> str:
    """Conversor pequeno: títulos, ênfase, listas (com tarefas), citações, código, links."""
    saida: list[str] = []
    paragrafo: list[str] = []
    lista: str | None = None
    em_codigo = False

    def fechar_paragrafo():
        if paragrafo:
            saida.append("<p>" + "<br>".join(inline(l) for l in paragrafo) + "</p>")
            paragrafo.clear()

    def fechar_lista():
        nonlocal lista
        if lista:
            saida.append(f"</{lista}>")
            lista = None

    for linha in md.splitlines():
        if linha.strip().startswith("```"):
            fechar_paragrafo()
            fechar_lista()
            saida.append("</code></pre>" if em_codigo else "<pre><code>")
            em_codigo = not em_codigo
            continue
        if em_codigo:
            saida.append(html.escape(linha))
            continue
        if not linha.strip():
            fechar_paragrafo()
            fechar_lista()
            continue
        m = re.match(r"^(#{1,6})\s+(.*)", linha)
        if m:
            fechar_paragrafo()
            fechar_lista()
            n = len(m.group(1))
            saida.append(f"<h{n}>{inline(m.group(2))}</h{n}>")
            continue
        if re.fullmatch(r"\s*([-*_])\1{2,}\s*", linha):
            fechar_paragrafo()
            fechar_lista()
            saida.append("<hr>")
            continue
        if linha.startswith(">"):
            fechar_paragrafo()
            fechar_lista()
            saida.append(f"<blockquote>{inline(linha.lstrip('> '))}</blockquote>")
            continue
        m = re.match(r"^\s*([-*+]|\d+[.)])\s+(.*)", linha)
        if m:
            fechar_paragrafo()
            tipo = "ol" if m.group(1)[0].isdigit() else "ul"
            if lista != tipo:
                fechar_lista()
                saida.append(f"<{tipo}>")
                lista = tipo
            item = m.group(2)
            t = re.match(r"^\[([ xX])\]\s+(.*)", item)
            if t:
                marca = "☑" if t.group(1) in "xX" else "☐"
                saida.append(f'<li class="tarefa">{marca} {inline(t.group(2))}</li>')
            else:
                saida.append(f"<li>{inline(item)}</li>")
            continue
        fechar_lista()
        paragrafo.append(linha)
    fechar_paragrafo()
    fechar_lista()
    if em_codigo:
        saida.append("</code></pre>")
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


def para_html(md: str, titulo: str, base: Path | None = None) -> str:
    try:
        import markdown  # type: ignore

        corpo = markdown.markdown(md, extensions=["extra", "sane_lists"])
        corpo = corpo.replace("<li>[ ] ", '<li class="tarefa">☐ ').replace("<li>[x] ", '<li class="tarefa">☑ ')
    except ImportError:
        corpo = para_html_simples(md)
    corpo = embutir_imagens(corpo, base)
    return (
        f'<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><title>{html.escape(titulo)}</title>'
        f"<style>{CSS}</style></head><body>{corpo}</body></html>"
    )


def para_pdf(md: str, titulo: str, saida: Path, base: Path | None = None) -> None:
    navegador = next((shutil.which(n) for n in NAVEGADORES if shutil.which(n)), None)
    if navegador is None:
        raise RuntimeError("precisa do Google Chrome ou do Chromium para gerar PDF")
    with tempfile.TemporaryDirectory(prefix="nota-pdf-") as pasta:
        pagina = Path(pasta) / "nota.html"
        pagina.write_text(para_html(md, titulo, base), encoding="utf-8")
        perfil = Path(pasta) / "perfil"
        r = subprocess.run(
            [navegador, "--headless=new", "--disable-gpu", "--no-first-run", "--no-pdf-header-footer",
             f"--user-data-dir={perfil}", f"--print-to-pdf={saida}", pagina.as_uri()],
            capture_output=True, text=True, timeout=90,
        )
        if not saida.is_file() or saida.stat().st_size == 0:
            raise RuntimeError("o navegador não gerou o PDF: " + (r.stderr.strip().splitlines() or ["?"])[-1])


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--formato", required=True, choices=["md", "txt", "pdf"])
    p.add_argument("--entrada", required=True)
    p.add_argument("--titulo", default="")
    p.add_argument("--saida", required=True)
    a = p.parse_args()
    try:
        md = com_titulo(Path(a.entrada).read_text(encoding="utf-8"), a.titulo)
        saida = Path(a.saida).expanduser()
        saida.parent.mkdir(parents=True, exist_ok=True)
        if a.formato == "md":
            saida.write_text(md if md.endswith("\n") else md + "\n", encoding="utf-8")
        elif a.formato == "txt":
            saida.write_text(para_texto(md), encoding="utf-8")
        else:
            para_pdf(md, a.titulo, saida, Path(a.entrada).expanduser().resolve().parent)
        print(saida)
        return 0
    except Exception as erro:
        print(str(erro), file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
