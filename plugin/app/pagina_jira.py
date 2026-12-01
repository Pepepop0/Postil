"""Aba Jira: filtros | tickets | ticket aberto (apontar horas em vários dias) — e a planilha de horas."""

from __future__ import annotations

import datetime as dt

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, GLib, Gtk  # noqa: E402

from armazem import normalizar  # noqa: E402
from comum import MESES, Chips, Dividido, barra_detalhe, dia_de, esvaziar, relativo, rotulo, separar_por_dia  # noqa: E402
from jira_api import DIAS_CURTOS, formatar_duracao, horas_curtas, ler_duracao  # noqa: E402

ICONES = {"sprint": "find-location-symbolic", "minhas": "avatar-default-symbolic", "andamento": "media-playback-start-symbolic",
          "apontei": "alarm-symbolic", "reportadas": "mail-send-symbolic", "recentes": "document-open-recent-symbolic"}
DURACOES = [("15m", 900), ("30m", 1800), ("1h", 3600), ("2h", 7200), ("4h", 14400), ("8h", 28800)]
CSS_JIRA = """
.situacao { font-size: 0.72em; font-weight: 800; padding: 1px 6px; border-radius: 2px; }
.rotulo-campo { font-size: 0.74em; font-weight: 800; letter-spacing: 0.05em; opacity: 0.6; }
.dia-botao { padding: 4px 0; }
.duracao { padding-left: 2px; padding-right: 2px; min-width: 0; }
.chave-link { padding: 0 4px; min-height: 0; margin-left: -4px; }
.chave-link:hover .chave { text-decoration: underline; }
.dia-botao .dia-num { font-weight: 800; font-size: 1.05em; }
.dia-botao .dia-sem { font-size: 0.78em; opacity: 0.7; }
.dia-botao.hoje { box-shadow: inset 0 -2px 0 @accent_bg_color; }
.barra-dia trough { min-width: 12px; min-height: 64px; border-radius: 2px; background: alpha(currentColor, 0.08); }
.barra-dia progress { min-width: 12px; border-radius: 2px; background: alpha(currentColor, 0.55); }
.barra-dia.dia-ok progress { background: #4fcf8f; }
.barra-dia.dia-falta trough { background: alpha(#f0606a, 0.16); }
.barra-dia.dia-falta progress { background: #f0606a; }
.dia-coluna.hoje .dia-sem { color: @accent_color; opacity: 1; font-weight: 800; }
.ticket-hora { padding: 8px 10px; border-radius: 6px; background: alpha(currentColor, 0.04); }
.ticket-hora:hover { background: alpha(currentColor, 0.08); }
.estourou progress { background: #f0606a; }
.numero-grande { font-size: 1.9em; font-weight: 800; }
.situacao-new { background: alpha(currentColor, 0.12); }
.situacao-indeterminate { background: alpha(#5aa6ff, 0.22); color: #8cc0ff; }
.situacao-done { background: alpha(#4fcf8f, 0.2); color: #6fe0a8; }
.chave { font-weight: 800; color: #9db8ff; }
.meta-batida { color: #4fcf8f; }
.meta-falta { color: #f0606a; }
"""


def _dia_curto(iso: str) -> str:
    d = dt.date.fromisoformat(iso)
    return f"{DIAS_CURTOS[d.weekday()]} {d.day}"


def _status(issue: dict) -> Gtk.Label:
    # Encolhe com reticências: situações longas ("EM ESPECIFICAÇÃO FUNCIONAL") não podem alargar a lateral
    texto = issue.get("status", "").upper()
    return rotulo(texto, "situacao", f"situacao-{issue.get('categoria', 'new')}", valign=Gtk.Align.CENTER,
                  ellipsize=3, tooltip_text=texto)


