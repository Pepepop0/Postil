"""Tarefas, iguais às do plugin (store.luau e quickadd.luau).

Ficam em .tarefas.json na pasta das notas ({versao, tarefas: [...]}). Cada
tarefa: id, titulo, descricao, prioridade (1–4), data "AAAA-MM-DD", hora
"HH:MM", lembretes ["HH:MM"…], repetir (diario/uteis/semanal/mensal), evento,
cor, feita, feitaEm, criada. Uma tarefa que repete, ao ser concluída, pula para
a próxima ocorrência. Apagar uma tarefa com descrição a manda para as notas
antigas (o "arquivo" do .notas.json).
"""

from __future__ import annotations

import datetime as dt
import json
import os
import random
import re
import time
import unicodedata

from armazem import CORES, Armazem
from comum import cabecalho_data, hoje

ARQUIVO = ".tarefas.json"
REPETICOES = [("diario", "Todo dia"), ("uteis", "Dias úteis"), ("semanal", "Toda semana"), ("mensal", "Todo mês")]
NOME_REPETICAO = dict(REPETICOES)
VISOES = [
    ("hoje", "Hoje", "starred-symbolic"),
    ("agenda", "Agenda de hoje", "alarm-symbolic"),
    ("embreve", "Em breve", "x-office-calendar-symbolic"),
    ("todas", "Todas", "view-list-symbolic"),
    ("concluidas", "Concluídas", "object-select-symbolic"),
]


def _novo_id() -> str:
    return f"{int(time.time()):x}{random.randint(0, 0xFFFF):04x}"


def _somar(d: str, dias: int) -> str:
    return (dt.date.fromisoformat(d) + dt.timedelta(days=dias)).isoformat()


def _semana(d: str) -> int:
    """1 = domingo … 7 = sábado (como o datas.luau)."""
    return (dt.date.fromisoformat(d).weekday() + 1) % 7 + 1


def _proximo_dia(wday: int, a_partir: str | None = None) -> str:
    base = a_partir or hoje()
    return _somar(base, (wday - _semana(base)) % 7)


