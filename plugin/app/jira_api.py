"""Jira, igual ao do plugin (jira.luau): mesma configuração, mesmos filtros e a
mesma chave no chaveiro do sistema (secret-tool, service noctalia-jira).

As chamadas rodam numa thread e devolvem o resultado na thread da interface
(GLib.idle_add): `api.buscar_filtro("sprint", lambda lista, erro: ...)`.
"""

from __future__ import annotations

import base64
import datetime as dt
import json
import re
import subprocess
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

from gi.repository import GLib

from armazem import ESTADO, ler_config

DADOS = ESTADO / "noctalia/plugins/data/pedro/notas-rapidas"
CAMPOS = "summary,status,priority,issuetype,assignee,updated,timespent,timeoriginalestimate,timeestimate,project,parent"
FILTROS = [
    ("sprint", "Minha sprint", "sprint in openSprints() AND (assignee = currentUser() OR reporter = currentUser() OR watcher = currentUser()) ORDER BY priority DESC, updated DESC"),
    ("minhas", "Atribuídas", "assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC"),
    ("andamento", "Em andamento", 'assignee = currentUser() AND statusCategory = "In Progress" ORDER BY updated DESC'),
    ("apontei", "Apontei", "worklogAuthor = currentUser() AND worklogDate >= startOfWeek() ORDER BY updated DESC"),
    ("reportadas", "Reportadas", "reporter = currentUser() AND statusCategory != Done ORDER BY updated DESC"),
    ("recentes", "Recentes", "issuekey in issueHistory() ORDER BY lastViewed DESC"),
]
DIAS_CURTOS = ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"]


def ler_duracao(texto: str) -> int | None:
    """"1h30", "1h 30m", "1.5h", "90m", "90" (minutos), "1:30", "2d" → segundos."""
    s = (texto or "").strip().lower().replace(",", ".")
    if not s:
        return None
    m = re.fullmatch(r"(\d+):(\d\d)", s)
    if m:
        return int(m.group(1)) * 3600 + int(m.group(2)) * 60
    if s.isdigit():
        return int(s) * 60
    total, achou = 0.0, False
    for n, u in re.findall(r"(\d+\.?\d*)\s*([dhm])", s):
        total += float(n) * {"d": 8 * 3600, "h": 3600, "m": 60}[u]
        achou = True
    resto = re.search(r"h\s*(\d+)$", s)
    if resto:
        total += int(resto.group(1)) * 60
    return int(round(total)) if achou and total > 0 else None


def formatar_duracao(seg) -> str:
    if seg is None:
        return "—"
    seg = int(round(seg))
    h, m = seg // 3600, (seg % 3600) // 60
    if h and m:
        return f"{h}h {m}m"
    return f"{h}h" if h else f"{max(m, 1 if seg > 0 else 0)}m"


