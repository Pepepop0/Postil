#!/usr/bin/env python3
"""Importa arquivos (.md, .txt) para a pasta das notas, fora do Noctalia.

Usado pelo item "Importar para as Notas" do botão direito do Dolphin
(~/.local/share/kio/servicemenus/importar-notas.desktop):

  python3 importar.py arquivo1.md arquivo2.txt ...

A pasta vem da configuração do plugin (config.json, chave notes_dir). Cada
arquivo vira uma nota .md com o nome dele; nomes repetidos ganham " (2)" etc.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys

CONFIG = Path(os.environ.get("XDG_STATE_HOME", Path.home() / ".local/state")) / "noctalia/plugins/data/pedro/notas-rapidas/config.json"
PADRAO = "$XDG_DOCUMENTS_DIR/Notes"  # o mesmo padrão do config.luau


def pasta_das_notas() -> Path:
    valor = PADRAO
    try:
        valor = json.loads(CONFIG.read_text(encoding="utf-8")).get("notes_dir") or PADRAO
    except (OSError, ValueError):
        pass
    if "$XDG_DOCUMENTS_DIR" in valor:
        docs = subprocess.run(["xdg-user-dir", "DOCUMENTS"], capture_output=True, text=True).stdout.strip()
        valor = valor.replace("$XDG_DOCUMENTS_DIR", docs or str(Path.home() / "Documents"))
    return Path(os.path.expandvars(os.path.expanduser(valor)))


def nome_livre(pasta: Path, base: str) -> Path:
    base = "".join("-" if c in '/\\:*?"<>|' else c for c in base).strip() or "Nota importada"
    destino = pasta / f"{base}.md"
    n = 2
    while destino.exists():
        destino = pasta / f"{base} ({n}).md"
        n += 1
    return destino


def avisar(titulo: str, texto: str) -> None:
    subprocess.run(["notify-send", "-a", "Postil", "-i", "document-import", titulo, texto], check=False)


def main(arquivos: list[str]) -> int:
    pasta = pasta_das_notas()
    pasta.mkdir(parents=True, exist_ok=True)
    feitas = 0
    for caminho in arquivos:
        origem = Path(caminho)
        try:
            texto = origem.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        nome_livre(pasta, origem.stem).write_text(texto, encoding="utf-8")
        feitas += 1
    if feitas:
        avisar("Notas importadas", "1 nota nova em Notas" if feitas == 1 else f"{feitas} notas novas em Notas")
    else:
        avisar("Nada importado", "Não deu para ler os arquivos escolhidos")
    return 0 if feitas else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