class Tarefas:
    def __init__(self, armazem: Armazem) -> None:
        self.armazem = armazem
        self.lista: list[dict] = []
        self.carregar()

    @property
    def caminho(self):
        return self.armazem.dir / ARQUIVO

    def carregar(self) -> None:
        try:
            d = json.loads(self.caminho.read_text(encoding="utf-8"))
            lista = d.get("tarefas") if isinstance(d, dict) else None
        except (OSError, ValueError):
            lista = None
        self.lista = [t for t in lista if isinstance(t, dict)] if isinstance(lista, list) else []

    def salvar(self) -> None:
        temporario = self.caminho.with_name(ARQUIVO + ".tmp")
        temporario.write_text(json.dumps({"versao": 1, "tarefas": self.lista}, ensure_ascii=False), encoding="utf-8")
        os.replace(temporario, self.caminho)

    def tarefa(self, id_: str) -> dict | None:
        return next((t for t in self.lista if t.get("id") == id_), None)

    # ── tempo ───────────────────────────────────────────────────

    @staticmethod
    def repete_em(t: dict, dia: str) -> bool:
        r = t.get("repetir")
        if not r:
            return False
        base = t.get("data") or dia
        if dia < base:
            return False
        if r == "diario":
            return True
        if r == "uteis":
            return 2 <= _semana(dia) <= 6
        if r == "semanal":
            return _semana(dia) == _semana(base)
        if r == "mensal":
            return dia[8:10] == base[8:10]
        return False

    def proxima(self, t: dict, dia: str) -> str:
        d = dia
        for _ in range(400):
            d = _somar(d, 1)
            if self.repete_em(t, d):
                return d
        return _somar(dia, 1)

    def data_efetiva(self, t: dict) -> str | None:
        """Tarefa que repete e ficou para trás volta para hoje se hoje é dia dela."""
        h = hoje()
        d = t.get("data")
        if t.get("repetir") and d and d < h and self.repete_em(t, h):
            return h
        return d

    @staticmethod
    def horarios(t: dict) -> list[str]:
        vistos = []
        for h in [t.get("hora")] + list(t.get("lembretes") or []):
            if isinstance(h, str) and h and h not in vistos:
                vistos.append(h)
        return sorted(vistos)

    @staticmethod
    def evento_passado(t: dict) -> bool:
        return t.get("evento") is True and not t.get("repetir") and bool(t.get("data")) and t["data"] < hoje()

    # ── mudanças ────────────────────────────────────────────────

    def adicionar(self, dados: dict) -> dict:
        self.carregar()
        t = {
            "id": _novo_id(), "titulo": (dados.get("titulo") or "").strip() or "Nova tarefa",
            "descricao": dados.get("descricao") or "", "prioridade": dados.get("prioridade") or 4,
            "feita": False, "criada": int(time.time()),
        }
        for chave in ("data", "hora", "cor", "repetir"):
            if dados.get(chave):
                t[chave] = dados[chave]
        if dados.get("lembretes"):
            t["lembretes"] = dados["lembretes"]
        if dados.get("evento"):
            t["evento"] = True
        if t.get("repetir") and not t.get("data"):
            h = hoje()
            t["data"] = h
            if not self.repete_em(t, h):
                t["data"] = self.proxima(t, h)
        self.lista.append(t)
        self.salvar()
        return t

    def atualizar(self, id_: str, **campos) -> dict | None:
        """None limpa o campo (data, hora, cor, lembretes, repetir, evento)."""
        self.carregar()
        t = self.tarefa(id_)
        if t is None:
            return None
        for chave, valor in campos.items():
            if valor is None or valor is False and chave in ("data", "hora", "cor", "lembretes", "repetir", "evento", "feitaEm"):
                t.pop(chave, None)
            else:
                t[chave] = valor
        self.salvar()
        return t

    def concluir(self, id_: str, feita: bool = True):
        """Devolve (tarefa, próxima data) — a próxima só quando ela repete."""
        self.carregar()
        t = self.tarefa(id_)
        if t is None:
            return None, None
        if feita and t.get("repetir"):
            h = hoje()
            base = max(self.data_efetiva(t) or h, h)
            t["data"] = self.proxima(t, base)
            t["ultimaConclusao"] = int(time.time())
            t["feita"] = False
            t.pop("feitaEm", None)
            self.salvar()
            return t, t["data"]
        t["feita"] = feita
        if feita:
            t["feitaEm"] = int(time.time())
        else:
            t.pop("feitaEm", None)
        self.salvar()
        return t, None

    def apagar(self, id_: str):
        """Sem descrição some; com descrição vai para as notas antigas.
        Devolve ("apagada" | "arquivada", função que desfaz)."""
        self.carregar()
        t = self.tarefa(id_)
        if t is None:
            return None, lambda: None
        posicao = self.lista.index(t)
        self.lista.remove(t)
        item = None
        if (t.get("descricao") or "").strip():
            self.armazem.carregar()
            item = {"id": _novo_id(), "tipo": "tarefa", "tarefa": t, "titulo": t.get("titulo", ""),
                    "subtitulo": " · ".join(l.strip() for l in t["descricao"].splitlines() if l.strip())[:240],
                    "em": int(time.time())}
            if t.get("cor"):
                item["cor"] = t["cor"]
            self.armazem.meta["arquivo"].append(item)
            self.armazem.salvar_meta()
        self.salvar()

        def desfazer():
            if item is not None:
                from arquivo import restaurar
                restaurar(self.armazem, self, item["id"])
            else:
                self.carregar()
                self.lista.insert(min(posicao, len(self.lista)), t)
                self.salvar()
        return ("arquivada" if item else "apagada"), desfazer

    # ── visões ──────────────────────────────────────────────────

    def _ordem(self, t: dict):
        return (self.data_efetiva(t) or "9999", t.get("hora") or "99", t.get("prioridade") or 4, t.get("criada") or 0)

    def visao(self, nome: str, concluidas_em_hoje: bool = True) -> list[dict]:
        """Grupos: [{titulo, cor, tarefas, feitas}] (só os que têm tarefas)."""
        self.carregar()
        h = hoje()
        pendentes = sorted((t for t in self.lista if not t.get("feita") and not self.evento_passado(t)), key=self._ordem)
        feitas = sorted((t for t in self.lista if t.get("feita")), key=lambda t: -(t.get("feitaEm") or 0))
        eventos = [t for t in self.lista if not t.get("feita") and self.evento_passado(t)]
        grupos: list[dict] = []

        def grupo(titulo, cor=None, feitas_=False):
            g = {"titulo": titulo, "cor": cor, "tarefas": [], "feitas": feitas_}
            grupos.append(g)
            return g

        if nome == "hoje":
            atrasadas, de_hoje = grupo("Atrasadas", "#f0606a"), grupo("Hoje")
            for t in pendentes:
                d = self.data_efetiva(t)
                if d and d < h:
                    atrasadas["tarefas"].append(t)
                elif d == h:
                    de_hoje["tarefas"].append(t)
            if concluidas_em_hoje:
                g = grupo("Concluídas hoje", feitas_=True)
                g["tarefas"] = [t for t in feitas if t.get("feitaEm") and dt.date.fromtimestamp(t["feitaEm"]).isoformat() == h]
        elif nome == "embreve":
            por_data: dict[str, dict] = {}
            for t in pendentes:
                d = self.data_efetiva(t)
                if d and d > h:
                    if d not in por_data:
                        por_data[d] = grupo(cabecalho_data(d))
                    por_data[d]["tarefas"].append(t)
        elif nome == "agenda":
            agora = time.strftime("%H:%M")
            itens = []
            for t in pendentes:
                if self.data_efetiva(t) == h:
                    hs = self.horarios(t)
                    if hs:
                        prox = next((x for x in hs if x >= agora), None)
                        itens.append((prox is None, prox or hs[-1], t))
            itens.sort(key=lambda x: (x[0], x[1]))
            por_hora: dict[str, dict] = {}
            for passou, hora, t in itens:
                chave = "passou" if passou else hora
                if chave not in por_hora:
                    por_hora[chave] = grupo("Já passou" if passou else hora, None if passou else "#5aa6ff")
                por_hora[chave]["tarefas"].append(t)
        elif nome == "todas":
            atrasadas, de_hoje, proximas, sem = grupo("Atrasadas", "#f0606a"), grupo("Hoje"), grupo("Próximos dias"), grupo("Sem data")
            for t in pendentes:
                d = self.data_efetiva(t)
                (sem if d is None else atrasadas if d < h else de_hoje if d == h else proximas)["tarefas"].append(t)
        elif nome == "concluidas":
            grupo("Concluídas", feitas_=True)["tarefas"] = feitas
            grupo("Eventos passados", feitas_=True)["tarefas"] = eventos
        return [g for g in grupos if g["tarefas"]]

    def contar(self, nome: str) -> int:
        if nome == "hoje":
            h = hoje()
            return sum(1 for t in self.lista if not t.get("feita") and not self.evento_passado(t)
                       and self.data_efetiva(t) and self.data_efetiva(t) <= h)
        if nome == "todas":
            return sum(1 for t in self.lista if not t.get("feita") and not self.evento_passado(t))
        return sum(len(g["tarefas"]) for g in self.visao(nome, False))