class PaginaJira(Gtk.Box):
    def __init__(self, janela, compacto: bool = False) -> None:
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.janela = janela
        self.compacto = compacto
        self.api = janela.jira
        self.filtro = "sprint"
        self.issues: list[dict] = []
        self.consulta = ""
        self.atual: str | None = None
        self.carregado_em = 0.0
        self._montando = False
        # Tickets ↔ Horas desliza de lado (a ordem das páginas é a dos botões)
        self.conteudo = Gtk.Stack(transition_type=Gtk.StackTransitionType.SLIDE_LEFT_RIGHT, transition_duration=220, vexpand=True)
        lista = self._lista()
        self.detalhe = DetalheJira(self)
        fim = self.detalhe
        if compacto:
            # Barra fixa em cima do ticket (não rola junto)
            fim = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            fim.append(barra_detalhe(janela, "Jira", lambda: self.interno.voltar()))
            self.detalhe.set_vexpand(True)
            fim.append(self.detalhe)
        self.interno = Dividido(lista, fim, compacto, "Jira", "Ticket")
        self.conteudo.add_named(self.interno, "tickets")
        self.planilha = Planilha(self)
        self.conteudo.add_named(self.planilha, "planilha")
        self.sem_config = Adw.StatusPage(icon_name="dialog-password-symbolic", title="Jira não configurado",
                                         description="Configure o endereço, o e-mail e a chave nas Configurações (engrenagem no topo).")
        self.conteudo.add_named(self.sem_config, "semconfig")
        if compacto:
            # Na lateral (como no painel antigo): Tickets | Horas e os filtros em chips
            self.quem = rotulo("", "meta")  # o nome vai para o cabeçalho da lateral
            self.ultimo_filtro = self.filtro
            self.topo_compacto = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10, margin_start=14, margin_end=14,
                                         margin_top=4, margin_bottom=2)
            self.modo = Adw.ToggleGroup(homogeneous=True)
            for nome, texto, icone in (("tickets", "Tickets", "view-list-symbolic"), ("horas", "Horas", "x-office-spreadsheet-symbolic")):
                caixa = Gtk.Box(spacing=6, halign=Gtk.Align.CENTER)
                caixa.append(Gtk.Image(icon_name=icone))
                caixa.append(Gtk.Label(label=texto))
                self.modo.add(Adw.Toggle(name=nome, child=caixa))
            self.modo.set_active_name("tickets")
            self.modo.connect("notify::active-name", lambda g, _p: self.trocar("planilha" if g.get_active_name() == "horas" else self.ultimo_filtro))
            self.topo_compacto.append(self.modo)
            self.chips = Chips([(i, n, ICONES.get(i, "edit-find-symbolic")) for i, n, _j in self.api.filtros], self.filtro, self.trocar)
            self.topo_compacto.append(self.chips)
            self.append(self.topo_compacto)
            self.append(self.conteudo)
            self.interno.conectar(self._tela_mudou)
        else:
            self.externo = Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL, wide_handle=True, hexpand=True,
                                     resize_start_child=False, shrink_start_child=False, shrink_end_child=False)
            self.externo.set_start_child(self._filtros())
            self.externo.set_end_child(self.conteudo)
            self.append(self.externo)

    def get_position(self) -> int:
        return 0 if self.compacto else self.externo.get_position()

    def set_position(self, valor: int) -> None:
        if not self.compacto:
            self.externo.set_position(valor)

    # ── filtros ─────────────────────────────────────────────────

    def _filtros(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, width_request=200)
        caixa.add_css_class("lateral")
        self.nav = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE, margin_top=8)
        self.nav.add_css_class("navigation-sidebar")
        for id_, nome, _jql in self.api.filtros:
            self.nav.append(self._item_nav(id_, nome, ICONES.get(id_, "edit-find-symbolic")))
        sep = Gtk.ListBoxRow(selectable=False, activatable=False)
        sep.set_child(Gtk.Separator(margin_top=6, margin_bottom=6, valign=Gtk.Align.CENTER))  # sem CENTER, a linha esticava num bloco
        self.nav.append(sep)
        self.nav.append(self._item_nav("planilha", "Planilha de horas", "x-office-spreadsheet-symbolic"))
        self.nav.select_row(self.nav.get_row_at_index(0))
        self.nav.connect("row-selected", lambda _l, linha: linha and hasattr(linha, "filtro") and self.trocar(linha.filtro))
        caixa.append(self.nav)
        caixa.append(Gtk.Box(vexpand=True))
        self.quem = rotulo("", "meta", margin_start=14, margin_bottom=12, ellipsize=3)
        caixa.append(self.quem)
        return caixa

    def _item_nav(self, id_, nome, icone) -> Gtk.ListBoxRow:
        linha = Gtk.ListBoxRow()
        linha.filtro = id_
        b = Gtk.Box(spacing=10, margin_top=4, margin_bottom=4)
        b.append(Gtk.Image(icon_name=icone))
        b.append(rotulo(nome, hexpand=True))
        linha.set_child(b)
        return linha

    def _tela_mudou(self) -> None:
        """Lateral: com um ticket aberto, os filtros somem; voltando dele, volta-se
        para onde estava (inclusive a planilha)."""
        no_ticket = self.interno.no_fim()
        self.topo_compacto.set_visible(not no_ticket)
        if not no_ticket and self.filtro == "planilha":
            self.conteudo.set_visible_child_name("planilha")

    def trocar(self, filtro: str) -> None:
        if not filtro or filtro == self.filtro:
            return
        self.filtro = filtro
        if self.compacto:
            if filtro != "planilha":
                self.ultimo_filtro = filtro
                self.chips.ativar(filtro)
            self.chips.set_visible(filtro != "planilha")
            if self.modo.get_active_name() != ("horas" if filtro == "planilha" else "tickets"):
                self.modo.set_active_name("horas" if filtro == "planilha" else "tickets")
        if filtro == "planilha":
            self.conteudo.set_visible_child_name("planilha")
            self.planilha.carregar()
        else:
            self.conteudo.set_visible_child_name("tickets")
            self.carregar(forcar=True)

    # ── lista ───────────────────────────────────────────────────

    def _lista(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, width_request=0 if self.compacto else 320)
        topo = Gtk.Box(spacing=8, margin_start=16, margin_end=10, margin_top=2 if self.compacto else 12)
        textos = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True)
        # Na lateral, o nome do filtro já está no chip
        self.titulo = rotulo("Minha sprint", "title-2", visible=not self.compacto)
        textos.append(self.titulo)
        self.subtitulo = rotulo("", "meta", ellipsize=3)
        textos.append(self.subtitulo)
        topo.append(textos)
        atualizar = Gtk.Button(icon_name="view-refresh-symbolic", tooltip_text="Atualizar (Ctrl+R)", valign=Gtk.Align.CENTER,
                               visible=not self.compacto)  # na lateral, fica no cabeçalho
        atualizar.add_css_class("flat")
        atualizar.connect("clicked", lambda *_: self.carregar(forcar=True))
        # Separar por dia (pela última atualização do ticket); a escolha fica salva
        self.por_dia = Gtk.ToggleButton(icon_name="x-office-calendar-symbolic", valign=Gtk.Align.CENTER,
                                        tooltip_text="Separar por dia (última atualização)",
                                        active=self.janela.armazem.preferencia("jira_por_dia", False) is True)
        self.por_dia.add_css_class("flat")
        self.por_dia.connect("toggled", lambda b: (self.janela.armazem.definir_preferencia("jira_por_dia", b.get_active()), self._preencher()))
        topo.append(self.por_dia)
        topo.append(atualizar)
        caixa.append(topo)
        self.busca = Gtk.SearchEntry(placeholder_text="Filtrar, ou abrir um ticket: ARCH-123", margin_start=14, margin_end=14)
        self.busca.connect("search-changed", self._buscar)
        self.busca.connect("activate", self._abrir_chave)
        caixa.append(self.busca)
        self.lista = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)
        self.lista.add_css_class("navigation-sidebar")
        self.lista.connect("row-activated" if self.compacto else "row-selected", self._escolheu)
        separar_por_dia(self.lista)
        self.estado = Adw.StatusPage(vexpand=True)
        self.estado.add_css_class("compact")
        self.carregando = Adw.Spinner(halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER, width_request=32, height_request=32)
        self.pilha = Gtk.Stack(transition_type=Gtk.StackTransitionType.CROSSFADE, transition_duration=150)
        self.pilha.add_named(Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.lista), "lista")
        self.pilha.add_named(self.estado, "estado")
        self.pilha.add_named(self.carregando, "carregando")
        caixa.append(self.pilha)
        return caixa

    def ativar(self) -> None:
        """A aba ficou visível: carrega na primeira vez (ou se ficou velha)."""
        if not self.api.configurado():
            self.conteudo.set_visible_child_name("semconfig")
            return
        if self.filtro == "planilha":
            self.planilha.carregar()
        elif not self.issues or dt.datetime.now().timestamp() - self.carregado_em > 120:
            self.carregar()
        if not self.quem.get_text():
            self.api.nome(lambda n, _e: n and (self.quem.set_text(n), self.janela.atualizar_cabecalho()))

    def carregar(self, forcar: bool = False) -> None:
        if not self.api.configurado():
            self.conteudo.set_visible_child_name("semconfig")
            return
        nome = next((n for i, n, _ in self.api.filtros if i == self.filtro), "")
        self.titulo.set_text(nome)
        self.subtitulo.set_text("")
        self.pilha.set_visible_child_name("carregando")
        pedido = self.filtro

        def chegou(lista, erro):
            if pedido != self.filtro:
                return
            self.carregado_em = dt.datetime.now().timestamp()
            if erro:
                self.issues = []
                mensagens = {"semchave": "Falta salvar a chave do Jira nas Configurações do plugin.",
                             "semconfig": "Configure o Jira nas Configurações do plugin."}
                self.estado.set_icon_name("network-error-symbolic")
                self.estado.set_title("Não deu para carregar")
                self.estado.set_description(mensagens.get(erro, erro))
                self.pilha.set_visible_child_name("estado")
                return
            self.issues = lista or []
            self.sem_sprint = False
            if pedido == "sprint" and self.api.quadro and self.api._sprint:
                s = self.api._sprint[2]
                if s and s.get("futura"):
                    self.subtitulo.set_text(s["nome"] + " · ainda não iniciada")
                elif s:
                    fim = dt.date.fromisoformat(s["fim"]) if s.get("fim") else None
                    self.subtitulo.set_text(s["nome"] + (f" · até {fim.day} {MESES[fim.month - 1]}" if fim else ""))
                else:
                    self.sem_sprint = True
            self._preencher()
        self.api.buscar_filtro(self.filtro, chegou)

    def _buscar(self, entrada) -> None:
        self.consulta = normalizar(entrada.get_text().strip())
        self._preencher()

    def _abrir_chave(self, entrada) -> None:
        texto = entrada.get_text().strip().upper()
        if "-" in texto and texto.split("-")[-1].isdigit():
            self.abrir(texto)

    def _preencher(self) -> None:
        self._montando = True
        self.lista.remove_all()
        escolher = None
        n = 0
        visiveis = [i for i in self.issues if not self.consulta or self.consulta in normalizar(f"{i['key']} {i['resumo']}")]
        por_dia = self.por_dia.get_active()
        self.lista.contagem_dia = {}
        if por_dia:
            visiveis.sort(key=lambda i: -int(i.get("atualizado") or 0))
            for i in visiveis:
                dia = dia_de(int(i["atualizado"])) if i.get("atualizado") else None
                self.lista.contagem_dia[dia] = self.lista.contagem_dia.get(dia, 0) + 1
        for i in visiveis:
            linha = self._linha(i, por_dia)
            self.lista.append(linha)
            n += 1
            if i["key"] == self.atual:
                escolher = linha
        if n == 0:
            self.estado.set_icon_name("edit-find-symbolic")
            self.estado.set_title("Nada encontrado" if self.consulta else "Nada aqui")
            if self.consulta:
                self.estado.set_description("Enter com uma chave (ARCH-123) abre o ticket.")
            elif self.filtro == "sprint" and getattr(self, "sem_sprint", False):
                self.estado.set_title("Nenhuma sprint")
                self.estado.set_description("O quadro não tem sprint ativa nem planejada.")
            else:
                self.estado.set_description("Tente outro filtro.")
            self.pilha.set_visible_child_name("estado")
        else:
            self.pilha.set_visible_child_name("lista")
        if escolher:
            self.lista.select_row(escolher)
        self._montando = False

    def _linha(self, i: dict, por_dia: bool = False) -> Gtk.ListBoxRow:
        linha = Gtk.ListBoxRow()
        linha.chave = i["key"]
        linha.dia = dia_de(int(i["atualizado"])) if por_dia and i.get("atualizado") else None
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=3, margin_top=6, margin_bottom=6, margin_start=6, margin_end=6)
        topo = Gtk.Box(spacing=8)
        topo.append(rotulo(i["key"], "chave"))
        topo.append(_status(i))
        topo.append(Gtk.Box(hexpand=True))
        if i.get("atualizado"):
            # Separado por dia, o dia já está no separador: aqui só a hora
            quando = GLib.DateTime.new_from_unix_local(int(i["atualizado"])).format("%H:%M") if por_dia else relativo(int(i["atualizado"]))
            topo.append(rotulo(quando, "nota-tempo"))
        caixa.append(topo)
        caixa.append(rotulo(i["resumo"], wrap=True, lines=2, ellipsize=3))
        meta = []
        if i.get("prioridade"):
            meta.append(f"⚑ {i['prioridade']}")
        if i.get("gasto") or i.get("estimado"):
            meta.append(f"⏱ {formatar_duracao(i.get('gasto') or 0)}" + (f" / {formatar_duracao(i['estimado'])}" if i.get("estimado") else ""))
        if meta:
            caixa.append(rotulo("   ".join(meta), "meta"))
        linha.set_child(caixa)
        # Botão direito: abrir no Jira, copiar link/chave
        clique = Gtk.GestureClick(button=Gdk.BUTTON_SECONDARY)
        clique.connect("pressed", lambda _g, _n, x, y, w=linha, k=i["key"]: self._menu_ticket(w, k, x, y))
        linha.add_controller(clique)
        return linha

    def abrir_no_jira(self, chave: str) -> None:
        Gtk.UriLauncher.new(self.api.url_ticket(chave)).launch(self.get_root(), None, None)

    def copiar_link(self, chave: str) -> None:
        self.get_clipboard().set(self.api.url_ticket(chave))
        self.janela.avisar(f"Link de {chave} copiado", tempo=2)

    def _menu_ticket(self, linha, chave: str, x: float, y: float) -> None:
        pop = Gtk.Popover()
        pop.set_parent(linha)
        r = Gdk.Rectangle()
        r.x, r.y, r.width, r.height = int(x), int(y), 1, 1
        pop.set_pointing_to(r)
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, margin_top=6, margin_bottom=6, margin_start=6, margin_end=6)
        for icone, texto, funcao in (("web-browser-symbolic", "Abrir no Jira", lambda: self.abrir_no_jira(chave)),
                                     ("edit-copy-symbolic", "Copiar link", lambda: self.copiar_link(chave)),
                                     ("edit-copy-symbolic", "Copiar a chave", lambda: (self.get_clipboard().set(chave),
                                                                                       self.janela.avisar(f"{chave} copiada", tempo=2)))):
            b = Gtk.Button()
            b.add_css_class("flat")
            b.set_child(Adw.ButtonContent(icon_name=icone, label=texto, halign=Gtk.Align.START))
            b.connect("clicked", lambda *_, f=funcao: (pop.popdown(), f()))
            caixa.append(b)
        pop.set_child(caixa)
        pop.connect("closed", lambda p: GLib.idle_add(p.unparent))
        pop.popup()

    def _escolheu(self, _lista, linha) -> None:
        if not self._montando and linha is not None and hasattr(linha, "chave"):
            self.abrir(linha.chave)

    def abrir(self, chave: str, dia: str | None = None) -> None:
        self.atual = chave
        if self.filtro == "planilha":
            self.conteudo.set_visible_child_name("tickets")
        self.detalhe.abrir(chave, dia)
        self.interno.mostrar_fim()

    def recarregar_de_fora(self) -> None:
        pass


