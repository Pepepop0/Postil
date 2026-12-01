"""Tarefas: repetição, conclusão e persistência no .tarefas.json."""

from __future__ import annotations

import json

import pytest

import tarefas

HOJE = "2026-11-30"  # segunda-feira
R = tarefas.Tarefas.repete_em


@pytest.fixture(autouse=True)
def hoje_fixo(monkeypatch):
    monkeypatch.setattr(tarefas, "hoje", lambda: HOJE)


def test_repete_diario_so_a_partir_da_data():
    t = {"repetir": "diario", "data": HOJE}
    assert R(t, "2026-12-01")
    assert not R(t, "2026-11-29")


def test_repete_dias_uteis():
    t = {"repetir": "uteis", "data": HOJE}
    assert R(t, "2026-12-04")  # sexta
    assert not R(t, "2026-12-05")  # sábado
    assert not R(t, "2026-12-06")  # domingo


def test_repete_semanal_e_mensal():
    assert R({"repetir": "semanal", "data": HOJE}, "2026-12-07")
    assert not R({"repetir": "semanal", "data": HOJE}, "2026-12-08")
    assert R({"repetir": "mensal", "data": "2026-11-15"}, "2026-12-15")
    assert not R({"repetir": "mensal", "data": "2026-11-15"}, "2026-12-16")


def test_sem_repeticao():
    assert not R({}, HOJE)


def test_horarios_sem_repetidos_e_em_ordem():
    t = {"hora": "12:00", "lembretes": ["12:00", "08:30", None, ""]}
    assert tarefas.Tarefas.horarios(t) == ["08:30", "12:00"]


@pytest.fixture
def lista(armazem):
    return tarefas.Tarefas(armazem)


def test_adicionar_grava_no_arquivo(lista, armazem):
    t = lista.adicionar({"titulo": "  Ligar  ", "data": HOJE, "prioridade": 1})
    assert t["titulo"] == "Ligar"
    gravado = json.loads((armazem.dir / ".tarefas.json").read_text(encoding="utf-8"))
    assert [x["id"] for x in gravado["tarefas"]] == [t["id"]]


def test_titulo_padrao(lista):
    assert lista.adicionar({})["titulo"] == "Nova tarefa"


def test_repetida_sem_data_comeca_hoje_se_hoje_vale(lista):
    t = lista.adicionar({"titulo": "X", "repetir": "uteis"})  # hoje é segunda
    assert t["data"] == HOJE


def test_repetida_sem_data_pula_para_o_proximo_dia_valido(lista, monkeypatch):
    monkeypatch.setattr(tarefas, "hoje", lambda: "2026-12-05")  # sábado
    t = lista.adicionar({"titulo": "X", "repetir": "uteis"})
    assert t["data"] == "2026-12-07"


def test_concluir_repetida_avanca_a_data(lista):
    t = lista.adicionar({"titulo": "X", "repetir": "uteis", "data": "2026-12-04"})  # sexta
    t2, proxima = lista.concluir(t["id"])
    assert proxima == "2026-12-07"  # pula o fim de semana
    assert t2["feita"] is False


def test_concluir_e_desfazer(lista):
    t = lista.adicionar({"titulo": "X"})
    t2, proxima = lista.concluir(t["id"])
    assert proxima is None
    assert t2["feita"] is True and "feitaEm" in t2
    t3, _ = lista.concluir(t["id"], feita=False)
    assert t3["feita"] is False and "feitaEm" not in t3


def test_apagar_sem_descricao_some_e_desfaz(lista):
    t = lista.adicionar({"titulo": "X"})
    como, desfazer = lista.apagar(t["id"])
    assert como == "apagada"
    assert lista.tarefa(t["id"]) is None
    desfazer()
    assert lista.tarefa(t["id"]) is not None


def test_apagar_com_descricao_vai_para_o_arquivo(lista, armazem):
    t = lista.adicionar({"titulo": "X", "descricao": "detalhes"})
    como, _ = lista.apagar(t["id"])
    assert como == "arquivada"
    armazem.carregar()
    assert armazem.meta["arquivo"][-1]["tarefa"]["id"] == t["id"]


def test_arquivo_corrompido_vira_lista_vazia(armazem):
    (armazem.dir / ".tarefas.json").write_text("{não é json", encoding="utf-8")
    assert tarefas.Tarefas(armazem).lista == []
