"""Notas antigas (o "Arquivo"), iguais às do plugin (store.luau).

A lista fica em .notas.json → arquivo; cada item é uma nota (o arquivo dela
foi para .arquivo/) ou uma tarefa (guardada inteira dentro do item).
"""

from __future__ import annotations

import os

from armazem import PASTA_ARQUIVO, Armazem


def listar(armazem: Armazem) -> list[dict]:
    armazem.carregar()
    return sorted((x for x in armazem.meta["arquivo"] if isinstance(x, dict)), key=lambda x: -(x.get("em") or 0))


def _item(armazem: Armazem, id_: str) -> dict | None:
    return next((x for x in armazem.meta["arquivo"] if isinstance(x, dict) and x.get("id") == id_), None)


def ler(armazem: Armazem, item: dict) -> str:
    if item.get("tipo") == "nota":
        try:
            return (armazem.dir / PASTA_ARQUIVO / item["arquivo"]).read_text(encoding="utf-8")
        except (OSError, KeyError):
            return ""
    return (item.get("tarefa") or {}).get("descricao") or ""


def restaurar(armazem: Armazem, tarefas, id_: str):
    """Devolve o nome da nota restaurada ou o id da tarefa (None se não achou)."""
    armazem.carregar()
    item = _item(armazem, id_)
    if item is None:
        return None
    if item.get("tipo") == "nota":
        nome = armazem._nome_livre(armazem.nome_base(item.get("original") or item["arquivo"]))
        os.rename(armazem.dir / PASTA_ARQUIVO / item["arquivo"], armazem.caminho(nome))
        info = item.get("info") if isinstance(item.get("info"), dict) else ({"cor": item["cor"]} if item.get("cor") else {})
        armazem.meta["notas"][nome] = info
        resultado = nome
    else:
        tarefas.carregar()
        tarefas.lista.append(item["tarefa"])
        tarefas.salvar()
        resultado = item["tarefa"].get("id")
    armazem.meta["arquivo"].remove(item)
    armazem.salvar_meta()
    return resultado


def _remover_arquivo(armazem: Armazem, item: dict) -> None:
    if item.get("tipo") == "nota" and item.get("arquivo"):
        (armazem.dir / PASTA_ARQUIVO / item["arquivo"]).unlink(missing_ok=True)


def apagar_de_vez(armazem: Armazem, id_: str) -> None:
    armazem.carregar()
    item = _item(armazem, id_)
    if item is not None:
        _remover_arquivo(armazem, item)
        armazem.meta["arquivo"].remove(item)
        armazem.salvar_meta()


def esvaziar(armazem: Armazem) -> int:
    armazem.carregar()
    n = 0
    for item in list(armazem.meta["arquivo"]):
        if isinstance(item, dict):
            _remover_arquivo(armazem, item)
            n += 1
    armazem.meta["arquivo"] = []
    armazem.salvar_meta()
    return n