# ── captura rápida (quickadd.luau) ──────────────────────────────

DIAS_SEMANA = {"domingo": 1, "dom": 1, "segunda": 2, "seg": 2, "segunda-feira": 2, "terca": 3, "ter": 3, "terca-feira": 3,
               "quarta": 4, "qua": 4, "quarta-feira": 4, "quinta": 5, "qui": 5, "quinta-feira": 5,
               "sexta": 6, "sex": 6, "sexta-feira": 6, "sabado": 7, "sab": 7}
CORES_INGLES = {"red": "vermelho", "orange": "laranja", "yellow": "amarelo", "green": "verde", "blue": "azul",
                "purple": "roxo", "pink": "rosa", "gray": "cinza", "grey": "cinza"}
IDS_CORES = {c[0] for c in CORES}


def _norm(p: str) -> str:
    s = unicodedata.normalize("NFD", p.lower())
    s = "".join(c for c in s if unicodedata.category(c) != "Mn")
    return re.sub(r"[.,;!?]+$", "", s)


def _hora(h, m=0) -> str | None:
    h, m = int(h), int(m)
    return f"{h:02d}:{m:02d}" if h <= 23 and m <= 59 else None


def _ler_hora(p: str) -> str | None:
    for padrao in (r"^(\d\d?)h(\d\d)$", r"^(\d\d?)h$", r"^(\d\d?):(\d\d)$"):
        m = re.match(padrao, p)
        if m:
            return _hora(*m.groups())
    return None


def _ler_data(p: str) -> str | None:
    m = re.match(r"^(\d\d?)[/-](\d\d?)(?:[/-](\d{2,4}))?$", p)
    if not m:
        return None
    d, mes, a = int(m.group(1)), int(m.group(2)), m.group(3)
    ano = int(a) if a else dt.date.today().year
    if ano < 100:
        ano += 2000
    try:
        alvo = dt.date(ano, mes, d)
    except ValueError:
        return None
    if a is None and alvo < dt.date.today():
        try:
            alvo = dt.date(ano + 1, mes, d)
        except ValueError:
            return None
    return alvo.isoformat()


