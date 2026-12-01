"""Durações do Jira, tabelas Markdown e texto → tarefa."""

from __future__ import annotations

import pytest

import converter
import jira_api
import tabelas


@pytest.mark.parametrize(
    ("texto", "segundos"),
    [
        ("1h30", 5400),
        ("1h 30m", 5400),
        ("1.5h", 5400),
        ("1,5h", 5400),
        ("90m", 5400),
        ("90", 5400),  # só número = minutos
        ("1:30", 5400),
        ("2d", 2 * 8 * 3600),  # dia de trabalho = 8h
        ("", None),
        ("abc", None),
        ("0h", None),
    ],
)
def test_ler_duracao(texto, segundos):
    assert jira_api.ler_duracao(texto) == segundos


@pytest.mark.parametrize(
    ("seg", "texto"),
    [(None, "—"), (0, "0m"), (30, "1m"), (3600, "1h"), (5400, "1h 30m")],
)
def test_formatar_duracao(seg, texto):
    assert jira_api.formatar_duracao(seg) == texto


@pytest.mark.parametrize(("seg", "texto"), [(0, ""), (5400, "1h30"), (3599, "1h"), (1800, "30m")])
def test_horas_curtas(seg, texto):
    assert jira_api.horas_curtas(seg) == texto


def test_tabela_alinha_colunas_e_respeita_o_separador():
    saida = tabelas.formatar(["|a|bb|", "|-|:-:|", "|ccc|d|"])
    assert saida == ["| a   | bb  |", "| --- | :-: |", "| ccc |  d  |"]


def test_tabela_completa_celulas_que_faltam():
    saida = tabelas.formatar(["| a | b | c |", "| 1 |"])
    assert all(linha.count("|") == 4 for linha in saida)


def test_tabela_bloco():
    linhas = ["texto", "| a |", "| b |", "", "| c |"]
    assert tabelas.bloco(linhas, 2) == (1, 3)


def test_converter_item_com_subitens():
    t = converter.tarefa(["- [ ] Comprar pão", "  - integral", "  - 2 un", ""])
    assert t == {"titulo": "Comprar pão", "descricao": "- integral\n- 2 un"}


def test_converter_vazio():
    assert converter.tarefa(["", "  "]) is None


def test_grupos_por_nivel():
    linhas = ["- a", "  - a1", "- b"]
    assert converter.grupos(linhas) == [["- a", "  - a1"], ["- b"]]
