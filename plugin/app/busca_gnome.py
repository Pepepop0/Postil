"""Busca do GNOME (tecla Super, "Panorama"): no lugar dos lançadores nt/td do Noctalia.

Digitar no Panorama mostra as notas e tarefas que combinam. E, como no Noctalia:
  td Ligar pro João amanhã 15h p1   → cria a tarefa (mesma linguagem natural)
  nt Ideias pro fim de semana       → cria a nota

O GNOME só procura provedores em /usr/share/gnome-shell/search-providers/
(o instalador copia o dev.pedro.Notas.search-provider.ini para lá).
"""

from __future__ import annotations

import traceback

from gi.repository import Gio, GLib

from armazem import Armazem, normalizar
from comum import rotulo_data
from tarefas import Tarefas, interpretar

CAMINHO = "/dev/pedro/Notas/SearchProvider"
INI = """[Shell Search Provider]
DesktopId=dev.pedro.Notas.desktop
BusName=dev.pedro.Notas
ObjectPath=/dev/pedro/Notas/SearchProvider
Version=2
"""
XML = """<node><interface name="org.gnome.Shell.SearchProvider2">
<method name="GetInitialResultSet"><arg type="as" direction="in"/><arg type="as" direction="out"/></method>
<method name="GetSubsearchResultSet"><arg type="as" direction="in"/><arg type="as" direction="in"/><arg type="as" direction="out"/></method>
<method name="GetResultMetas"><arg type="as" direction="in"/><arg type="aa{sv}" direction="out"/></method>
<method name="ActivateResult"><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="u" direction="in"/></method>
<method name="LaunchSearch"><arg type="as" direction="in"/><arg type="u" direction="in"/></method>
</interface></node>"""
MAX_NOTAS = 6
MAX_TAREFAS = 4
PREFIXOS = {"td": "nova-tarefa", "nt": "nova-nota"}


def _curto(texto: str, n: int = 80) -> str:
    texto = " ".join(texto.split())
    return texto if len(texto) <= n else texto[: n - 1] + "…"