def horas_curtas(seg) -> str:
    if not seg or seg <= 0:
        return ""
    h, m = int(seg // 3600), int(round((seg % 3600) / 60))
    if m == 60:
        h, m = h + 1, 0
    if h and m:
        return f"{h}h{m:02d}"
    return f"{h}h" if h else f"{m}m"


def ler_data(iso) -> float | None:
    """"2026-10-27T09:12:34.000-0300" → instante (unix)."""
    if not isinstance(iso, str):
        return None
    try:
        return dt.datetime.strptime(re.sub(r"\.\d+", "", iso), "%Y-%m-%dT%H:%M:%S%z").timestamp()
    except ValueError:
        try:
            return dt.datetime.fromisoformat(iso.replace("Z", "+00:00")).timestamp()
        except ValueError:
            return None


def _texto_adf(no, saida: list) -> None:
    if not isinstance(no, dict):
        return
    if no.get("type") == "text" and no.get("text"):
        saida.append(no["text"])
    elif no.get("type") == "hardBreak":
        saida.append("\n")
    if isinstance(no.get("content"), list):
        for filho in no["content"]:
            _texto_adf(filho, saida)
        if no.get("type") in ("paragraph", "heading", "listItem"):
            saida.append("\n")


def texto_descricao(desc) -> str:
    if isinstance(desc, str):
        return desc
    saida: list[str] = []
    _texto_adf(desc, saida)
    return "".join(saida).strip()


def _normalizar(raw: dict) -> dict:
    f = raw.get("fields") or {}
    st = f.get("status") or {}
    return {
        "key": raw.get("key"), "resumo": f.get("summary") or "", "status": st.get("name") or "",
        "categoria": (st.get("statusCategory") or {}).get("key") or "new",
        "tipo": (f.get("issuetype") or {}).get("name") or "",
        "prioridade": (f.get("priority") or {}).get("name"),
        "responsavel": (f.get("assignee") or {}).get("displayName"),
        "atualizado": ler_data(f.get("updated")), "gasto": f.get("timespent"),
        "estimado": f.get("timeoriginalestimate"), "projeto": (f.get("project") or {}).get("name"),
        "pai": (f.get("parent") or {}).get("key"),
    }


class Jira:
    def __init__(self) -> None:
        self._token: str | None = None
        self._eu: dict | None = None
        self._sprint: tuple | None = None  # (quadro, quando, sprint)
        self.ler_config()

    def ler_config(self) -> None:
        cfg = ler_config()
        url = str(cfg.get("jira_url") or "").strip().rstrip("/")
        if url and not re.match(r"^https?://", url):
            url = "https://" + url
        self.url = url
        self.email = str(cfg.get("jira_email") or "").strip()
        self.cloud = "atlassian.net" in url
        self.versao = "3" if self.cloud else "2"
        auth = cfg.get("jira_auth") or "auto"
        self.auth = ("basic" if self.cloud else "bearer") if auth == "auto" else auth
        self.max = int(cfg.get("jira_max") or 30)
        self.horas_padrao = float(cfg.get("jira_horas_padrao") or 8)
        quadro = str(cfg.get("jira_quadro") or "")
        m = re.search(r"boards/(\d+)", quadro) or re.search(r"rapidView=(\d+)", quadro) or re.fullmatch(r"\s*(\d+)\s*", quadro)
        self.quadro = m.group(1) if m else None
        extras = cfg.get("jira_filtros") if isinstance(cfg.get("jira_filtros"), dict) else {}
        self.filtros = list(FILTROS) + [(f"x:{nome}", nome, jql) for nome, jql in sorted(extras.items())]

    def configurado(self) -> bool:
        return bool(self.url) and (self.auth != "basic" or bool(self.email))

    # ── rede (na thread) ────────────────────────────────────────

    def _chave(self) -> str | None:
        if self._token is None:
            # Com timeout: um chaveiro travado (ou pedindo desbloqueio) não pode prender a thread
            try:
                r = subprocess.run(["secret-tool", "lookup", "service", "noctalia-jira"],
                                   capture_output=True, text=True, timeout=5)
            except (OSError, subprocess.SubprocessError):
                return None
            self._token = r.stdout.strip() or None
        return self._token

    def _requisitar(self, metodo: str, caminho: str, corpo=None):
        if not self.configurado():
            raise RuntimeError("semconfig")
        token = self._chave()
        if not token:
            raise RuntimeError("semchave")
        cab = {"Accept": "application/json"}
        if self.auth == "basic":
            cab["Authorization"] = "Basic " + base64.b64encode(f"{self.email}:{token}".encode()).decode()
        else:
            cab["Authorization"] = "Bearer " + token
        dados = None
        if corpo is not None:
            dados = json.dumps(corpo).encode()
            cab["Content-Type"] = "application/json"
        req = urllib.request.Request(self.url + caminho, data=dados, headers=cab, method=metodo)
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                bruto = r.read()
                return json.loads(bruto) if bruto else {}
        except urllib.error.HTTPError as e:
            if e.code == 401:
                self._token = None
            try:
                corpo_erro = json.loads(e.read() or b"{}")
            except ValueError:
                corpo_erro = {}
            mensagens = {401: "Chave ou e-mail recusados (401). Gere uma chave nova?", 403: "Sem permissão (403)",
                         404: "Não encontrado (404) — confira a URL e a chave do ticket", 429: "Jira pediu para esperar um pouco (429)"}
            if e.code in mensagens:
                raise RuntimeError(mensagens[e.code]) from None
            erros = corpo_erro.get("errorMessages") or list((corpo_erro.get("errors") or {}).values())
            raise RuntimeError(erros[0] if erros else f"Erro {e.code} do Jira") from None
        except urllib.error.URLError:
            raise RuntimeError("Sem conexão com o Jira (VPN ligada? URL certa?)") from None

    def _rodar(self, funcao, cb) -> None:
        def trabalho():
            try:
                resultado, erro = funcao(), None
            except Exception as e:  # noqa: BLE001 - a mensagem vai para a interface
                resultado, erro = None, str(e)
            GLib.idle_add(lambda: (cb(resultado, erro), False)[1])
        threading.Thread(target=trabalho, daemon=True).start()

    # ── chamadas ────────────────────────────────────────────────

    def _buscar(self, jql: str, limite: int | None = None) -> list[dict]:
        base = "/rest/api/3/search/jql" if self.cloud else "/rest/api/2/search"
        q = urllib.parse.urlencode({"jql": jql, "fields": CAMPOS, "maxResults": limite or self.max})
        return [_normalizar(x) for x in self._requisitar("GET", f"{base}?{q}").get("issues", [])]

    def sprint_atual(self) -> dict | None:
        """Sprint ativa mais recente do quadro (um quadro pode ter uma antiga que ninguém fechou)."""
        if not self.quadro:
            return None
        if self._sprint and self._sprint[0] == self.quadro and time.time() - self._sprint[1] < 600:
            return self._sprint[2]
        dados = self._requisitar("GET", f"/rest/agile/1.0/board/{self.quadro}/sprint?state=active")
        ativas = sorted(dados.get("values") or [], key=lambda s: s.get("startDate") or "")
        s = ativas[-1] if ativas else None
        futura = False
        if not s:
            # Entre uma sprint fechada e a próxima ser iniciada no quadro, mostra a próxima
            # (planejada) em vez de uma lista vazia.
            dados = self._requisitar("GET", f"/rest/agile/1.0/board/{self.quadro}/sprint?state=future")
            planejadas = sorted(dados.get("values") or [], key=lambda s: (s.get("startDate") or "9999", s.get("id", 0)))
            s = planejadas[0] if planejadas else None
            futura = s is not None
        sprint = {"id": s["id"], "nome": s.get("name", ""), "fim": (s.get("endDate") or "")[:10], "futura": futura} if s else None
        self._sprint = (self.quadro, time.time(), sprint)
        return sprint

    def buscar_filtro(self, id_: str, cb, limite: int | None = None) -> None:
        def f():
            if id_ == "sprint" and self.quadro:
                sprint = self.sprint_atual()
                if not sprint:
                    return []
                return self._buscar(f"sprint = {sprint['id']} AND issuetype not in subTaskIssueTypes() ORDER BY Rank ASC", limite or 100)
            jql = next((j for i, _n, j in self.filtros if i == id_), FILTROS[0][2])
            return self._buscar(jql, limite)
        self._rodar(f, cb)

    def buscar(self, jql: str, cb) -> None:
        self._rodar(lambda: self._buscar(jql), cb)

    def issue(self, key: str, cb) -> None:
        def f():
            q = urllib.parse.quote(key)
            raw = self._requisitar("GET", f"/rest/api/{self.versao}/issue/{q}?fields={urllib.parse.quote(CAMPOS + ',description')}")
            i = _normalizar(raw)
            i["descricao"] = texto_descricao((raw.get("fields") or {}).get("description"))
            wl = self._requisitar("GET", f"/rest/api/{self.versao}/issue/{q}/worklog?maxResults=200").get("worklogs", [])
            i["worklogs"] = sorted(({"autor": (w.get("author") or {}).get("displayName", ""), "segundos": w.get("timeSpentSeconds") or 0,
                                     "inicio": ler_data(w.get("started")), "comentario": texto_descricao(w.get("comment"))} for w in wl),
                                   key=lambda w: -(w["inicio"] or 0))
            return i
        self._rodar(f, cb)

    def eu(self) -> dict:
        if self._eu is None:
            self._eu = self._requisitar("GET", f"/rest/api/{self.versao}/myself")
        return self._eu

    def nome(self, cb) -> None:
        self._rodar(lambda: self.eu().get("displayName"), cb)

    def apontar(self, key: str, segundos: int, dias: list[str], comentario: str, cb) -> None:
        """Um worklog por dia; hoje começa em (agora − duração), outro dia às 9h. cb((ok, erro1), erro)."""
        def f():
            ok, erro1 = 0, None
            for dia in dias:
                if dia == dt.date.today().isoformat():
                    inicio = dt.datetime.now().astimezone() - dt.timedelta(seconds=segundos)
                else:
                    inicio = dt.datetime.fromisoformat(dia + "T09:00:00").astimezone()
                corpo = {"timeSpentSeconds": segundos, "started": inicio.strftime("%Y-%m-%dT%H:%M:%S.000%z")}
                if comentario.strip():
                    corpo["comment"] = ({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": comentario.strip()}]}]}
                                        if self.versao == "3" else comentario.strip())
                try:
                    self._requisitar("POST", f"/rest/api/{self.versao}/issue/{urllib.parse.quote(key)}/worklog", corpo)
                    ok += 1
                except RuntimeError as e:
                    erro1 = erro1 or str(e)
            return ok, erro1
        self._rodar(f, cb)

    # ── jornada e planilha ──────────────────────────────────────

    def jornada(self) -> dict[int, float]:
        """Horas esperadas por dia (0 = segunda … 6 = domingo), como o jornada.json do plugin."""
        j = {i: (self.horas_padrao if i < 5 else 0.0) for i in range(7)}
        try:
            salvo = json.loads((DADOS / "jornada.json").read_text())
            for wday_lua, horas in salvo.items():  # 1 = domingo no plugin
                i = (int(wday_lua) - 2) % 7
                j[i] = float(horas)
        except (OSError, ValueError):
            pass
        return j

    def definir_jornada(self, dia: int, horas: float) -> None:
        try:
            salvo = json.loads((DADOS / "jornada.json").read_text())
        except (OSError, ValueError):
            salvo = {}
        salvo[str((dia + 1) % 7 + 1)] = horas
        (DADOS / "jornada.json").write_text(json.dumps(salvo))

    @staticmethod
    def semana(deslocamento: int = 0) -> list[str]:
        h = dt.date.today()
        segunda = h - dt.timedelta(days=h.weekday()) + dt.timedelta(weeks=deslocamento)
        return [(segunda + dt.timedelta(days=i)).isoformat() for i in range(7)]

    def planilha(self, dias: list[str], cb) -> None:
        """Minhas horas na semana por ticket e dia: {linhas: [{key, resumo, dias, total}], totais, total}."""
        def f():
            eu = self.eu()
            meu = eu.get("accountId") or eu.get("name") or eu.get("key")
            jql = f'worklogAuthor = currentUser() AND worklogDate >= "{dias[0]}" AND worklogDate <= "{dias[-1]}" ORDER BY key ASC'
            base = "/rest/api/3/search/jql" if self.cloud else "/rest/api/2/search"
            issues = self._requisitar("GET", f"{base}?{urllib.parse.urlencode({'jql': jql, 'fields': 'summary', 'maxResults': 100})}").get("issues", [])
            inicio = dt.datetime.fromisoformat(dias[0] + "T00:00:00").astimezone().timestamp()
            fim = inicio + 7 * 86400
            linhas, totais, total = [], {}, 0
            for raw in issues:
                linha = {"key": raw["key"], "resumo": (raw.get("fields") or {}).get("summary") or "", "dias": {}, "total": 0}
                extra = f"&startedAfter={int(inicio * 1000)}&startedBefore={int(fim * 1000)}" if self.cloud else ""
                wl = self._requisitar("GET", f"/rest/api/{self.versao}/issue/{raw['key']}/worklog?maxResults=1000{extra}").get("worklogs", [])
                for w in wl:
                    autor = (w.get("author") or {})
                    t = ler_data(w.get("started"))
                    if (autor.get("accountId") or autor.get("name") or autor.get("key")) == meu and t and inicio <= t < fim:
                        dia = dt.date.fromtimestamp(t).isoformat()
                        seg = w.get("timeSpentSeconds") or 0
                        linha["dias"][dia] = linha["dias"].get(dia, 0) + seg
                        linha["total"] += seg
                        totais[dia] = totais.get(dia, 0) + seg
                        total += seg
                linhas.append(linha)
            return {"linhas": linhas, "totais": totais, "total": total}
        self._rodar(f, cb)

    def url_ticket(self, key: str) -> str:
        return f"{self.url}/browse/{key}"
