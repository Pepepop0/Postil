"""Linguagem natural das tarefas (tarefas.interpretar), com "hoje" fixo numa segunda."""

from __future__ import annotations

import pytest

import tarefas

HOJE = "2026-11-30"  # segunda-feira


@pytest.fixture(autouse=True)
def hoje_fixo(monkeypatch):
    monkeypatch.setattr(tarefas, "hoje", lambda: HOJE)


def test_exemplo_do_readme():
    r = tarefas.interpretar("Ligar pro João amanhã 15h p1 #vermelho")
    assert r["titulo"] == "Ligar pro João"
    assert r["data"] == "2026-12-01"
    assert r["hora"] == "15:00"
    assert r["prioridade"] == 1
    assert r["cor"] == "vermelho"


def test_sem_nada_especial_fica_so_o_titulo():
    r = tarefas.interpretar("Comprar pão")
    assert r == {"titulo": "Comprar pão", "prioridade": 4}


@pytest.mark.parametrize(
    ("texto", "data"),
    [
        ("X hoje", "2026-11-30"),
        ("X hj", "2026-11-30"),
        ("X amanhã", "2026-12-01"),
        ("X depois de amanhã", "2026-12-02"),
        ("X sexta", "2026-12-04"),
        ("X sexta-feira", "2026-12-04"),
        ("X segunda", "2026-11-30"),  # hoje é segunda: fica hoje
        ("X domingo", "2026-12-06"),
        ("X fim de semana", "2026-12-05"),
        ("X fds", "2026-12-05"),
        ("X próxima semana", "2026-12-07"),
        ("X em 3 dias", "2026-12-03"),
        ("X daqui a 2 semanas", "2026-12-14"),
        ("X 25/12/2026", "2026-12-25"),
        ("X 01-02-27", "2027-02-01"),
    ],
)
def test_datas(texto, data):
    r = tarefas.interpretar(texto)
    assert r["data"] == data
    assert r["titulo"] == "X"


@pytest.mark.parametrize(
    ("texto", "hora"),
    [
        ("X hoje 15h", "15:00"),
        ("X hoje 15h30", "15:30"),
        ("X hoje 15:30", "15:30"),
        ("X hoje às 9", "09:00"),
        ("X hoje @ 9", "09:00"),
    ],
)
def test_horas(texto, hora):
    r = tarefas.interpretar(texto)
    assert r["hora"] == hora
    assert r["titulo"] == "X"


def test_hora_invalida_nao_e_hora():
    r = tarefas.interpretar("X hoje 25h")
    assert "hora" not in r
    assert r["titulo"] == "X 25h"


def test_varios_lembretes():
    r = tarefas.interpretar("Tomar remédio hoje às 10h e 12h")
    assert r["titulo"] == "Tomar remédio"
    assert r["hora"] == "10:00"
    assert r["lembretes"] == ["10:00", "12:00"]


@pytest.mark.parametrize(
    ("texto", "repetir"),
    [
        ("X todo dia", "diario"),
        ("X diariamente", "diario"),
        ("X dias úteis", "uteis"),
        ("X todos os dias úteis", "uteis"),
        ("X toda semana", "semanal"),
        ("X todo mês", "mensal"),
        ("X mensalmente", "mensal"),
    ],
)
def test_repeticao(texto, repetir):
    r = tarefas.interpretar(texto)
    assert r["repetir"] == repetir
    assert r["titulo"] == "X"


def test_toda_segunda_marca_o_dia():
    r = tarefas.interpretar("Academia toda segunda 7h")
    assert r == {"titulo": "Academia", "prioridade": 4, "repetir": "semanal", "data": HOJE, "hora": "07:00"}


@pytest.mark.parametrize("p", ["p1", "p2", "p3", "p4", "!2"])
def test_prioridade(p):
    assert tarefas.interpretar(f"X {p}")["prioridade"] == int(p[1])


def test_cor_em_ingles_e_cor_desconhecida():
    assert tarefas.interpretar("X #red")["cor"] == "vermelho"
    r = tarefas.interpretar("X #inexistente")
    assert "cor" not in r
    assert r["titulo"] == "X #inexistente"


def test_cor_pelo_nome_dado():
    class ArmazemFalso:
        meta = {"rotulos": {"azul": "Trabalho"}}

    assert tarefas.interpretar("X #trabalho", ArmazemFalso())["cor"] == "azul"


def test_semana_comeca_no_domingo():
    # 1 = domingo … 7 = sábado, como no datas.luau
    assert tarefas._semana("2026-11-29") == 1
    assert tarefas._semana("2026-11-30") == 2
    assert tarefas._semana("2026-12-05") == 7