class DetalheJira(Gtk.ScrolledWindow):
    def __init__(self, pagina: PaginaJira) -> None:
        super().__init__(hscrollbar_policy=Gtk.PolicyType.NEVER, width_request=0 if pagina.compacto else 360)
        self.pagina = pagina
        self.api = pagina.api
        self.issue: dict | None = None
        self.duracao: int | None = None
        self.dias: set[str] = set()
        self.semana = 0
        margem = 14 if pagina.compacto else 22
        self.corpo = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14, margin_top=16, margin_bottom=24, margin_start=margem, margin_end=margem)
        self.set_child(Adw.Clamp(maximum_size=680, child=self.corpo))
        self._vazio()

    def _vazio(self) -> None:
        esvaziar(self.corpo)
        self.corpo.append(Adw.StatusPage(icon_name="view-list-symbolic", title="Escolha um ticket",
                                         description="Ou digite a chave (ex.: ARCH-123) na busca."))

    def abrir(self, chave: str, dia: str | None = None) -> None:
        esvaziar(self.corpo)
        self.corpo.append(Adw.Spinner(halign=Gtk.Align.CENTER, margin_top=40, width_request=32, height_request=32))
        self.dias = {dia or dt.date.today().isoformat()}
        self.semana = 0 if not dia else (dt.date.fromisoformat(dia) - (dt.date.today() - dt.timedelta(days=dt.date.today().weekday()))).days // 7
        self.duracao = None

        def chegou(issue, erro):
            if self.pagina.atual != chave:
                return
            if erro:
                esvaziar(self.corpo)
                self.corpo.append(Adw.StatusPage(icon_name="network-error-symbolic", title="Não deu para abrir", description=erro))
                return
            self.issue = issue
            self.montar()
        self.api.issue(chave, chegou)

    def _cartao(self, titulo: str, *filhos) -> Gtk.Widget:
        c = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        c.add_css_class("cartao")
        c.append(rotulo(titulo, "heading"))
        for f in filhos:
            c.append(f)
        return c

    def montar(self) -> None:
        i = self.issue
        esvaziar(self.corpo)
        topo = Gtk.Box(spacing=8)
        # A chave é um link para o ticket no Jira
        chave = Gtk.Button(tooltip_text="Abrir no Jira", valign=Gtk.Align.CENTER)
        chave.add_css_class("flat")
        chave.add_css_class("chave-link")
        chave.set_child(rotulo(i["key"], "chave"))
        chave.connect("clicked", lambda *_: self.pagina.abrir_no_jira(i["key"]))
        topo.append(chave)
        topo.append(_status(i))
        topo.append(rotulo(i.get("tipo", ""), "meta", hexpand=True))
        self.corpo.append(topo)
        self.corpo.append(rotulo(i["resumo"], "title-2", wrap=True, selectable=True))
        meta = " · ".join(x for x in (i.get("prioridade") and f"⚑ {i['prioridade']}", i.get("responsavel"), i.get("projeto")) if x)
        if meta:
            self.corpo.append(rotulo(meta, "meta"))
        acoes = Gtk.Box(spacing=6)
        abrir = Gtk.Button(tooltip_text=self.api.url_ticket(i["key"]))
        abrir.set_child(Adw.ButtonContent(icon_name="web-browser-symbolic", label="Abrir no Jira"))
        abrir.add_css_class("suggested-action")
        abrir.connect("clicked", lambda *_: self.pagina.abrir_no_jira(i["key"]))
        acoes.append(abrir)
        copiar = Gtk.Button(tooltip_text="Copiar o link do ticket")
        copiar.set_child(Adw.ButtonContent(icon_name="edit-copy-symbolic", label="Copiar link"))
        copiar.connect("clicked", lambda *_: self.pagina.copiar_link(i["key"]))
        acoes.append(copiar)
        self.corpo.append(acoes)

        gasto, estimado = i.get("gasto") or 0, i.get("estimado") or 0
        tempo = Gtk.Box(homogeneous=True)
        numeros = [(formatar_duracao(gasto), "gasto"), (formatar_duracao(estimado) if estimado else "—", "estimado")]
        if estimado:
            numeros.append((formatar_duracao(abs(estimado - gasto)), "restante" if gasto <= estimado else "a mais"))
        for valor, legenda in numeros:
            b = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            b.append(rotulo(valor, "title-3", "numero"))
            b.append(rotulo(legenda, "meta"))
            tempo.append(b)
        filhos = [tempo]
        if estimado:
            barra = Gtk.ProgressBar(fraction=min(1.0, gasto / estimado))
            barra.add_css_class("barra-progresso")
            if gasto > estimado:
                barra.add_css_class("estourou")
            filhos.append(barra)
        self.corpo.append(self._cartao("Tempo", *filhos))
        self.corpo.append(self._apontar())

        if i.get("worklogs"):
            caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
            for w in i["worklogs"][:6]:
                quando = dt.datetime.fromtimestamp(w["inicio"]).strftime("%d/%m") if w.get("inicio") else ""
                linha = Gtk.Box(spacing=8)
                linha.append(rotulo(formatar_duracao(w["segundos"]), "numero", width_chars=7))
                linha.append(rotulo(quando, "meta", width_chars=6))
                linha.append(rotulo(w["autor"] + (f" — {w['comentario']}" if w.get("comentario") else ""), "meta", hexpand=True, ellipsize=3))
                caixa.append(linha)
            self.corpo.append(self._cartao("Últimos apontamentos", caixa))
        if i.get("descricao"):
            self.corpo.append(self._cartao("Descrição", rotulo(i["descricao"], wrap=True, selectable=True)))

    def _apontar(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        caixa.append(rotulo("QUANTO", "rotulo-campo"))
        # Uma fileira de botões iguais (com pouco recuo, cabem os 6 até na lateral mais estreita)
        duracoes = Gtk.Box(spacing=4, homogeneous=True)
        for texto, seg in DURACOES:
            b = Gtk.ToggleButton(label=texto, active=self.duracao == seg)
            b.add_css_class("duracao")
            b.connect("clicked", lambda *_, s=seg: self._escolher_duracao(s))
            duracoes.append(b)
        caixa.append(duracoes)
        self.entrada_duracao = Gtk.Entry(placeholder_text="ou digite o tempo: 1h30, 45m")
        if self.duracao and self.duracao not in [s for _, s in DURACOES]:
            self.entrada_duracao.set_text(formatar_duracao(self.duracao))
        self.entrada_duracao.connect("changed", lambda e: self._digitou_duracao(e.get_text()))
        caixa.append(self.entrada_duracao)

        # Quando: a semana no cabeçalho (‹ 26–30 out ›) e os 5 dias em botões iguais
        semana = self.api.semana(self.semana)
        hoje = dt.date.today().isoformat()
        cab = Gtk.Box(spacing=2, margin_top=4)
        cab.append(rotulo("QUANDO", "rotulo-campo", hexpand=True, valign=Gtk.Align.CENTER))
        a, z = dt.date.fromisoformat(semana[0]), dt.date.fromisoformat(semana[4])
        intervalo = f"{a.day}–{z.day} {MESES[z.month - 1]}" if a.month == z.month else f"{a.day} {MESES[a.month - 1]} – {z.day} {MESES[z.month - 1]}"
        for icone, passo, dica, pode in (("go-previous-symbolic", -1, "Semana anterior", True), (None, 0, "", True),
                                         ("go-next-symbolic", 1, "Próxima semana", self.semana < 0)):
            if icone is None:
                cab.append(rotulo(intervalo, "meta", valign=Gtk.Align.CENTER))
                continue
            b = Gtk.Button(icon_name=icone, tooltip_text=dica, sensitive=pode)
            b.add_css_class("flat")
            b.connect("clicked", lambda *_, p=passo: self._mudar_semana(p))
            cab.append(b)
        caixa.append(cab)
        dias = Gtk.Box(spacing=4, homogeneous=True)
        for d in semana[:5]:
            b = Gtk.ToggleButton(active=d in self.dias, sensitive=d <= hoje, tooltip_text=_dia_curto(d))
            b.add_css_class("dia-botao")
            if d == hoje:
                b.add_css_class("hoje")
            nome, numero = _dia_curto(d).split(" ", 1)
            conteudo = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            conteudo.append(rotulo(nome, "dia-sem", xalign=0.5))
            conteudo.append(rotulo(numero, "dia-num", "numero", xalign=0.5))
            b.set_child(conteudo)
            b.connect("toggled", lambda bt, d=d: self._marcar_dia(d, bt.get_active()))
            dias.append(b)
        caixa.append(dias)
        texto_anterior = self.comentario.get_text() if getattr(self, "comentario", None) else ""
        self.comentario = Gtk.Entry(placeholder_text="O que foi feito? (opcional)", text=texto_anterior, margin_top=4)
        caixa.append(self.comentario)
        self.botao_apontar = Gtk.Button()
        self.botao_apontar.add_css_class("suggested-action")
        self.botao_apontar.connect("clicked", lambda *_: self._apontar_agora())
        caixa.append(self.botao_apontar)
        self._atualizar_botao()
        return self._cartao("Apontar horas", caixa)

    def _escolher_duracao(self, seg: int) -> None:
        self.duracao = None if self.duracao == seg else seg
        self.montar()

    def _digitou_duracao(self, texto: str) -> None:
        self.duracao = ler_duracao(texto)
        self._atualizar_botao()

    def _marcar_dia(self, d: str, ativo: bool) -> None:
        (self.dias.add if ativo else self.dias.discard)(d)
        self._atualizar_botao()

    def _mudar_semana(self, passo: int) -> None:
        self.semana = min(0, self.semana + passo)
        self.montar()

    def _atualizar_botao(self) -> None:
        n = len(self.dias)
        if not self.duracao:
            texto, ok = "Escolha o tempo", False
        elif n == 0:
            texto, ok = "Escolha o(s) dia(s)", False
        elif n == 1:
            texto, ok = f"Apontar {formatar_duracao(self.duracao)}", True
        else:
            texto, ok = f"Apontar {formatar_duracao(self.duracao)} × {n} dias ({formatar_duracao(self.duracao * n)})", True
        self.botao_apontar.set_label(texto)
        self.botao_apontar.set_sensitive(ok)

    def _apontar_agora(self) -> None:
        i, seg, dias = self.issue, self.duracao, sorted(self.dias)
        self.botao_apontar.set_sensitive(False)
        self.botao_apontar.set_label("Apontando…")

        def feito(resultado, erro):
            ok, erro1 = resultado or (0, erro)
            if ok:
                self.pagina.janela.avisar(f"Apontado {formatar_duracao(seg)} em {i['key']}" + (f" ({ok} dias)" if ok > 1 else ""))
            if erro1:
                self.pagina.janela.avisar(f"Não apontou: {erro1}")
            self.pagina.planilha.sujo = True
            self.abrir(i["key"])
        self.api.apontar(i["key"], seg, dias, self.comentario.get_text(), feito)


class Planilha(Gtk.Box):
    """Minhas horas da semana por ticket e dia, com a meta de cada dia."""

    def __init__(self, pagina: PaginaJira) -> None:
        margem = 10 if pagina.compacto else 18
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=10, margin_top=14, margin_start=margem, margin_end=margem)
        self.pagina = pagina
        self.api = pagina.api
        self.semana = 0
        self.dados = None
        self.sujo = True
        topo = Gtk.Box(spacing=6)
        for icone, passo, dica in (("go-previous-symbolic", -1, "Semana anterior"), ("go-next-symbolic", 1, "Próxima semana")):
            b = Gtk.Button(icon_name=icone, tooltip_text=dica)
            b.add_css_class("flat")
            b.connect("clicked", lambda *_, p=passo: self._mudar(p))
            topo.append(b)
        textos = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True, valign=Gtk.Align.CENTER)
        self.rotulo_semana = rotulo("", "title-4")
        self.quando_semana = rotulo("", "meta")
        textos.append(self.rotulo_semana)
        textos.append(self.quando_semana)
        topo.append(textos)
        hoje_b = Gtk.Button(label="Hoje")
        hoje_b.add_css_class("flat")
        hoje_b.connect("clicked", lambda *_: self._mudar(-self.semana))
        topo.append(hoje_b)
        atualizar = Gtk.Button(icon_name="view-refresh-symbolic", tooltip_text="Atualizar",
                               visible=not pagina.compacto)  # na lateral, fica no cabeçalho
        atualizar.add_css_class("flat")
        atualizar.connect("clicked", lambda *_: self.carregar(forcar=True))
        topo.append(atualizar)
        self.append(topo)
        # Na lateral, o resumo vira um cartão dentro da rolagem (com os dias e os tickets)
        self.resumo = rotulo("", "heading", visible=not pagina.compacto)
        self.append(self.resumo)
        self.progresso = Gtk.ProgressBar(visible=not pagina.compacto)
        self.progresso.add_css_class("barra-progresso")
        self.append(self.progresso)
        self.grade = Gtk.Grid(column_spacing=2, row_spacing=2, margin_top=8, margin_bottom=20)
        self.compacta = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12, margin_top=4, margin_bottom=20)
        self.pilha = Gtk.Stack(vexpand=True, transition_type=Gtk.StackTransitionType.CROSSFADE, transition_duration=150)
        if pagina.compacto:
            self.pilha.add_named(Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.compacta), "grade")
        else:
            self.pilha.add_named(Gtk.ScrolledWindow(child=self.grade), "grade")
        self.pilha.add_named(Adw.Spinner(halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER, width_request=32, height_request=32), "carregando")
        self.estado = Adw.StatusPage()
        self.pilha.add_named(self.estado, "estado")
        self.append(self.pilha)

    def _mudar(self, passo: int) -> None:
        if passo:
            self.semana += passo
            self.carregar(forcar=True)

    def carregar(self, forcar: bool = False) -> None:
        if not forcar and not self.sujo and self.dados is not None:
            return
        dias = self.api.semana(self.semana)
        a, z = dt.date.fromisoformat(dias[0]), dt.date.fromisoformat(dias[-1])
        quando = {0: "esta semana", -1: "semana passada"}.get(self.semana, f"há {-self.semana} semanas" if self.semana < 0 else "")
        self.rotulo_semana.set_text(f"{a.day} {MESES[a.month - 1]} – {z.day} {MESES[z.month - 1]}")
        self.quando_semana.set_text(quando)
        self.quando_semana.set_visible(bool(quando))
        self.pilha.set_visible_child_name("carregando")
        pedido = self.semana

        def chegou(dados, erro):
            if pedido != self.semana:
                return
            if erro:
                self.estado.set_icon_name("network-error-symbolic")
                self.estado.set_title("Não deu para carregar")
                self.estado.set_description(erro)
                self.pilha.set_visible_child_name("estado")
                return
            self.dados, self.sujo = dados, False
            self.montar(dias)
        self.api.planilha(dias, chegou)

    def _montar_lateral(self, dias, jornada, hoje, total, meta_total, falta) -> None:
        """Lateral: resumo grande, uma barrinha por dia (enche até a meta) e os tickets."""
        esvaziar(self.compacta)
        cartao = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        cartao.add_css_class("cartao")
        linha = Gtk.Box(spacing=6)
        linha.append(rotulo(horas_curtas(total) or "0h", "numero-grande", "numero"))
        linha.append(rotulo(f"de {horas_curtas(meta_total) or '0h'}", "meta", valign=Gtk.Align.END, margin_bottom=5, hexpand=True))
        batida = falta == 0 and meta_total
        linha.append(rotulo("meta batida ✓" if batida else f"faltam {horas_curtas(falta)}", "meta-batida" if batida else "heading",
                            valign=Gtk.Align.END, margin_bottom=5))
        cartao.append(linha)
        barra = Gtk.ProgressBar(fraction=min(1.0, total / meta_total) if meta_total else 0)
        barra.add_css_class("barra-progresso")
        cartao.append(barra)
        self.compacta.append(cartao)

        totais = self.dados["totais"]
        faixa = Gtk.Box(spacing=6, homogeneous=True, margin_start=4, margin_end=4)
        for i, d in enumerate(dias):
            seg, meta = totais.get(d, 0), jornada[i] * 3600
            if i >= 5 and not seg and not meta:
                continue  # fim de semana só aparece se tiver meta ou hora
            col = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
            col.add_css_class("dia-coluna")
            if d == hoje:
                col.add_css_class("hoje")
            nome, numero = _dia_curto(d).split(" ", 1)
            col.append(rotulo(nome, "dia-sem", xalign=0.5))
            vertical = Gtk.ProgressBar(orientation=Gtk.Orientation.VERTICAL, inverted=True, halign=Gtk.Align.CENTER,
                                       fraction=min(1.0, seg / meta) if meta else (1.0 if seg else 0.0),
                                       tooltip_text=f"{_dia_curto(d)}: {horas_curtas(seg) or '0h'} de {horas_curtas(meta) or '0h'}")
            vertical.add_css_class("barra-dia")
            if meta and seg >= meta:
                vertical.add_css_class("dia-ok")
            elif meta and d < hoje:
                vertical.add_css_class("dia-falta")
            col.append(vertical)
            col.append(rotulo(horas_curtas(seg) or "–", "numero", "total", xalign=0.5))
            col.append(rotulo(numero, "meta", xalign=0.5))
            faixa.append(col)
        self.compacta.append(faixa)

        linhas = sorted(self.dados["linhas"], key=lambda x: -x["total"])
        self.compacta.append(rotulo(f"TICKETS · {len(linhas)}" if linhas else "TICKETS", "rotulo-campo", margin_top=4))
        if not linhas:
            self.compacta.append(rotulo("Nenhuma hora apontada nesta semana. Abra um ticket e aponte — dá para marcar vários dias de uma vez.",
                                        "meta", wrap=True))
        for item in linhas:
            botao = Gtk.Button(tooltip_text="Abrir o ticket")
            botao.add_css_class("flat")
            botao.add_css_class("ticket-hora")
            caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
            topo = Gtk.Box(spacing=8)
            topo.append(rotulo(item["key"], "chave", hexpand=True))
            topo.append(rotulo(horas_curtas(item["total"]), "numero", "total"))
            caixa.append(topo)
            caixa.append(rotulo(item["resumo"], ellipsize=3))
            quando = "  ·  ".join(f"{_dia_curto(d).split(' ')[0]} {horas_curtas(seg)}" for d in dias if (seg := item["dias"].get(d)))
            caixa.append(rotulo(quando, "meta"))
            botao.set_child(caixa)
            botao.connect("clicked", lambda *_, k=item["key"]: self.pagina.abrir(k))
            self.compacta.append(botao)

    def montar(self, dias: list[str]) -> None:
        esvaziar(self.grade)
        jornada = self.api.jornada()
        hoje = dt.date.today().isoformat()
        meta_total = sum(jornada.values()) * 3600
        total = self.dados["total"]
        falta = max(0, meta_total - total)
        self.resumo.set_text(f"{horas_curtas(total) or '0m'} de {horas_curtas(meta_total) or '0h'}" + ("  ·  meta batida ✓" if falta == 0 and meta_total else f"  ·  faltam {horas_curtas(falta)}"))
        self.progresso.set_fraction(min(1.0, total / meta_total) if meta_total else 0)
        if self.pagina.compacto:
            self._montar_lateral(dias, jornada, hoje, total, meta_total, falta)
            self.pilha.set_visible_child_name("grade")
            return

        compacto = self.pagina.compacto
        # Na lateral: só a chave do ticket, colunas estreitas e o fim de semana só
        # se tiver meta ou hora — assim a semana cabe sem rolar de lado
        visiveis = [(i, d) for i, d in enumerate(dias) if not compacto or i < 5 or jornada[i] or self.dados["totais"].get(d, 0)]
        col_total = len(visiveis) + 1
        apertada = ("celula-compacta",) if compacto else ()

        def cel(texto, coluna, linha, *classes, largura=None, alinhar=0.5):
            r = rotulo(texto, "celula", *apertada, *classes, xalign=alinhar)
            if largura:
                r.set_size_request(largura, -1)
            self.grade.attach(r, coluna, linha, 1, 1)
            return r

        cel("TICKET", 0, 0, "celula-cabecalho", largura=None if compacto else 280, alinhar=0)
        for pos, (_i, d) in enumerate(visiveis, start=1):
            r = cel(_dia_curto(d).replace(" ", "\n") if compacto else _dia_curto(d), pos, 0, "celula-cabecalho", largura=None if compacto else 64)
            if d == hoje:
                r.add_css_class("accent")
        cel("TOTAL", col_total, 0, "celula-cabecalho", largura=None if compacto else 70)
        # Meta por dia (clicar muda)
        cel("Meta", 0, 1, "meta", alinhar=0)
        for pos, (i, _d) in enumerate(visiveis, start=1):
            texto = horas_curtas(jornada[i] * 3600) or "—"
            if compacto:
                # Botão não cabe na coluna estreita: a meta se muda na janela grande
                cel(texto, pos, 1, "meta").set_tooltip_text("Meta do dia (mude na janela grande)")
                continue
            b = Gtk.MenuButton(label=texto, tooltip_text="Horas esperadas neste dia da semana")
            b.add_css_class("flat")
            ajuste = Gtk.SpinButton.new_with_range(0, 24, 0.5)
            ajuste.set_value(jornada[i])
            ajuste.connect("value-changed", lambda s, c=i: (self.api.definir_jornada(c, s.get_value()), self.montar(dias)))
            b.set_popover(Gtk.Popover(child=ajuste))
            self.grade.attach(b, pos, 1, 1, 1)
        cel(horas_curtas(meta_total), col_total, 1, "meta")
        linha = 2
        for item in self.dados["linhas"]:
            nome = Gtk.Button(halign=Gtk.Align.FILL, tooltip_text=f"{item['key']} — {item['resumo']}" if compacto else "Abrir o ticket")
            nome.add_css_class("flat")
            caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            caixa.append(rotulo(item["key"], "chave"))
            if compacto:
                nome.add_css_class("celula-compacta")
            else:
                caixa.append(rotulo(item["resumo"], "meta", ellipsize=3, max_width_chars=34))
            nome.set_child(caixa)
            nome.connect("clicked", lambda *_, k=item["key"]: self.pagina.abrir(k))
            self.grade.attach(nome, 0, linha, 1, 1)
            for pos, (_i, d) in enumerate(visiveis, start=1):
                cel(horas_curtas(item["dias"].get(d, 0)), pos, linha, "numero")
            cel(horas_curtas(item["total"]), col_total, linha, "numero", "total")
            linha += 1
        if not self.dados["linhas"]:
            aviso = rotulo("Nenhuma hora apontada nesta semana. Abra um ticket e aponte — dá para marcar vários dias de uma vez.",
                           "celula", "meta", wrap=True)
            self.grade.attach(aviso, 0, linha, col_total + 1, 1)
            linha += 1
        cel("Total", 0, linha, "total", alinhar=0)
        for pos, (i, d) in enumerate(visiveis, start=1):
            seg = self.dados["totais"].get(d, 0)
            esperado = jornada[i] * 3600
            r = cel(horas_curtas(seg) or ("0" if esperado else "–"), pos, linha, "numero", "total")
            if esperado and seg >= esperado:
                r.add_css_class("meta-batida")
            elif esperado and d < hoje:
                r.add_css_class("meta-falta")
        cel(horas_curtas(total) or "0", col_total, linha, "numero", "total")
        self.pilha.set_visible_child_name("grade")
