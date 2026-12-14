#!/usr/bin/env python3
"""Notas: a janela das notas, tarefas, notas antigas e Jira.

Uma janela de verdade (GTK4 + libadwaita): arrasta as bordas e as divisórias,
maximiza, minimiza, encaixa. Usa o mesmo armazenamento e a mesma configuração
do plugin do Noctalia (pedro/notas-rapidas), então a lateral do Noctalia e esta
janela mostram os mesmos dados.

  python3 notas.py                  abre (ou traz para a frente) a janela
  python3 notas.py --abrir NOME.md  abre uma nota
  python3 notas.py --nova           cria uma nota
  python3 notas.py --tarefa ID      abre uma tarefa
  python3 notas.py --jira CHAVE     abre um ticket do Jira
  python3 notas.py --aba tarefas    vai para uma aba (notas, tarefas, arquivo, jira)
  python3 notas.py --lateral        mostra/esconde a lateral (janela estreita presa à direita)

Também responde a ações (rápido, sem abrir outro Python):
  gapplication action dev.pedro.Notas lateral          (mostra/esconde a lateral)
  gapplication action dev.pedro.Notas lateral-aba "'jira'"
  gapplication action dev.pedro.Notas lateral-tarefas  (atalho Super+Shift+T)
  gapplication action dev.pedro.Notas lateral-item "'nota:Arquivo.md'"   (também tarefa:<id>, jira:<chave>)
  gapplication action dev.pedro.Notas janela
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import signal
import sys

# A sessão KWin + Noctalia exporta um GTK_THEME antigo; o libadwaita tem o próprio
os.environ.pop("GTK_THEME", None)

# A lateral é uma camada presa à borda da tela (gtk4-layer-shell), como os
# painéis do Noctalia. A biblioteca precisa ser carregada antes do Wayland:
# se ela existe e não veio no LD_PRELOAD, o processo recomeça com ela.
# No GNOME não existe camada (o Mutter não tem layer-shell): a lateral é uma janela comum.
GNOME = "GNOME" in os.environ.get("XDG_CURRENT_DESKTOP", "").upper()
CAMADA = "/usr/lib/x86_64-linux-gnu/libgtk4-layer-shell.so.0"
if not GNOME and os.path.exists(CAMADA) and CAMADA not in os.environ.get("LD_PRELOAD", ""):
    os.environ["LD_PRELOAD"] = ":".join(x for x in (CAMADA, os.environ.get("LD_PRELOAD")) if x)
    os.execv(sys.executable, [sys.executable] + sys.argv)

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk  # noqa: E402

Camada = None
if not GNOME:
    try:
        gi.require_version("Gtk4LayerShell", "1.0")
        from gi.repository import Gtk4LayerShell as Camada  # noqa: E402
    except (ValueError, ImportError):
        Camada = None

sys.path.insert(0, str(Path(__file__).resolve().parent))
from armazem import ESTADO, Armazem  # noqa: E402
from avisos import Avisos  # noqa: E402
from busca_gnome import Busca  # noqa: E402
from comum import CSS, data_extenso, rotulo  # noqa: E402
from editor import Editor  # noqa: E402
from jira_api import Jira  # noqa: E402
from pagina_arquivo import PaginaArquivo  # noqa: E402
from pagina_jira import CSS_JIRA, PaginaJira  # noqa: E402
from pagina_notas import PaginaNotas  # noqa: E402
from pagina_tarefas import PaginaTarefas  # noqa: E402
from tabelas import CSS_TABELAS  # noqa: E402
from tarefas import Tarefas  # noqa: E402

APP_ID = "dev.pedro.Notas"
PLUGIN = Path(__file__).resolve().parent.parent
JANELA = ESTADO / "notas-app" / "janela.json"
ABAS = [("notas", "Notas", "document-edit-symbolic"), ("tarefas", "Tarefas", "object-select-symbolic"),
        ("arquivo", "Arquivo", "user-trash-symbolic"), ("jira", "Jira", "applications-engineering-symbolic")]


TITULO_LATERAL = "Notas (lateral)"


def ler_estado() -> dict:
    try:
        d = json.loads(JANELA.read_text())
        return d if isinstance(d, dict) else {}
    except (OSError, ValueError):
        return {}


def gravar_estado(**valores) -> None:
    """Junta ao que já está salvo (a janela grande e a lateral gravam no mesmo arquivo)."""
    d = ler_estado()
    d.update(valores)
    try:
        JANELA.parent.mkdir(parents=True, exist_ok=True)
        JANELA.write_text(json.dumps(d))
    except OSError:
        pass


class Janela(Adw.ApplicationWindow):
    def __init__(self, app: Adw.Application, lateral: bool = False) -> None:
        super().__init__(application=app, title=TITULO_LATERAL if lateral else "Notas", icon_name=APP_ID)
        # Guardado aqui: get_application() volta None depois que a janela é escondida/reaparece,
        # e aí a engrenagem (Configurações) e o "abrir na janela" quebravam.
        self.app = app
        self.lateral = lateral
        self.armazem = Armazem()
        self.tarefas = Tarefas(self.armazem)
        self.jira = Jira()
        self._atualizar_id = 0
        self.estado = ler_estado()
        if lateral:
            # O libadwaita trava toda janela em 360 px de largura; a lateral pode ser mais estreita
            self.set_size_request(320, 200)
            self.set_default_size(max(320, self.estado.get("lateral_largura", 460)), 900)
        else:
            self.set_default_size(self.estado.get("largura", 1180), self.estado.get("altura", 760))
            if self.estado.get("maximizada"):
                self.maximize()
        self.em_camada = False
        if lateral:
            self._virar_camada()
        self._montar()
        self._acoes()
        self.recarregar_tudo()
        ultima = self.estado.get("ultima")
        if not any(n["arquivo"] == ultima for n in self.notas.notas):
            ultima = self.notas.notas[0]["arquivo"] if self.notas.notas else None
        self.notas.abrir(ultima)
        self.pilha.set_visible_child_name(self.estado.get("lateral_aba" if lateral else "aba", "notas"))
        if lateral:
            # Esc: da nota volta para a lista; na lista, esconde a lateral
            teclas = Gtk.EventControllerKey()
            teclas.connect("key-pressed", self._tecla_lateral)
            self.add_controller(teclas)
        self._vigiar_pasta()
        self._tique_id = GLib.timeout_add_seconds(30, self._tique)
        self.connect("destroy", lambda *_: self._desligar())

    # ── montagem ────────────────────────────────────────────────

    def _montar(self) -> None:
        self.toasts = Adw.ToastOverlay()
        if self.em_camada:
            # A camada não tem borda de janela para puxar: a alça faz esse papel
            caixa = Gtk.Box()
            caixa.append(self._alca())
            self.toasts.set_hexpand(True)
            caixa.append(self.toasts)
            self.set_content(caixa)
        else:
            self.set_content(self.toasts)
        vista = Adw.ToolbarView()
        self.toasts.set_child(vista)
        # Trocar de aba (Notas, Tarefas, Arquivo, Jira) com uma transição suave
        self.pilha = Adw.ViewStack(enable_transitions=True, transition_duration=180)
        if self.lateral:
            # Como o painel antigo: título e resumo, botões, e as abas embaixo.
            # Com um item aberto, o cabeçalho recolhe e o item ganha a própria barra.
            self.cabecalho = Gtk.Revealer(child=self._cabecalho_lateral(), reveal_child=True,
                                          transition_type=Gtk.RevealerTransitionType.SLIDE_DOWN, transition_duration=180)
            vista.add_top_bar(self.cabecalho)
        else:
            topo = Adw.HeaderBar()
            topo.set_title_widget(Adw.ViewSwitcher(stack=self.pilha, policy=Adw.ViewSwitcherPolicy.WIDE))
            engrenagem = Gtk.Button(icon_name="emblem-system-symbolic", tooltip_text="Configurações (Ctrl+,)", action_name="win.configuracoes")
            topo.pack_end(engrenagem)
            vista.add_top_bar(topo)
        c = self.lateral
        self.notas = PaginaNotas(self, compacto=c)
        self.pagina_tarefas = PaginaTarefas(self, compacto=c)
        self.pagina_arquivo = PaginaArquivo(self, compacto=c)
        self.pagina_jira = PaginaJira(self, compacto=c)
        self.paginas = {"notas": self.notas, "tarefas": self.pagina_tarefas, "arquivo": self.pagina_arquivo, "jira": self.pagina_jira}
        self.paginas_vs = {}
        for id_, nome, icone in ABAS:
            self.paginas_vs[id_] = self.pilha.add_titled_with_icon(self.paginas[id_], id_, nome, icone)
        # Divisórias: onde a pessoa deixou da última vez
        divisorias = self.estado.get("divisorias", {})
        self.notas.divisao.set_position(divisorias.get("notas", 330))
        if not self.lateral:
            self.notas.externo.set_position(divisorias.get("notas0", 200))
        self.pagina_tarefas.set_position(divisorias.get("tarefas", 210))
        self.pagina_tarefas.interno.set_position(divisorias.get("tarefas2", 430))
        self.pagina_arquivo.set_position(divisorias.get("arquivo", 330))
        self.pagina_jira.set_position(divisorias.get("jira", 210))
        self.pagina_jira.interno.set_position(divisorias.get("jira2", 430))
        self.pilha.connect("notify::visible-child-name", self._trocou_aba)
        vista.set_content(self.pilha)
        if self.lateral:
            for d in (self.notas.divisao, self.pagina_tarefas.interno, self.pagina_arquivo.divisao, self.pagina_jira.interno):
                d.conectar(self._detalhe_mudou)
            self.atualizar_cabecalho()
            return
        # Janela estreita: as abas vão para baixo
        barra = Adw.ViewSwitcherBar(stack=self.pilha)
        vista.add_bottom_bar(barra)
        ponto = Adw.Breakpoint.new(Adw.BreakpointCondition.parse("max-width: 760sp"))
        ponto.add_setter(barra, "reveal", True)
        ponto.add_setter(topo, "title-widget", Adw.WindowTitle(title="Notas"))
        self.add_breakpoint(ponto)

    def _virar_camada(self) -> None:
        """Lateral como camada presa à direita, do topo à base (entre a barra e a
        dock do Noctalia), por cima das janelas. Sem gtk4-layer-shell, fica janela."""
        if Camada is None or not Camada.is_supported():
            return
        Camada.init_for_window(self)
        Camada.set_namespace(self, "notas-lateral")
        Camada.set_layer(self, Camada.Layer.TOP)
        for borda in (Camada.Edge.RIGHT, Camada.Edge.TOP, Camada.Edge.BOTTOM):
            Camada.set_anchor(self, borda, True)
        for borda, margem in ((Camada.Edge.RIGHT, 8), (Camada.Edge.TOP, 8), (Camada.Edge.BOTTOM, 8)):
            Camada.set_margin(self, borda, margem)
        Camada.set_keyboard_mode(self, Camada.KeyboardMode.ON_DEMAND)
        self.add_css_class("lateral-camada")
        self.em_camada = True

    def _alca(self) -> Gtk.Widget:
        """Borda esquerda da lateral: arrastar muda a largura."""
        # hexpand=False explícito: senão o GTK propaga a expansão de dentro e a alça
        # fica com metade do espaço quando a lateral alarga
        alca = Gtk.Box(width_request=8, hexpand=False, cursor=Gdk.Cursor.new_from_name("ew-resize", None),
                       tooltip_text="Arraste para mudar a largura")
        alca.add_css_class("alca")
        alca.append(Gtk.Box(width_request=4, valign=Gtk.Align.CENTER, css_classes=["alca-pino"]))
        arraste = Gtk.GestureDrag()
        inicio = {}

        def comecou(_g, _x, _y):
            inicio["pedida"] = self.get_default_size()[0]
            inicio["real"] = self.get_width()

        def mexeu(_g, dx, _dy):
            # A lateral é presa pela direita: ao crescer, a borda esquerda (de onde o
            # ponteiro é medido) anda junto. O quanto ela já cresceu volta para a conta,
            # senão o arraste fica tremendo.
            cresceu = self.get_width() - inicio["real"]
            largura = int(min(1600, max(320, inicio["pedida"] + cresceu - dx)))
            self.set_default_size(largura, -1)

        def terminou(*_):
            gravar_estado(lateral_largura=self.get_default_size()[0])

        arraste.connect("drag-begin", comecou)
        arraste.connect("drag-update", mexeu)
        arraste.connect("drag-end", terminou)
        alca.add_controller(arraste)
        return alca

    def _trocou_aba(self, *_):
        aba = self.pilha.get_visible_child_name()
        if aba == "jira":
            self.pagina_jira.ativar()
        elif aba == "tarefas":
            self.pagina_tarefas.atualizar()
        if self.lateral:
            self.atualizar_cabecalho()
            self._detalhe_mudou()

    def aba(self) -> str:
        return self.pilha.get_visible_child_name() or "notas"

    # ── lateral ─────────────────────────────────────────────────

    def _divisao_da_aba(self):
        return {"notas": self.notas.divisao, "tarefas": self.pagina_tarefas.interno,
                "arquivo": self.pagina_arquivo.divisao, "jira": self.pagina_jira.interno}[self.aba()]

    def _cabecalho_lateral(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10, margin_top=12, margin_bottom=6, margin_start=16, margin_end=10)
        caixa.add_css_class("cabecalho-lateral")
        linha = Gtk.Box(spacing=2)
        textos = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=1, hexpand=True, valign=Gtk.Align.CENTER)
        self.cab_titulo = rotulo("Notas", "titulo-lateral")
        self.cab_sub = rotulo("", "sub-lateral", ellipsize=3)
        textos.append(self.cab_titulo)
        textos.append(self.cab_sub)
        linha.append(textos)
        self.cab_acao = Gtk.Button(valign=Gtk.Align.CENTER, margin_end=4)
        self.cab_acao.add_css_class("circular")
        self.cab_acao.connect("clicked", lambda *_: self._acao_cabecalho())
        linha.append(self.cab_acao)
        for icone, dica, funcao in (("view-fullscreen-symbolic", "Abrir na janela grande (Super+Shift+N)", self.abrir_na_janela),
                                    ("window-close-symbolic", "Esconder (Esc ou Super+N)", self.esconder)):
            b = Gtk.Button(icon_name=icone, tooltip_text=dica, valign=Gtk.Align.CENTER)
            b.add_css_class("flat")
            b.add_css_class("circular")
            b.connect("clicked", lambda _b, f=funcao: f())
            linha.append(b)
        caixa.append(linha)
        caixa.append(Adw.ViewSwitcher(stack=self.pilha, policy=Adw.ViewSwitcherPolicy.NARROW))
        # Sem a camada (janela comum), o cabeçalho serve para arrastar a janela
        return Gtk.WindowHandle(child=caixa)

    def atualizar_cabecalho(self) -> None:
        if not self.lateral or not hasattr(self, "cab_titulo"):
            return
        aba = self.aba()
        titulos = {"notas": "Notas", "tarefas": "Tarefas", "arquivo": "Notas antigas", "jira": "Jira"}
        self.cab_titulo.set_text(titulos[aba])
        if aba == "notas":
            sub = data_extenso().capitalize()
        elif aba == "tarefas":
            n = self.tarefas.contar("hoje")
            sub = "Nada pendente para hoje" if n == 0 else f"{n} tarefa{'' if n == 1 else 's'} para hoje"
        elif aba == "jira":
            sub = self.pagina_jira.quem.get_text() or self.jira.url.replace("https://", "")
        else:
            sub = "Ficam aqui até você apagar de vez"
        self.cab_sub.set_text(sub)
        acao = {"notas": ("list-add-symbolic", "Nova nota (Ctrl+N)"), "tarefas": ("list-add-symbolic", "Nova tarefa"),
                "jira": ("view-refresh-symbolic", "Atualizar (Ctrl+R)")}.get(aba)
        self.cab_acao.set_visible(acao is not None)
        if acao:
            self.cab_acao.set_icon_name(acao[0])
            self.cab_acao.set_tooltip_text(acao[1])
            # o "+" em destaque, como no painel antigo; atualizar fica discreto
            if aba == "jira":
                self.cab_acao.remove_css_class("suggested-action")
                self.cab_acao.add_css_class("flat")
            else:
                self.cab_acao.remove_css_class("flat")
                self.cab_acao.add_css_class("suggested-action")

    def _acao_cabecalho(self) -> None:
        aba = self.aba()
        if aba == "notas":
            self.notas.nova()
        elif aba == "tarefas":
            self.pagina_tarefas.captura.grab_focus()
        elif aba == "jira":
            if self.pagina_jira.filtro == "planilha":
                self.pagina_jira.planilha.carregar(forcar=True)
            else:
                self.pagina_jira.carregar(forcar=True)

    def _detalhe_mudou(self) -> None:
        self.cabecalho.set_reveal_child(not self._divisao_da_aba().no_fim())

    def abrir_na_janela(self) -> None:
        """Leva o que está na lateral (a aba e o item aberto) para a janela grande."""
        aba = self.aba()
        alvo = None
        if self._divisao_da_aba().no_fim():
            alvo = {"notas": self.notas.atual, "tarefas": self.pagina_tarefas.selecionada, "jira": self.pagina_jira.atual}.get(aba)
        self.esconder()
        grande = self.app.janela()
        if alvo:
            {"notas": grande.ir_para_nota, "tarefas": grande.ir_para_tarefa, "jira": grande.ir_para_jira}[aba](alvo)
        else:
            grande.pilha.set_visible_child_name(aba)
        grande.present()

    def _tecla_lateral(self, _c, tecla, _codigo, estado) -> bool:
        if tecla != Gdk.KEY_Escape or estado & (Gdk.ModifierType.CONTROL_MASK | Gdk.ModifierType.SHIFT_MASK):
            return False
        if not self._divisao_da_aba().voltar():
            self.esconder()
        return True

    def mostrar(self) -> None:
        """Mostra a lateral (sem gtk4-layer-shell, é só uma janela estreita comum)."""
        self.app.trazer(self)

    def esconder(self) -> None:
        self.notas.salvar_agora()
        self.pagina_tarefas.detalhe.salvar_agora()
        largura = self.get_default_size()[0] if self.em_camada else self.get_width()
        if largura:
            gravar_estado(lateral_largura=largura, lateral_aba=self.aba())
        self.set_visible(False)

    # ── ações e atalhos ─────────────────────────────────────────

    def editor_ativo(self) -> Editor | None:
        foco = self.get_focus()
        if isinstance(foco, Editor):
            return foco
        if self.aba() == "notas" and self.notas.atual and not self.notas.lendo:
            return self.notas.editor
        return None

    def _formatar(self, funcao) -> None:
        editor = self.editor_ativo()
        if editor is not None:
            funcao(editor)

    def _acoes(self) -> None:
        app = self.app

        def por_aba(**acoes):
            def f():
                acao = acoes.get(self.aba())
                if acao:
                    acao()
            return f

        def atualizar_jira():
            if self.pagina_jira.filtro == "planilha":
                self.pagina_jira.planilha.carregar(forcar=True)
            else:
                self.pagina_jira.carregar(forcar=True)

        simples = {
            "nova": (por_aba(notas=self.notas.nova, tarefas=self.pagina_tarefas.nova), ["<Ctrl>n"]),
            "buscar": (por_aba(notas=lambda: self.notas.busca.grab_focus(), tarefas=lambda: self.pagina_tarefas.captura.grab_focus(),
                               jira=lambda: self.pagina_jira.busca.grab_focus()), ["<Ctrl>f"]),
            "salvar": (lambda: (self.notas.salvar_agora(), self.pagina_tarefas.detalhe.salvar_agora(), self.avisar("Salvo", tempo=1)), ["<Ctrl>s"]),
            "fixar": (por_aba(notas=self.notas.alternar_fixada), ["<Ctrl>p"]),
            "apagar": (por_aba(notas=self.notas.apagar), []),
            "importar": (lambda: (self.pilha.set_visible_child_name("notas"), self.notas.importar()), ["<Ctrl>o"]),
            "leitura": (por_aba(notas=lambda: self.notas.ler(not self.notas.lendo)), ["<Ctrl>e"]),
            "atualizar": (por_aba(jira=atualizar_jira, tarefas=self.pagina_tarefas.atualizar, notas=self.notas.atualizar,
                                  arquivo=self.pagina_arquivo.atualizar), ["<Ctrl>r"]),
            "fechar": (self.close, ["<Ctrl>w"]),
            "negrito": (lambda: self._formatar(lambda e: e.envolver("**", "**")), ["<Ctrl>b"]),
            "italico": (lambda: self._formatar(lambda e: e.envolver("*", "*")), ["<Ctrl>i"]),
            "riscado": (lambda: self._formatar(lambda e: e.envolver("~~", "~~")), ["<Ctrl><Shift>x"]),
            "codigo": (lambda: self._formatar(lambda e: e.envolver("`", "`")), ["<Ctrl><Shift>c"]),
            "titulo": (lambda: self._formatar(lambda e: e.titulo()), []),
            "titulo1": (lambda: self._formatar(lambda e: e.titulo(1)), ["<Ctrl>1"]),
            "titulo2": (lambda: self._formatar(lambda e: e.titulo(2)), ["<Ctrl>2"]),
            "titulo3": (lambda: self._formatar(lambda e: e.titulo(3)), ["<Ctrl>3"]),
            "lista": (lambda: self._formatar(lambda e: e.prefixar("- ")), []),
            "numerada": (lambda: self._formatar(lambda e: e.prefixar("1. ", numerar=True)), []),
            "tarefa": (lambda: self._formatar(lambda e: e.alternar_tarefa()), []),
            "citacao": (lambda: self._formatar(lambda e: e.prefixar("> ")), []),
            "link": (lambda: self._formatar(lambda e: e.link()), ["<Ctrl>k"]),
            "divisoria": (lambda: self._formatar(lambda e: e.divisoria()), []),
            "tabela": (lambda: self._formatar(lambda e: e.inserir_tabela()), []),
            "atalhos": (lambda: self._ajuda().present(self), ["<Ctrl>question"]),
        }
        for n, (id_, _nome, _icone) in enumerate(ABAS, start=1):
            simples[f"aba{n}"] = (lambda id_=id_: self.pilha.set_visible_child_name(id_), [f"<Alt>{n}"])
        for nome, (funcao, teclas) in simples.items():
            acao = Gio.SimpleAction.new(nome, None)
            acao.connect("activate", lambda _a, _p, f=funcao: f())
            self.add_action(acao)
            if teclas:
                app.set_accels_for_action(f"win.{nome}", teclas)
        exportar = Gio.SimpleAction.new("exportar", GLib.VariantType.new("s"))
        exportar.connect("activate", lambda _a, p: self.notas.exportar(p.get_string()))
        self.add_action(exportar)
        ordem = Gio.SimpleAction.new_stateful("ordem", GLib.VariantType.new("s"), GLib.Variant.new_string(self.armazem.ordem()))
        ordem.connect("activate", lambda a, v: (a.set_state(v), self.notas.mudar_ordem(v.get_string())))
        self.add_action(ordem)
        for nome, funcao in (("nova-pasta", lambda: self.notas.nova_pasta()), ("renomear-pasta", lambda: self.notas.renomear_pasta()),
                             ("apagar-pasta", lambda: self.notas.apagar_pasta())):
            acao = Gio.SimpleAction.new(nome, None)
            acao.connect("activate", lambda _a, _p, f=funcao: (self.pilha.set_visible_child_name("notas"), f()))
            self.add_action(acao)
        self.atualizar_acoes_pasta()
        mostrar_pastas = Gio.SimpleAction.new("pastas", None)
        mostrar_pastas.connect("activate", lambda *_: self.notas.botao_pastas.set_active(not self.notas.botao_pastas.get_active()))
        self.add_action(mostrar_pastas)
        app.set_accels_for_action("win.pastas", ["F9"])
        # Separar as notas por dia (a mesma preferência do plugin)
        por_dia = Gio.SimpleAction.new_stateful("por-dia", None, GLib.Variant.new_boolean(self.armazem.notas_por_dia()))

        def alternar_por_dia(a, _p):
            ligado = not a.get_state().get_boolean()
            a.set_state(GLib.Variant.new_boolean(ligado))
            self.notas.definir_por_dia(ligado)
        por_dia.connect("activate", alternar_por_dia)
        self.add_action(por_dia)
        dia_por = Gio.SimpleAction.new_stateful("dia-por", GLib.VariantType.new("s"),
                                                GLib.Variant.new_string(self.armazem.preferencia("notas_dia_por", "criacao")))
        dia_por.connect("activate", lambda a, v: (a.set_state(v), self.notas.definir_dia_por(v.get_string())))
        self.add_action(dia_por)
        if not self.lateral:
            configuracoes = Gio.SimpleAction.new("configuracoes", None)
            configuracoes.connect("activate", lambda *_: self.abrir_configuracoes())
            self.add_action(configuracoes)
            app.set_accels_for_action("win.configuracoes", ["<Ctrl>comma"])

    def lembrar(self, **valores) -> None:
        """Guarda escolhas de tela (ex.: pastas visíveis) junto do tamanho da janela."""
        self.estado.update(valores)
        gravar_estado(**valores)

    def atualizar_acoes_pasta(self) -> None:
        """Renomear/excluir "esta pasta" só valem com uma pasta escolhida."""
        tem = hasattr(self, "notas") and self.notas.pasta_aberta() is not None
        for nome in ("renomear-pasta", "apagar-pasta"):
            acao = self.lookup_action(nome)
            if acao:
                acao.set_enabled(tem)

    def sincronizar_preferencias(self) -> None:
        """Depois de mudar nas Configurações: os menus mostram o estado novo."""
        self.armazem.carregar()
        for nome, valor in (("por-dia", GLib.Variant.new_boolean(self.armazem.notas_por_dia())),
                            ("dia-por", GLib.Variant.new_string(self.armazem.preferencia("notas_dia_por", "criacao"))),
                            ("ordem", GLib.Variant.new_string(self.armazem.ordem()))):
            acao = self.lookup_action(nome)
            if acao:
                acao.set_state(valor)

    def abrir_configuracoes(self) -> None:
        from configuracoes import Configuracoes
        Configuracoes(self.app).present(self)

    def _ajuda(self) -> Adw.ShortcutsDialog:
        grupos = [
            ("Geral", [("<Alt>1", "Notas (Alt+2 Tarefas, Alt+3 Arquivo, Alt+4 Jira)"), ("<Ctrl>n", "Nova nota / nova tarefa"),
                       ("<Ctrl>f", "Buscar"), ("<Ctrl>r", "Atualizar"), ("<Ctrl>o", "Importar arquivos"), ("<Ctrl>comma", "Configurações"),
                       ("<Ctrl>w", "Fechar")]),
            ("Notas", [("<Ctrl>e", "Ver formatado / editar"), ("<Ctrl>p", "Fixar"), ("<Ctrl>s", "Salvar agora"),
                       ("F9", "Mostrar/esconder as pastas")]),
            ("Formatação", [("<Ctrl>b", "Negrito"), ("<Ctrl>i", "Itálico"), ("<Ctrl><Shift>x", "Riscado"), ("<Ctrl><Shift>c", "Código"),
                            ("<Ctrl>k", "Link"), ("<Ctrl>1", "Título 1 (2, 3)"), ("<Ctrl>Return", "Marcar/desmarcar tarefa"),
                            ("Tab", "Recuar item de lista")]),
        ]
        dialogo = Adw.ShortcutsDialog()
        for titulo, atalhos in grupos:
            secao = Adw.ShortcutsSection(title=titulo)
            for tecla, descricao in atalhos:
                secao.add(Adw.ShortcutsItem(title=descricao, accelerator=tecla))
            dialogo.add(secao)
        return dialogo

    # ── serviços para as páginas ────────────────────────────────

    def avisar(self, texto: str, desfazer=None, botao: str | None = None, acao=None, tempo: int = 4) -> None:
        toast = Adw.Toast(title=texto, timeout=tempo)
        if desfazer:
            toast.set_button_label("Desfazer")
            toast.connect("button-clicked", lambda *_: desfazer())
        elif botao and acao:
            toast.set_button_label(botao)
            toast.connect("button-clicked", lambda *_: acao())
        self.toasts.add_toast(toast)

    def recarregar_tudo(self) -> None:
        self.notas.atualizar()
        self.pagina_tarefas.atualizar()
        self.pagina_arquivo.atualizar()

    def atualizar_contagens(self) -> None:
        if not hasattr(self, "paginas_vs"):
            return
        n = self.tarefas.contar("hoje")
        self.paginas_vs["tarefas"].set_badge_number(n)
        self.paginas_vs["tarefas"].set_needs_attention(n > 0)
        self.paginas_vs["arquivo"].set_badge_number(len(self.armazem.meta.get("arquivo") or []))
        self.atualizar_cabecalho()

    def ir_para_nota(self, nome: str) -> None:
        self.pilha.set_visible_child_name("notas")
        self.notas.atualizar()
        self.notas.abrir(nome)
        self.notas.divisao.mostrar_fim()

    def ir_para_tarefa(self, id_: str) -> None:
        self.pilha.set_visible_child_name("tarefas")
        self.pagina_tarefas.selecionar(id_)

    def ir_para_jira(self, chave: str) -> None:
        self.pilha.set_visible_child_name("jira")
        self.pagina_jira.abrir(chave)

    def exportar(self, caminho: Path, titulo: str, formato: str) -> None:
        if formato == "pdf-opcoes":
            # PDF com opções (tema, papel, capa…) e prévia: janela própria.
            # "pdf" sozinho segue abaixo e usa as opções salvas da última vez.
            from exportar_pdf import DialogoPdf
            DialogoPdf(self, caminho, titulo).present(self)
            return
        nome = "".join("-" if c in '/\\:*?"<>|' else c for c in titulo)
        dialogo = Gtk.FileDialog(title="Exportar nota", initial_name=f"{nome}.{formato}")
        downloads = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_DOWNLOAD)
        if downloads:
            dialogo.set_initial_folder(Gio.File.new_for_path(downloads))

        def escolhido(d, resultado):
            try:
                destino = d.save_finish(resultado).get_path()
            except GLib.Error:
                return
            if not destino.lower().endswith("." + formato):
                destino += "." + formato
            proc = Gio.Subprocess.new(
                ["python3", str(PLUGIN / "exportar.py"), "--formato", formato, "--entrada", str(caminho), "--titulo", titulo, "--saida", destino],
                Gio.SubprocessFlags.STDERR_PIPE | Gio.SubprocessFlags.STDOUT_SILENCE)

            def terminou(p, r):
                _ok, _saida, erro = p.communicate_utf8_finish(r)
                if p.get_successful():
                    self.avisar(f"Exportada: {Path(destino).name}", botao="Abrir pasta",
                                acao=lambda: Gtk.FileLauncher.new(Gio.File.new_for_path(destino)).open_containing_folder(self, None, None))
                else:
                    self.avisar("Não deu para exportar: " + (erro or "erro").strip()[:120], tempo=6)
            proc.communicate_utf8_async(None, None, terminou)

        dialogo.save(self, None, escolhido)

    # ── mudanças de fora (o plugin do Noctalia, outro editor) ───

    def _vigiar_pasta(self) -> None:
        self._monitor = Gio.File.new_for_path(str(self.armazem.dir)).monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, None)
        self._monitor.connect("changed", self._pasta_mudou)

    def _desligar(self) -> None:
        """Janela destruída (ex.: trocou a pasta das notas): para o relógio e o vigia."""
        for id_ in (self._tique_id, self._atualizar_id):
            if id_:
                GLib.source_remove(id_)
        self._tique_id = self._atualizar_id = 0
        self._monitor.cancel()

    def _pasta_mudou(self, *_):
        if not self._atualizar_id:
            self._atualizar_id = GLib.timeout_add(400, self._recarregar_de_fora)

    def _recarregar_de_fora(self):
        self._atualizar_id = 0
        self.notas.recarregar_de_fora()
        self.pagina_tarefas.recarregar_de_fora()
        self.pagina_arquivo.recarregar_de_fora()
        return GLib.SOURCE_REMOVE

    def _tique(self):
        # "há 2 min" envelhece sozinho, e o dia vira
        self.notas.tique()
        if self.aba() == "tarefas":
            self.pagina_tarefas.recarregar_de_fora()
        self.atualizar_cabecalho()
        return GLib.SOURCE_CONTINUE

    # ── fechar ──────────────────────────────────────────────────

    def do_close_request(self) -> bool:
        self.notas.salvar_agora()
        self.notas._renomear()
        self.pagina_tarefas.detalhe.salvar_agora()
        if self.lateral:
            # Fechar a lateral só esconde: reabre na hora, do jeito que estava
            self.esconder()
            return True
        largura, altura = self.get_default_size()
        gravar_estado(
            largura=largura, altura=altura, maximizada=self.is_maximized(), ultima=self.notas.atual, aba=self.aba(),
            divisorias={"notas0": self.notas.externo.get_position(), "notas": self.notas.divisao.get_position(),
                        "tarefas": self.pagina_tarefas.get_position(),
                        "tarefas2": self.pagina_tarefas.interno.get_position(), "arquivo": self.pagina_arquivo.get_position(),
                        "jira": self.pagina_jira.get_position(), "jira2": self.pagina_jira.interno.get_position()},
        )
        return False


class App(Adw.Application):
    def __init__(self) -> None:
        super().__init__(application_id=APP_ID, flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE)
        self.principal: Janela | None = None
        self.lado: Janela | None = None

    # ── GNOME: busca do Panorama (D-Bus) ────────────────────────

    def do_dbus_register(self, conexao, caminho) -> bool:
        if not Adw.Application.do_dbus_register(self, conexao, caminho):
            return False
        try:
            self.busca = Busca(self)
            self.busca.registrar(conexao)
        except GLib.Error as erro:
            print("busca do GNOME indisponível:", erro.message, file=sys.stderr)
        return True

    def do_dbus_unregister(self, conexao, caminho) -> None:
        if getattr(self, "busca", None) is not None:
            self.busca.desregistrar(conexao)
        Adw.Application.do_dbus_unregister(self, conexao, caminho)

    def trazer(self, janela: Gtk.Window) -> None:
        """Mostra e dá o foco. No GNOME, uma janela já aberta atrás das outras não vem para
        a frente sem um "token" de ativação (aparece só o aviso "Notas está pronto"), mas
        uma janela que acabou de aparecer vem: então esconde e mostra de novo."""
        if (GNOME and janela.get_visible() and not janela.is_active()
                and not getattr(janela, "em_camada", False) and not janela.is_maximized()):
            janela.set_visible(False)
        janela.present()

    def avisar_em_janela(self, texto: str) -> None:
        for j in self.janelas():
            if j.get_visible():
                j.avisar(texto)

    def concluir_tarefa(self, id_: str) -> None:
        """Botão "Concluir" da notificação de lembrete."""
        tarefas = Tarefas(Armazem())
        t, proxima = tarefas.concluir(id_)
        if t is None:
            return
        for j in self.janelas():
            j.tarefas.carregar()
            j.recarregar_tudo()
            j.atualizar_contagens()

    def do_startup(self) -> None:
        Adw.Application.do_startup(self)
        # Fica rodando mesmo sem janela: o Super+N mostra a lateral na hora
        self.hold()
        # Encerrado de fora (kill, fim da sessão): salva o que estiver pendente antes
        GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGTERM, self.sair)
        for nome, tipo, funcao in (
            ("lateral", None, lambda _p: self.alternar_lateral()),
            ("lateral-aba", "s", lambda p: self.alternar_lateral(p.get_string())),
            ("lateral-tarefas", None, lambda _p: self.alternar_lateral("tarefas")),
            ("lateral-item", "s", lambda p: self.lateral_item(p.get_string())),
            ("janela", None, lambda _p: self.trazer(self.janela())),
            ("janela-aba", "s", lambda p: (self.janela().pilha.set_visible_child_name(p.get_string()), self.trazer(self.janela()))),
            ("concluir-tarefa", "s", lambda p: self.concluir_tarefa(p.get_string())),
        ):
            acao = Gio.SimpleAction.new(nome, GLib.VariantType.new(tipo) if tipo else None)
            acao.connect("activate", lambda _a, p, f=funcao: f(p))
            self.add_action(acao)
        # Ícones simbólicos do Adwaita (o tema de ícones da sessão não tem todos)
        Gtk.Settings.get_default().set_property("gtk-icon-theme-name", "Adwaita")
        # Sem o "bip" do GTK em ações sem efeito (Backspace em nota vazia, setas no limite do texto)
        Gtk.Settings.get_default().set_property("gtk-error-bell", False)
        Gtk.IconTheme.get_for_display(Gdk.Display.get_default()).add_search_path(str(Path(__file__).resolve().parent))
        estilo = Gtk.CssProvider()
        estilo.load_from_string(CSS + CSS_JIRA + CSS_TABELAS)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), estilo, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        Adw.StyleManager.get_default().set_color_scheme(Adw.ColorScheme.PREFER_DARK)
        # Lembretes, resumo e contador no dock quando o Noctalia não está rodando (GNOME)
        self.avisos = Avisos(self)

    def janelas(self) -> list[Janela]:
        return [j for j in (self.principal, self.lado) if j is not None]

    def recriar_janelas(self) -> None:
        """Trocou a pasta das notas: refaz as janelas lendo a pasta nova."""
        aba = self.principal.aba() if self.principal else "notas"
        for j in self.janelas():
            j.notas.salvar_agora()
            j.notas._renomear()
            j.pagina_tarefas.detalhe.salvar_agora()
        for j in self.janelas():
            j.destroy()
        self.principal = self.lado = None
        grande = self.janela()
        grande.pilha.set_visible_child_name(aba)
        grande.present()

    def jira_mudou(self, chave_nova: bool = False) -> None:
        """Mudou endereço, conta, chave ou quadro: relê e recarrega os tickets."""
        for j in self.janelas():
            j.jira.ler_config()
            if chave_nova:
                j.jira._token = None
            j.jira._sprint = None
            j.pagina_jira.issues = []
            if j.aba() == "jira":
                j.pagina_jira.ativar()

    def janela(self) -> Janela:
        if self.principal is None:
            self.principal = Janela(self)
            self.principal.connect("destroy", lambda *_: setattr(self, "principal", None))
        return self.principal

    def alternar_lateral(self, aba: str | None = None, so_mostrar: bool = False) -> None:
        """Super+N: mostra a lateral (presa à direita); se já está na frente, esconde."""
        if self.lado is None:
            self.lado = Janela(self, lateral=True)
        lado = self.lado
        # Na camada, Super+N alterna (mostra/esconde); janela comum: só esconde se estiver na frente
        visivel = lado.get_visible() and (lado.em_camada or lado.is_active())
        # Pedir outra aba com a lateral aberta só troca de aba (não esconde)
        trocou = aba in ("notas", "tarefas", "arquivo", "jira") and aba != lado.aba()
        if trocou:
            lado.pilha.set_visible_child_name(aba)
        if visivel and not trocou and not so_mostrar:
            lado.esconder()
        else:
            lado.mostrar()

    def sair(self) -> bool:
        for j in (self.principal, self.lado):
            if j is not None:
                j.notas.salvar_agora()
                j.notas._renomear()
                j.pagina_tarefas.detalhe.salvar_agora()
        self.quit()
        return GLib.SOURCE_REMOVE

    def lateral_item(self, alvo: str) -> None:
        """"nota:<arquivo>", "tarefa:<id>" ou "jira:<chave>": abre o item na lateral."""
        tipo, _, valor = alvo.partition(":")
        aba = {"nota": "notas", "tarefa": "tarefas", "jira": "jira"}.get(tipo)
        if aba is None or not valor:
            return
        self.alternar_lateral(aba, so_mostrar=True)
        {"nota": self.lado.ir_para_nota, "tarefa": self.lado.ir_para_tarefa, "jira": self.lado.ir_para_jira}[tipo](valor)

    def do_activate(self) -> None:
        self.janela().present()

    def do_command_line(self, linha) -> int:
        args = linha.get_arguments()[1:]
        if "--lateral" in args:
            aba = args[args.index("--aba") + 1] if "--aba" in args and args.index("--aba") + 1 < len(args) else None
            self.alternar_lateral(aba)
            return 0
        janela = self.janela()

        def valor(opcao):
            if opcao in args and args.index(opcao) + 1 < len(args):
                return args[args.index(opcao) + 1]
            return None

        if "--nova" in args:
            janela.pilha.set_visible_child_name("notas")
            janela.notas.nova()
        elif valor("--abrir"):
            janela.ir_para_nota(valor("--abrir"))
        elif valor("--tarefa"):
            janela.recarregar_tudo()
            janela.ir_para_tarefa(valor("--tarefa"))
        elif valor("--jira"):
            janela.ir_para_jira(valor("--jira"))
        elif valor("--aba") in ("notas", "tarefas", "arquivo", "jira"):
            janela.pilha.set_visible_child_name(valor("--aba"))
        janela.present()
        return 0


if __name__ == "__main__":
    sys.exit(App().run(sys.argv))