def interpretar(texto: str, armazem: Armazem | None = None) -> dict:
    """"Ligar pro João amanhã 15h p1 #vermelho" → título, data, hora, prioridade, cor…"""
    palavras = (texto or "").split()
    norm = [_norm(p) for p in palavras]
    usado = set()
    r: dict = {"prioridade": 4}
    h = hoje()
    horas: list[str] = []
    ultimo_hora = False
    i = 0

    def em(k):
        return norm[k] if k < len(norm) else None

    while i < len(palavras):
        p, p2, p3 = em(i), em(i + 1), em(i + 2)
        consumiu = 0
        era_hora = False
        if p in ("todo", "todos", "toda", "todas") and p2 is not None:
            j = i + 1
            if em(j) in ("os", "as"):
                j += 1
            a, b = em(j), em(j + 1)
            if a in ("dia", "dias") and b in ("util", "uteis"):
                r["repetir"], consumiu = "uteis", j + 2 - i
            elif a in ("dia", "dias"):
                r["repetir"], consumiu = "diario", j + 1 - i
            elif a in ("semana", "semanas"):
                r["repetir"], consumiu = "semanal", j + 1 - i
            elif a in ("mes", "meses"):
                r["repetir"], consumiu = "mensal", j + 1 - i
            elif a in DIAS_SEMANA:
                r["repetir"], r["data"], consumiu = "semanal", _proximo_dia(DIAS_SEMANA[a]), j + 1 - i
        elif p in ("diariamente", "diario"):
            r["repetir"], consumiu = "diario", 1
        elif p in ("semanalmente", "semanal"):
            r["repetir"], consumiu = "semanal", 1
        elif p in ("mensalmente", "mensal"):
            r["repetir"], consumiu = "mensal", 1
        elif p in ("dias", "dia") and p2 in ("uteis", "util"):
            r["repetir"], consumiu = "uteis", 2
        elif p == "e" and ultimo_hora and p2 is not None and (_ler_hora(p2) or (p2.isdigit() and int(p2) <= 23 and horas)):
            horas.append(_ler_hora(p2) or _hora(p2))
            consumiu, era_hora = 2, True
        elif re.fullmatch(r"[p!][1-4]", p):
            r["prioridade"], consumiu = int(p[1]), 1
        elif p.startswith("#") and len(p) > 1:
            nome = CORES_INGLES.get(p[1:], p[1:])
            cor = None
            if armazem is not None:
                alvo = _norm(palavras[i][1:])
                cor = next((c for c, rot in armazem.meta.get("rotulos", {}).items() if rot and _norm(str(rot)) == alvo), None)
            cor = cor or (nome if nome in IDS_CORES else None)
            if cor:
                r["cor"], consumiu = cor, 1
        elif p in ("hoje", "hj"):
            r["data"], consumiu = h, 1
        elif p == "depois" and p2 == "de" and p3 in ("amanha", "amn"):
            r["data"], consumiu = _somar(h, 2), 3
        elif p in ("amanha", "amn"):
            r["data"], consumiu = _somar(h, 1), 1
        elif p in ("proxima", "prox") and p2 == "semana":
            r["data"], consumiu = _proximo_dia(2, _somar(h, 1)), 2
        elif p == "fim" and p2 == "de" and p3 == "semana":
            r["data"], consumiu = _proximo_dia(7), 3
        elif p == "fds":
            r["data"], consumiu = _proximo_dia(7), 1
        elif p in ("em", "daqui") and p2 is not None:
            j = i + 1
            if p == "daqui" and em(j) == "a":
                j += 1
            n, unidade = em(j), em(j + 1)
            if n and n.isdigit() and unidade:
                passo = 1 if unidade.startswith("dia") else 7 if unidade.startswith("semana") else 30 if unidade.startswith("mes") else None
                if passo:
                    r["data"], consumiu = _somar(h, int(n) * passo), j + 2 - i
        elif p == "dia" and p2 and p2.isdigit() and 1 <= int(p2) <= 31:
            hoje_d = dt.date.today()
            a, m = hoje_d.year, hoje_d.month
            for _ in range(13):
                try:
                    alvo = dt.date(a, m, int(p2))
                    if alvo >= hoje_d:
                        r["data"], consumiu = alvo.isoformat(), 2
                        break
                except ValueError:
                    pass
                m += 1
                if m > 12:
                    m, a = 1, a + 1
        elif p in DIAS_SEMANA:
            r["data"], consumiu = _proximo_dia(DIAS_SEMANA[p]), 1
        elif _ler_data(p):
            r["data"], consumiu = _ler_data(p), 1
        elif p in ("as", "@") and p2 is not None and _ler_hora(p2):
            horas.append(_ler_hora(p2))
            consumiu, era_hora = 2, True
        elif (palavras[i].lower() == "às" or p == "@") and p2 and p2.isdigit() and int(p2) <= 23:
            horas.append(_hora(p2))
            consumiu, era_hora = 2, True
        elif _ler_hora(p):
            horas.append(_ler_hora(p))
            consumiu, era_hora = 1, True
        ultimo_hora = era_hora
        if consumiu:
            usado.update(range(i, i + consumiu))
            i += consumiu
        else:
            i += 1
    horas = sorted(x for x in horas if x)
    if horas:
        r["hora"] = horas[0]
        if len(horas) > 1:
            r["lembretes"] = horas
    if r.get("hora") and not r.get("data") and not r.get("repetir"):
        r["data"] = h if time.strftime("%H:%M") <= horas[-1] else _somar(h, 1)
    r["titulo"] = " ".join(p for k, p in enumerate(palavras) if k not in usado)
    return r
