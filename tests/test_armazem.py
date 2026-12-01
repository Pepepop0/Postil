"""Notas em disco: criar, renomear, cor/fixada, apagar e arquivar (com desfazer)."""

from __future__ import annotations

import json

import pytest

import armazem as modulo


@pytest.mark.parametrize(
    ("linha", "esperado"),
    [
        ("## Título", "Título"),
        ("- [x] feito", "feito"),
        ("1. item", "item"),
        ("> citação", "citação"),
        ("**negrito** e `código`", "negrito e código"),
        ("[texto](https://x)", "texto"),
        ("![](a.png)", "🖼 imagem"),
        ("| a | b |", "a · b"),
    ],
)
def test_sem_markdown(linha, esperado):
    assert modulo.sem_markdown(linha) == esperado


def test_limpar_titulo_tira_barras_e_pontos_iniciais():
    assert modulo.limpar_titulo("../a/b") == "a b"
    assert modulo.limpar_titulo("x" * 200) == "x" * 80


def test_normalizar():
    assert modulo.normalizar("Ação É") == "acao e"


def meta(a):
    return json.loads((a.dir / ".notas.json").read_text(encoding="utf-8"))


def test_criar_com_nome_livre(armazem):
    n1 = armazem.criar("Ideias", "um")
    n2 = armazem.criar("Ideias", "dois")
    assert (n1, n2) == ("Ideias.md", "Ideias (2).md")
    assert armazem.ler(n2) == "dois"


def test_cor_e_fixada_vao_para_o_notas_json(armazem):
    n = armazem.criar("X", "texto")
    armazem.definir_cor(n, "azul")
    assert armazem.alternar_fixada(n) is True
    assert meta(armazem)["notas"][n]["cor"] == "azul"
    assert meta(armazem)["notas"][n]["fixada"] is True
    assert armazem.alternar_fixada(n) is False


def test_renomear_leva_os_metadados(armazem):
    n = armazem.criar("Velho", "texto", cor="verde")
    novo = armazem.renomear(n, "Novo")
    assert novo == "Novo.md"
    assert (armazem.dir / "Novo.md").exists()
    assert not (armazem.dir / "Velho.md").exists()
    assert meta(armazem)["notas"]["Novo.md"]["cor"] == "verde"


def test_apagar_vazia_some_e_desfaz(armazem):
    n = armazem.criar("Vazia", "")
    como, desfazer = armazem.apagar(n)
    assert como == "apagada"
    assert not armazem.caminho(n).exists()
    desfazer()
    assert armazem.caminho(n).exists()


def test_apagar_com_texto_arquiva_e_desfaz(armazem):
    n = armazem.criar("Guardar", "conteúdo", cor="rosa")
    como, desfazer = armazem.apagar(n)
    assert como == "arquivada"
    assert not armazem.caminho(n).exists()
    assert (armazem.dir / ".arquivo" / "Guardar.md").exists()
    assert meta(armazem)["arquivo"][0]["cor"] == "rosa"
    desfazer()
    assert armazem.ler("Guardar.md") == "conteúdo"
    assert meta(armazem)["arquivo"] == []
    assert meta(armazem)["notas"]["Guardar.md"]["cor"] == "rosa"


def test_aceita_tabelas_vazias_do_noctalia(armazem):
    # o codificador de JSON do Noctalia grava tabela vazia como []
    (armazem.dir / ".notas.json").write_text('{"notas": [], "rotulos": [], "arquivo": {}}', encoding="utf-8")
    armazem.carregar()
    assert armazem.meta["notas"] == {} and armazem.meta["arquivo"] == []
