"""Trechos de uma nota → tarefas (botão direito no editor).

- Seleção dentro de uma linha: o texto selecionado vira o título.
- Seleção de várias linhas: uma tarefa (1ª linha = título, o resto = descrição)
  ou uma tarefa por item do nível de cima (os subitens vão para a descrição).
- Sem seleção, sobre um item: o item vira a tarefa e os subitens, a descrição;
  ou a lista inteira em volta (também a lista logo abaixo de um título como
  "**To do:**"), uma tarefa por item.
"""

from __future__ import annotations

import re

from armazem import sem_markdown

ITEM = re.compile(r"^\s*([-*+]|\d+[.)])\s+")
MARCADOR_SO = re.compile(r"^\s*(?:[-*+](?:\s+\[[ xX]\])?|\d+[.)])?\s*$")


def recuo(linha: str) -> int:
    return len(linha.expandtabs(4)) - len(linha.expandtabs(4).lstrip())


def tirar_recuo(linhas: list[str]) -> list[str]:
    cheias = [recuo(l) for l in linhas if l.strip()]
    menor = min(cheias) if cheias else 0
    return [l.expandtabs(4)[menor:] if l.strip() else "" for l in linhas]


def tarefa(linhas: list[str]) -> dict | None:
    cheias = [i for i, l in enumerate(linhas) if l.strip()]
    if not cheias:
        return None
    titulo = sem_markdown(linhas[cheias[0]]).strip()
    resto = tirar_recuo(linhas[cheias[0] + 1:])
    while resto and not resto[-1].strip():
        resto.pop()
    if not titulo:
        return None
    return {"titulo": titulo, "descricao": "\n".join(resto).strip("\n")}


def grupos(linhas: list[str]) -> list[list[str]]:
    """Cada linha do nível de cima abre um grupo; as mais recuadas vão junto."""
    cheias = [recuo(l) for l in linhas if l.strip()]
    if not cheias:
        return []
    base = min(cheias)
    saida: list[list[str]] = []
    for l in linhas:
        if l.strip() and recuo(l) <= base:
            saida.append([l])
        elif saida:
            saida[-1].append(l)
    return saida


def bloco_item(linhas: list[str], i: int) -> tuple[int, int]:
    """O item da linha i e os subitens dele: linhas [i, fim)."""
    base = recuo(linhas[i])
    fim = i + 1
    while fim < len(linhas) and linhas[fim].strip() and recuo(linhas[fim]) > base:
        fim += 1
    return i, fim


def _da_lista(linha: str) -> bool:
    return bool(linha.strip()) and (bool(ITEM.match(linha)) or recuo(linha) > 0)


def bloco_lista(linhas: list[str], i: int) -> tuple[int, int] | None:
    """A lista em volta da linha i (ou logo abaixo dela, se i é um título)."""
    if not ITEM.match(linhas[i]):
        # um título como "**To do:**" com a lista logo abaixo (pode ter uma linha em branco no meio)
        if i + 1 < len(linhas) and ITEM.match(linhas[i + 1]):
            i += 1
        elif i + 2 < len(linhas) and not linhas[i + 1].strip() and ITEM.match(linhas[i + 2]):
            i += 2
        else:
            return None
    ini = i
    while ini > 0 and _da_lista(linhas[ini - 1]):
        ini -= 1
    while ini < i and not ITEM.match(linhas[ini]):
        ini += 1  # não começa por uma linha solta recuada
    fim = i + 1
    while fim < len(linhas) and _da_lista(linhas[fim]):
        fim += 1
    return ini, fim


def opcoes(texto: str, selecao: tuple[int, int] | None, linha_clicada: int | None) -> list[dict]:
    """O que o menu oferece. Cada opção: rótulo, tarefas e o trecho [a, z) que sai da nota."""
    linhas = texto.split("\n")
    inicios = [0]
    for l in linhas:
        inicios.append(inicios[-1] + len(l) + 1)

    def trecho_linhas(ini: int, fim: int) -> tuple[int, int]:
        a, z = inicios[ini], inicios[fim]
        if fim >= len(linhas):  # última linha: leva o \n de antes no lugar do de depois
            z = len(texto)
            a = max(0, a - 1) if ini > 0 else a
        return a, z

    saida: list[dict] = []
    if selecao and selecao[1] > selecao[0]:
        a, z = selecao
        la = texto.count("\n", 0, a)
        lz = texto.count("\n", 0, z)
        if z > 0 and texto[z - 1] == "\n" and lz > la:
            lz -= 1
        if la == lz:
            titulo = sem_markdown(texto[a:z]).strip()
            if titulo:
                linha = linhas[la]
                ia = a - inicios[la]
                iz = z - inicios[la]
                sobra = linha[:ia] + linha[iz:]
                corte = trecho_linhas(la, la + 1) if MARCADOR_SO.match(sobra) else (a, z)
                saida.append({"rotulo": "Converter seleção em tarefa", "tarefas": [{"titulo": titulo, "descricao": ""}],
                              "trecho": corte})
            return saida
        bloco = linhas[la:lz + 1]
        corte = trecho_linhas(la, lz + 1)
        t = tarefa(bloco)
        if t:
            saida.append({"rotulo": "Converter seleção em uma tarefa", "tarefas": [t], "trecho": corte})
        varias = [x for x in (tarefa(g) for g in grupos(bloco)) if x]
        if len(varias) > 1:
            saida.append({"rotulo": f"Uma tarefa por item ({len(varias)})", "tarefas": varias, "trecho": corte})
        return saida
    if linha_clicada is None or linha_clicada >= len(linhas) or not linhas[linha_clicada].strip():
        return saida
    i = linha_clicada
    ini, fim = bloco_item(linhas, i)
    t = tarefa(linhas[ini:fim])
    if t:
        subitens = fim - ini - 1
        rotulo = "Converter item em tarefa" if ITEM.match(linhas[i]) else "Converter linha em tarefa"
        if subitens:
            rotulo += f" (com {subitens} subite{'m' if subitens == 1 else 'ns'})"
        saida.append({"rotulo": rotulo, "tarefas": [t], "trecho": trecho_linhas(ini, fim)})
    lista = bloco_lista(linhas, i)
    if lista:
        li, lf = lista
        varias = [x for x in (tarefa(g) for g in grupos(linhas[li:lf])) if x]
        if len(varias) > 1 or (varias and li != i):
            abaixo = not ITEM.match(linhas[i])
            rotulo = f"Converter a lista {'abaixo ' if abaixo else ''}em tarefas ({len(varias)})"
            saida.append({"rotulo": rotulo, "tarefas": varias, "trecho": trecho_linhas(li, lf)})
    return saida