class Busca:
    def __init__(self, app) -> None:
        self.app = app
        self.metas: dict[str, dict] = {}
        self.registro = 0

    def registrar(self, conexao: Gio.DBusConnection) -> None:
        info = Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0]
        self.registro = conexao.register_object(CAMINHO, info, self._chamada, None, None)

    def desregistrar(self, conexao: Gio.DBusConnection) -> None:
        if self.registro:
            conexao.unregister_object(self.registro)
            self.registro = 0

    # ── D-Bus ───────────────────────────────────────────────────

    def _chamada(self, _con, _remetente, _caminho, _interface, metodo, args, chamada) -> None:
        try:
            if metodo == "GetInitialResultSet":
                chamada.return_value(GLib.Variant("(as)", (self.buscar(args.unpack()[0]),)))
            elif metodo == "GetSubsearchResultSet":
                chamada.return_value(GLib.Variant("(as)", (self.buscar(args.unpack()[1]),)))
            elif metodo == "GetResultMetas":
                ids = args.unpack()[0]
                metas = []
                for i in ids:
                    m = self.metas.get(i)
                    if m:
                        metas.append({
                            "id": GLib.Variant("s", i),
                            "name": GLib.Variant("s", m["nome"]),
                            "description": GLib.Variant("s", m["descricao"]),
                            "gicon": GLib.Variant("s", Gio.ThemedIcon.new(m["icone"]).to_string()),
                        })
                chamada.return_value(GLib.Variant("(aa{sv})", (metas,)))
            elif metodo == "ActivateResult":
                ident, termos, _ts = args.unpack()
                chamada.return_value(None)
                GLib.idle_add(lambda: (self.ativar(ident, termos), False)[1])
            elif metodo == "LaunchSearch":
                termos, _ts = args.unpack()
                chamada.return_value(None)
                GLib.idle_add(lambda: (self.abrir_busca(termos), False)[1])
            else:
                chamada.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", metodo)
        except Exception as erro:  # noqa: BLE001
            traceback.print_exc()
            chamada.return_dbus_error("org.freedesktop.DBus.Error.Failed", str(erro))

    # ── busca ───────────────────────────────────────────────────

    def buscar(self, termos: list[str]) -> list[str]:
        termos = [t for t in termos if t.strip()]
        if not termos:
            return []
        self.metas = {}
        saida: list[str] = []
        prefixo = PREFIXOS.get(termos[0].lower())
        resto = " ".join(termos[1:]).strip()
        if prefixo and resto:
            ident = f"{prefixo}:{resto}"
            if prefixo == "nova-tarefa":
                t = interpretar(resto, Armazem())
                detalhes = [rotulo_data(t.get("data"), t.get("hora"))] if t.get("data") else []
                if (t.get("prioridade") or 4) < 4:
                    detalhes.append(f"P{t['prioridade']}")
                self.metas[ident] = {"nome": f"Nova tarefa: {t.get('titulo') or resto}",
                                     "descricao": "  ·  ".join(d for d in detalhes if d) or "Enter cria a tarefa",
                                     "icone": "list-add-symbolic"}
            else:
                self.metas[ident] = {"nome": f"Nova nota: {resto}", "descricao": "Criar e começar a escrever",
                                     "icone": "document-new-symbolic"}
            saida.append(ident)
            termos = termos[1:]
        chaves = [normalizar(t) for t in termos]
        arm = Armazem()
        notas = []
        for n in arm.listar():
            alvo = normalizar(f"{n['titulo']} {n['subtitulo']}")
            if all(c in alvo for c in chaves):
                no_titulo = all(c in normalizar(n["titulo"]) for c in chaves)
                notas.append((not no_titulo, -n["mtime"], n))
        for _a, _b, n in sorted(notas, key=lambda x: x[:2])[:MAX_NOTAS]:
            ident = f"nota:{n['arquivo']}"
            self.metas[ident] = {"nome": n["titulo"] or "Sem título", "descricao": _curto(n["subtitulo"]) or "Nota",
                                 "icone": "text-x-generic"}
            saida.append(ident)
        tarefas = Tarefas(arm)
        tarefas.carregar()
        achadas = [t for t in tarefas.lista
                   if not t.get("feita") and all(c in normalizar(f"{t.get('titulo', '')} {t.get('descricao', '')}") for c in chaves)]
        for t in achadas[:MAX_TAREFAS]:
            ident = f"tarefa:{t['id']}"
            prazo = rotulo_data(tarefas.data_efetiva(t), t.get("hora")) if tarefas.data_efetiva(t) else ""
            self.metas[ident] = {"nome": t.get("titulo") or "Tarefa", "descricao": "Tarefa" + (f"  ·  {prazo}" if prazo else ""),
                                 "icone": "object-select-symbolic"}
            saida.append(ident)
        return saida

    # ── abrir o que foi escolhido ───────────────────────────────

    def ativar(self, ident: str, termos: list[str]) -> None:
        tipo, _, valor = ident.partition(":")
        app = self.app
        if tipo == "nova-tarefa":
            arm = Armazem()
            tarefas = Tarefas(arm)
            tarefas.carregar()
            t = tarefas.adicionar(interpretar(valor, arm))
            for j in app.janelas():
                j.recarregar_tudo()
            app.lateral_item(f"tarefa:{t['id']}")
            app.avisar_em_janela(f"Tarefa criada: {t.get('titulo', '')}")
        elif tipo == "nova-nota":
            nome = Armazem().criar(valor, "")
            app.lateral_item(f"nota:{nome}")
        elif tipo in ("nota", "tarefa"):
            app.lateral_item(ident)

    def abrir_busca(self, termos: list[str]) -> None:
        janela = self.app.janela()
        janela.pilha.set_visible_child_name("notas")
        janela.notas.busca.set_text(" ".join(termos))
        self.app.trazer(janela)
