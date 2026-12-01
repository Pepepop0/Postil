"""Aba Tarefas: visões | lista (com captura rápida) | detalhes da tarefa."""

from __future__ import annotations

import datetime as dt

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, GLib, Gtk  # noqa: E402

from armazem import CORES  # noqa: E402
from comum import PRIORIDADES, Chips, Dividido, barra_detalhe, bolinha, esvaziar, hoje, relativo, rotulo, rotulo_data, tipo_prazo  # noqa: E402
from editor import Editor  # noqa: E402
from tarefas import NOME_REPETICAO, REPETICOES, VISOES, interpretar  # noqa: E402


def _somar(dias: int) -> str:
    return (dt.date.today() + dt.timedelta(days=dias)).isoformat()


def _proxima_segunda() -> str:
    h = dt.date.today()
    return (h + dt.timedelta(days=7 - h.weekday())).isoformat()


def _sabado() -> str:
    h = dt.date.today()
    return (h + dt.timedelta(days=(5 - h.weekday()) % 7)).isoformat()


ATALHOS_PRAZO = [("Hoje", lambda: hoje()), ("Amanhã", lambda: _somar(1)), ("Fim de semana", _sabado), ("Próx. semana", _proxima_segunda)]


def _ponto(cor: str) -> Gtk.Widget:
    p = Gtk.Box(width_request=8, height_request=8, valign=Gtk.Align.CENTER)
    p.add_css_class("bolinha")
    p.add_css_class(f"cor-{cor}")
    p.set_size_request(8, 8)
    return p


class PaginaTarefas(Gtk.Box):
    def __init__(self, janela, compacto: bool = False) -> None:
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.janela = janela
        self.tarefas = janela.tarefas
        self.compacto = compacto
        self.visao = "hoje"
        self.selecionada: str | None = None
        self._montando = False
        self.nav = None
        self.contagens = {}  # só a coluna de visões (janela grande) tem contadores
        lista = self._lista()
        self.detalhe = DetalheTarefa(self)
        fim = self.detalhe
        if compacto:
            # Barra fixa em cima do item (não rola junto)
            fim = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            fim.append(barra_detalhe(janela, "Tarefas", lambda: self.interno.voltar()))
            self.detalhe.set_vexpand(True)
            fim.append(self.detalhe)
        self.interno = Dividido(lista, fim, compacto, "Tarefas", "Tarefa")
        if compacto:
            self.append(self.interno)
        else:
            self.externo = Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL, wide_handle=True, hexpand=True,
                                     resize_start_child=False, shrink_start_child=False, shrink_end_child=False)
            self.externo.set_start_child(self._visoes())
            self.externo.set_end_child(self.interno)
            self.append(self.externo)

    def get_position(self) -> int:
        return 0 if self.compacto else self.externo.get_position()

    def set_position(self, valor: int) -> None:
        if not self.compacto:
            self.externo.set_position(valor)

    # ── visões ──────────────────────────────────────────────────

    def _visoes(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, width_request=190)
        caixa.add_css_class("lateral")
        self.nav = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE, margin_top=8)
        self.nav.add_css_class("navigation-sidebar")
        self.contagens = {}
        for id_, nome, icone in VISOES:
            linha = Gtk.ListBoxRow()
            linha.visao = id_
            b = Gtk.Box(spacing=10, margin_top=4, margin_bottom=4)
            b.append(Gtk.Image(icon_name=icone))
            b.append(rotulo(nome, hexpand=True))
            n = rotulo("", "meta")
            self.contagens[id_] = n
            b.append(n)
            linha.set_child(b)
            self.nav.append(linha)
            if id_ == self.visao:
                self.nav.select_row(linha)
        self.nav.connect("row-selected", lambda _l, linha: linha and self.trocar_visao(linha.visao))
        caixa.append(self.nav)
        return caixa

    def trocar_visao(self, visao: str) -> None:
        if visao and visao != self.visao:
            self.visao = visao
            self.atualizar()

    def _marcar_visao(self) -> None:
        """Deixa o seletor de visões (lista ou botões) na visão atual."""
        if self.compacto:
            self.seletor.ativar(self.visao)
            return
        linha = self.nav.get_first_child()
        while linha:
            if getattr(linha, "visao", None) == self.visao:
                self.nav.select_row(linha)
            linha = linha.get_next_sibling()

    # ── lista ───────────────────────────────────────────────────

    def _lista(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, width_request=0 if self.compacto else 320)
        if self.compacto:
            # Na lateral não cabe a coluna de visões: viram chips no topo
            curtos = {"agenda": "Agenda", "concluidas": "Feitas"}
            self.seletor = Chips([(i, curtos.get(i, n), icone) for i, n, icone in VISOES], self.visao, self.trocar_visao,
                                 margin_start=14, margin_end=14, margin_top=4)
            caixa.append(self.seletor)
        # O nome da visão já está no chip (lateral) ou na coluna da esquerda
        topo = Gtk.Box(spacing=8, margin_start=16, margin_end=16, margin_top=12, visible=not self.compacto)
        self.titulo_visao = rotulo("Hoje", "title-2", hexpand=True)
        topo.append(self.titulo_visao)
        self.resumo_visao = rotulo("", "meta")
        topo.append(self.resumo_visao)
        caixa.append(topo)
        self.captura = Gtk.Entry(placeholder_text="Nova tarefa: “Ligar pro João amanhã 15h p1 #pessoal”",
                                 primary_icon_name="list-add-symbolic", margin_start=14, margin_end=14)
        self.captura.add_css_class("captura")
        self.captura.connect("changed", self._captura_mudou)
        self.captura.connect("activate", self._adicionar)
        caixa.append(self.captura)
        self.chips = Gtk.Box(spacing=6, margin_start=16, margin_end=16)
        caixa.append(self.chips)
        self.lista = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)
        self.lista.add_css_class("navigation-sidebar")
        self.lista.connect("row-activated" if self.compacto else "row-selected", self._escolheu)
        self.vazio = Adw.StatusPage(icon_name="object-select-symbolic", title="Tudo em dia", vexpand=True)
        self.vazio.add_css_class("compact")
        self.pilha = Gtk.Stack(transition_type=Gtk.StackTransitionType.CROSSFADE, transition_duration=150)
        self.pilha.add_named(Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.lista), "lista")
        self.pilha.add_named(self.vazio, "vazio")
        caixa.append(self.pilha)
        return caixa

    def _captura_mudou(self, entrada) -> None:
        esvaziar(self.chips)
        texto = entrada.get_text().strip()
        if not texto:
            return
        r = interpretar(texto, self.janela.armazem)
        if r.get("data"):
            tipo = tipo_prazo(r["data"], r.get("hora"))
            self.chips.append(rotulo("📅 " + rotulo_data(r["data"], r.get("hora")), "chip", f"prazo-{tipo}"))
        if r.get("prioridade", 4) < 4:
            nome, curto, _hex = PRIORIDADES[r["prioridade"]]
            self.chips.append(rotulo(f"⚑ {curto} · {nome}", "chip", f"prio-{r['prioridade']}"))
        if r.get("cor"):
            self.chips.append(rotulo("● " + self.janela.armazem.rotulo(r["cor"]), "chip", f"texto-{r['cor']}"))
        if r.get("lembretes"):
            self.chips.append(rotulo("🔔 " + " · ".join(r["lembretes"]), "chip"))
        if r.get("repetir"):
            self.chips.append(rotulo("↻ " + NOME_REPETICAO[r["repetir"]], "chip"))

    def _adicionar(self, entrada) -> None:
        texto = entrada.get_text().strip()
        if not texto:
            return
        r = interpretar(texto, self.janela.armazem)
        # Na visão Hoje, tarefa sem data entra para hoje (como no plugin)
        if self.visao in ("hoje", "agenda") and not r.get("data") and not r.get("repetir"):
            r["data"] = hoje()
        t = self.tarefas.adicionar(r)
        entrada.set_text("")
        self.atualizar()
        self.janela.avisar(f"Tarefa criada: {t['titulo']}" + (f" · {rotulo_data(t.get('data'), t.get('hora'))}" if t.get("data") else ""))

    def atualizar(self) -> None:
        self._montando = True
        nome = dict((i, n) for i, n, _ in VISOES)[self.visao]
        self.titulo_visao.set_text(nome)
        grupos = self.tarefas.visao(self.visao)
        self.lista.remove_all()
        total = 0
        escolher = None
        for g in grupos:
            cab = Gtk.ListBoxRow(selectable=False, activatable=False)
            r = rotulo(f"{g['titulo'].upper()}  ·  {len(g['tarefas'])}", "secao")
            if g.get("cor") == "#f0606a":
                r.add_css_class("prazo-atrasada")
            cab.set_child(r)
            self.lista.append(cab)
            for t in g["tarefas"]:
                linha = self._linha(t)
                self.lista.append(linha)
                total += 0 if g["feitas"] else 1
                if t["id"] == self.selecionada:
                    escolher = linha
        self.resumo_visao.set_text(f"{total} pendente{'s' if total != 1 else ''}" if total else "")
        self.pilha.set_visible_child_name("lista" if grupos else "vazio")
        mensagens = {"hoje": ("Dia livre!", "Nada para hoje."), "agenda": ("Nada com horário hoje", "Tarefas com hora ou lembretes aparecem aqui."),
                     "embreve": ("Nada agendado", "Tarefas com data futura aparecem aqui."), "todas": ("Tudo em dia", "Nenhuma tarefa pendente."),
                     "concluidas": ("Nada concluído ainda", "As tarefas feitas ficam aqui.")}
        self.vazio.set_title(mensagens[self.visao][0])
        self.vazio.set_description(mensagens[self.visao][1])
        if escolher:
            self.lista.select_row(escolher)
        for id_, rot in self.contagens.items():
            n = self.tarefas.contar(id_) if id_ in ("hoje", "todas") else 0
            rot.set_text(str(n) if n else "")
        self._montando = False
        t = self.tarefas.tarefa(self.selecionada) if self.selecionada else None
        if t is None:
            self.selecionada = None
        self.detalhe.mostrar(t)
        self.janela.atualizar_contagens()

    def _linha(self, t: dict) -> Gtk.ListBoxRow:
        linha = Gtk.ListBoxRow()
        linha.tarefa = t["id"]
        caixa = Gtk.Box(spacing=10, margin_top=5, margin_bottom=5, margin_start=6, margin_end=6)
        feita = bool(t.get("feita"))
        check = Gtk.Button(valign=Gtk.Align.START, margin_top=2, tooltip_text="Reabrir" if feita else "Concluir")
        check.add_css_class("checkbox-tarefa")
        check.add_css_class(f"prio-{t.get('prioridade') or 4}")
        if feita:
            check.add_css_class("feita")
        check.connect("clicked", lambda *_: self.concluir(t["id"], not feita))
        caixa.append(check)
        textos = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=3, hexpand=True)
        titulo = Gtk.Label(xalign=0, ellipsize=3)
        titulo.set_markup(f"<s>{GLib.markup_escape_text(t.get('titulo', ''))}</s>" if feita else GLib.markup_escape_text(t.get("titulo", "")))
        if feita:
            titulo.add_css_class("tarefa-feita")
        textos.append(titulo)
        meta = Gtk.Box(spacing=10)
        d = self.tarefas.data_efetiva(t)
        if d and not feita:
            tipo = tipo_prazo(d, t.get("hora"))
            meta.append(rotulo("📅 " + rotulo_data(d, t.get("hora")), "meta", f"prazo-{tipo}"))
        if feita and t.get("feitaEm"):
            meta.append(rotulo("Concluída " + relativo(t["feitaEm"]), "meta"))
        horarios = self.tarefas.horarios(t)
        if len(horarios) > 1 and not feita:
            meta.append(rotulo("🔔 " + " · ".join(horarios), "meta"))
        if t.get("repetir"):
            meta.append(rotulo("↻ " + NOME_REPETICAO.get(t["repetir"], ""), "meta"))
        if t.get("evento"):
            meta.append(rotulo("Evento", "meta"))
        if t.get("cor"):
            cor = Gtk.Box(spacing=4)
            cor.append(_ponto(t["cor"]))
            cor.append(rotulo(self.janela.armazem.rotulo(t["cor"]), "meta"))
            meta.append(cor)
        if (t.get("descricao") or "").strip():
            meta.append(rotulo("≡", "meta", tooltip_text="Tem descrição"))
        if meta.get_first_child():
            textos.append(meta)
        caixa.append(textos)
        p = t.get("prioridade") or 4
        if p < 4 and not feita:
            caixa.append(rotulo(PRIORIDADES[p][1], "chip-forte", f"prio-{p}", valign=Gtk.Align.START))
        linha.set_child(caixa)
        clique = Gtk.GestureClick(button=Gdk.BUTTON_SECONDARY)
        clique.connect("pressed", lambda g, _n, x, y, w=linha, id_=t["id"]: self._menu(w, id_, x, y))
        linha.add_controller(clique)
        return linha

    def _escolheu(self, _lista, linha) -> None:
        if self._montando or linha is None or not hasattr(linha, "tarefa"):
            return
        self.selecionada = linha.tarefa
        self.detalhe.mostrar(self.tarefas.tarefa(linha.tarefa))
        self.interno.mostrar_fim()

    def selecionar(self, id_: str) -> None:
        t = self.tarefas.tarefa(id_)
        if t is None:
            return
        self.selecionada = id_
        # Vai para uma visão em que ela aparece
        if not any(x["id"] == id_ for g in self.tarefas.visao(self.visao) for x in g["tarefas"]):
            self.visao = "concluidas" if t.get("feita") else "todas"
            self._marcar_visao()
        self.atualizar()
        self.interno.mostrar_fim()

    def _menu(self, linha, id_, x, y) -> None:
        t = self.tarefas.tarefa(id_)
        if t is None:
            return
        pop = Gtk.Popover()
        pop.set_parent(linha)
        r = Gdk.Rectangle()
        r.x, r.y, r.width, r.height = int(x), int(y), 1, 1
        pop.set_pointing_to(r)
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin_top=8, margin_bottom=8, margin_start=8, margin_end=8)

        def mudar(**campos):
            pop.popdown()
            self.tarefas.atualizar(id_, **campos)
            self.atualizar()

        prazo = Gtk.Box(spacing=4)
        for nome, f in ATALHOS_PRAZO[:2] + [ATALHOS_PRAZO[3]]:
            b = Gtk.Button(label=nome)
            b.add_css_class("flat")
            b.connect("clicked", lambda *_, f=f: mudar(data=f()))
            prazo.append(b)
        sem = Gtk.Button(label="Sem data")
        sem.add_css_class("flat")
        sem.connect("clicked", lambda *_: mudar(data=None, hora=None))
        prazo.append(sem)
        caixa.append(prazo)
        prios = Gtk.Box(spacing=4)
        for p in (1, 2, 3, 4):
            b = Gtk.ToggleButton(label=PRIORIDADES[p][1], active=(t.get("prioridade") or 4) == p)
            b.add_css_class("flat")
            b.add_css_class(f"prio-{p}")
            b.connect("clicked", lambda *_, p=p: mudar(prioridade=p))
            prios.append(b)
        caixa.append(prios)
        cores = Gtk.Box(spacing=8)
        cores.append(bolinha(None, not t.get("cor"), lambda c: mudar(cor=None), dica="Sem cor"))
        for c, _n, _h in CORES:
            cores.append(bolinha(c, t.get("cor") == c, lambda c: mudar(cor=c), dica=self.janela.armazem.rotulo(c)))
        caixa.append(cores)
        for texto, funcao in (("Converter em nota", lambda: self.converter(id_)), ("Apagar", lambda: self.apagar(id_))):
            b = Gtk.Button(label=texto)
            b.add_css_class("flat")
            b.get_child().set_xalign(0)
            b.connect("clicked", lambda *_, f=funcao: (pop.popdown(), f()))
            caixa.append(b)
        pop.set_child(caixa)
        pop.connect("closed", lambda p: GLib.idle_add(p.unparent))
        pop.popup()

    # ── ações ───────────────────────────────────────────────────

    def concluir(self, id_: str, feita: bool = True) -> None:
        self.detalhe.salvar_agora()
        t, proxima = self.tarefas.concluir(id_, feita)
        self.atualizar()
        if t is None:
            return
        if proxima:
            self.janela.avisar(f"Feita! Próxima: {rotulo_data(proxima, t.get('hora'))}")
        elif feita:
            self.janela.avisar("Concluída", desfazer=lambda: (self.tarefas.concluir(id_, False), self.atualizar()))

    def apagar(self, id_: str) -> None:
        self.detalhe.salvar_agora()
        resultado, desfazer = self.tarefas.apagar(id_)
        if self.selecionada == id_:
            self.selecionada = None
            self.interno.voltar()
        self.janela.recarregar_tudo()
        self.janela.avisar("Movida para as notas antigas" if resultado == "arquivada" else "Tarefa apagada",
                           desfazer=lambda: (desfazer(), self.janela.recarregar_tudo()))

    def converter(self, id_: str) -> None:
        self.detalhe.salvar_agora()
        t = self.tarefas.tarefa(id_)
        if t is None:
            return
        nome = self.janela.armazem.criar(t.get("titulo", ""), t.get("descricao") or "", t.get("cor"))
        self.tarefas.carregar()
        self.tarefas.lista = [x for x in self.tarefas.lista if x.get("id") != id_]
        self.tarefas.salvar()
        self.selecionada = None
        self.interno.voltar()
        self.janela.recarregar_tudo()
        self.janela.avisar("Convertida em nota", botao="Ver", acao=lambda: self.janela.ir_para_nota(nome))

    def nova(self) -> None:
        self.captura.grab_focus()

    def recarregar_de_fora(self) -> None:
        if not self.detalhe.digitando():
            self.atualizar()


class DetalheTarefa(Gtk.ScrolledWindow):
    """Título, prazo, lembretes, repetição, prioridade, cor e descrição."""

    def __init__(self, pagina: PaginaTarefas) -> None:
        super().__init__(hscrollbar_policy=Gtk.PolicyType.NEVER, width_request=0 if pagina.compacto else 340)
        self.pagina = pagina
        self.tarefas = pagina.tarefas
        self.id: str | None = None
        self._salvar_id = 0
        self._carregando = False
        margem = 14 if pagina.compacto else 22
        self.corpo = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14, margin_top=6 if pagina.compacto else 18,
                             margin_bottom=24, margin_start=margem, margin_end=margem)
        self.set_child(Adw.Clamp(maximum_size=640, child=self.corpo))
        self.titulo = Gtk.Entry(placeholder_text="Título da tarefa", hexpand=True)
        self.titulo.add_css_class("titulo-tarefa")
        self.titulo.connect("changed", self._agendar)
        self.descricao = Editor()
        self.descricao.add_css_class("descricao")
        self.descricao.set_left_margin(10)
        self.descricao.set_right_margin(10)
        self.descricao.set_top_margin(8)
        self.descricao.set_bottom_margin(10)
        self.descricao.set_size_request(-1, 160)
        self.descricao.centralizar = False
        self.descricao.buffer.connect("changed", self._agendar)

    def digitando(self) -> bool:
        if self._salvar_id:
            return True
        raiz = self.get_root()
        foco = raiz.get_focus() if raiz else None
        # num Gtk.Entry o foco fica no texto de dentro: is_ancestor pega os dois
        return foco is not None and (foco is self.descricao or foco.is_ancestor(self.titulo))

    def _secao(self, texto: str) -> Gtk.Label:
        return rotulo(texto, "secao")

    def _botao(self, texto: str, ativo: bool, ao_clicar, *classes) -> Gtk.Button:
        b = Gtk.ToggleButton(label=texto, active=ativo)
        b.add_css_class("flat")
        for c in classes:
            b.add_css_class(c)
        b.connect("clicked", lambda *_: ao_clicar())
        return b

    def mostrar(self, t: dict | None) -> None:
        if t is not None and t["id"] == self.id and self.digitando():
            return  # não atrapalha quem está digitando
        self.salvar_agora()
        esvaziar(self.corpo)
        self.id = t["id"] if t else None
        if t is None:
            self.corpo.append(Adw.StatusPage(icon_name="object-select-symbolic", title="Escolha uma tarefa",
                                             description="Ou crie uma no campo acima da lista: “Pagar conta sexta 10h p1”."))
            return
        self._carregando = True
        feita = bool(t.get("feita"))
        topo = Gtk.Box(spacing=12)
        check = Gtk.Button(valign=Gtk.Align.CENTER, tooltip_text="Reabrir" if feita else "Concluir")
        check.add_css_class("checkbox-tarefa")
        check.add_css_class(f"prio-{t.get('prioridade') or 4}")
        if feita:
            check.add_css_class("feita")
        check.connect("clicked", lambda *_: self.pagina.concluir(t["id"], not feita))
        topo.append(check)
        self.titulo.set_text(t.get("titulo", ""))
        if self.titulo.get_parent():
            self.titulo.get_parent().remove(self.titulo)
        topo.append(self.titulo)
        self.corpo.append(topo)

        # Prazo
        self.corpo.append(self._secao("PRAZO"))
        d = t.get("data")
        rotulo_prazo = rotulo("📅 " + rotulo_data(self.tarefas.data_efetiva(t), t.get("hora")) if d else "Sem data", "meta",
                              f"prazo-{tipo_prazo(self.tarefas.data_efetiva(t), t.get('hora'))}" if d else "meta")
        self.corpo.append(rotulo_prazo)
        prazos = Gtk.FlowBox(selection_mode=Gtk.SelectionMode.NONE, max_children_per_line=6, column_spacing=4, row_spacing=4)
        for nome, f in ATALHOS_PRAZO:
            prazos.append(self._botao(nome, d == f(), lambda f=f: self._mudar(data=f())))
        prazos.append(self._botao("Sem data", not d, lambda: self._mudar(data=None, hora=None)))
        self.corpo.append(prazos)
        linha = Gtk.Box(spacing=8)
        calendario = Gtk.Calendar()
        if d:
            a, m, dia = (int(x) for x in d.split("-"))
            calendario.select_day(GLib.DateTime.new_local(a, m, dia, 0, 0, 0))
        escolher = Gtk.MenuButton(label="Outra data…", popover=Gtk.Popover(child=calendario))

        def dia_escolhido(c):
            data = c.get_date()
            escolher.get_popover().popdown()
            self._mudar(data=f"{data.get_year():04d}-{data.get_month():02d}-{data.get_day_of_month():02d}")
        calendario.connect("day-selected", dia_escolhido)
        linha.append(escolher)
        hora = Gtk.Entry(placeholder_text="Hora (15:00)", text=t.get("hora") or "", width_chars=10, max_width_chars=10)
        hora.connect("activate", lambda e: self._mudar_hora(e.get_text()))
        saida = Gtk.EventControllerFocus()
        saida.connect("leave", lambda *_: hora.get_text().strip() != (t.get("hora") or "") and self._mudar_hora(hora.get_text()))
        hora.add_controller(saida)
        linha.append(hora)
        self.corpo.append(linha)

        # Lembretes
        self.corpo.append(self._secao("LEMBRETES"))
        lembretes = Gtk.FlowBox(selection_mode=Gtk.SelectionMode.NONE, max_children_per_line=8, column_spacing=4, row_spacing=4)
        for h in t.get("lembretes") or []:
            b = Gtk.Button(label=f"🔔 {h}  ×", tooltip_text="Tirar este lembrete")
            b.add_css_class("flat")
            b.connect("clicked", lambda *_, h=h: self._tirar_lembrete(h))
            lembretes.append(b)
        if lembretes.get_first_child():
            self.corpo.append(lembretes)
        novo = Gtk.Entry(placeholder_text="Adicionar horários: 10h, 12h30, 18:00")
        novo.connect("activate", lambda e: self._adicionar_lembretes(e.get_text()))
        self.corpo.append(novo)

        # Repetição e evento
        self.corpo.append(self._secao("REPETIR"))
        repetir = Gtk.FlowBox(selection_mode=Gtk.SelectionMode.NONE, max_children_per_line=5, column_spacing=4, row_spacing=4)
        repetir.append(self._botao("Não repete", not t.get("repetir"), lambda: self._mudar(repetir=None)))
        for id_, nome in REPETICOES:
            repetir.append(self._botao(nome, t.get("repetir") == id_, lambda id_=id_: self._mudar(repetir=id_, data=t.get("data") or hoje())))
        self.corpo.append(repetir)
        evento = Adw.SwitchRow(title="É um evento", subtitle="Some da lista quando o dia passa, em vez de ficar atrasado", active=bool(t.get("evento")))
        evento.connect("notify::active", lambda s, _p: self._carregando or self._mudar(evento=True if s.get_active() else None))
        caixa_evento = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE)
        caixa_evento.add_css_class("boxed-list")
        caixa_evento.append(evento)
        self.corpo.append(caixa_evento)

        # Prioridade e cor
        self.corpo.append(self._secao("PRIORIDADE"))
        prios = Gtk.Box(spacing=4)
        for p in (1, 2, 3, 4):
            prios.append(self._botao(f"⚑ {PRIORIDADES[p][1]}", (t.get("prioridade") or 4) == p, lambda p=p: self._mudar(prioridade=p), f"prio-{p}"))
        self.corpo.append(prios)
        self.corpo.append(self._secao("COR"))
        cores = Gtk.Box(spacing=8)
        cores.append(bolinha(None, not t.get("cor"), lambda c: self._mudar(cor=None), dica="Sem cor"))
        for c, _n, _h in CORES:
            cores.append(bolinha(c, t.get("cor") == c, lambda c: self._mudar(cor=c), dica=self.pagina.janela.armazem.rotulo(c)))
        self.corpo.append(cores)

        # Descrição
        self.corpo.append(self._secao("DESCRIÇÃO"))
        self.descricao.definir(t.get("descricao") or "")
        if self.descricao.get_parent():
            self.descricao.get_parent().set_child(None)
        moldura = Gtk.Frame(child=self.descricao)
        self.corpo.append(moldura)

        rodape = Gtk.Box(spacing=8, margin_top=6)
        criada = t.get("criada")
        quando = rotulo(f"Criada {relativo(criada)}" if criada else "", "meta", hexpand=True)
        if self.pagina.compacto:
            # Na lateral estreita a data vai numa linha só dela, em cima dos botões
            self.corpo.append(quando)
            rodape.set_margin_top(0)
            rodape.append(Gtk.Box(hexpand=True))
        else:
            rodape.append(quando)
        converter = Gtk.Button(label="Converter em nota")
        converter.add_css_class("flat")
        converter.connect("clicked", lambda *_: self.pagina.converter(t["id"]))
        rodape.append(converter)
        apagar = Gtk.Button(label="Apagar")
        apagar.add_css_class("destructive-action")
        apagar.connect("clicked", lambda *_: self.pagina.apagar(t["id"]))
        rodape.append(apagar)
        self.corpo.append(rodape)
        self._carregando = False

    # ── gravar ──────────────────────────────────────────────────

    def _mudar(self, **campos) -> None:
        if self.id is None:
            return
        self.salvar_agora()
        self.tarefas.atualizar(self.id, **campos)
        self.pagina.atualizar()

    def _mudar_hora(self, texto: str) -> None:
        texto = texto.strip()
        if not texto:
            self._mudar(hora=None)
            return
        r = interpretar("x " + texto)
        if r.get("hora"):
            t = self.tarefas.tarefa(self.id) or {}
            self._mudar(hora=r["hora"], data=t.get("data") or r.get("data") or hoje())
        else:
            self.pagina.janela.avisar("Não entendi a hora (use 15:00, 15h ou 15h30)")

    def _adicionar_lembretes(self, texto: str) -> None:
        r = interpretar("x às " + texto.replace(",", " e "))
        novos = r.get("lembretes") or ([r["hora"]] if r.get("hora") else [])
        if not novos:
            self.pagina.janela.avisar("Não entendi os horários (ex.: 10h, 12h30)")
            return
        t = self.tarefas.tarefa(self.id) or {}
        todos = sorted(set((t.get("lembretes") or []) + ([t["hora"]] if t.get("hora") and not t.get("lembretes") else []) + novos))
        self._mudar(lembretes=todos, hora=t.get("hora") or todos[0], data=t.get("data") or hoje())

    def _tirar_lembrete(self, h: str) -> None:
        t = self.tarefas.tarefa(self.id) or {}
        resto = [x for x in (t.get("lembretes") or []) if x != h]
        campos = {"lembretes": resto if len(resto) > 1 else None}
        if t.get("hora") == h:
            campos["hora"] = resto[0] if resto else None
        self._mudar(**campos)

    def _agendar(self, *_):
        if self._carregando or self.id is None:
            return
        if self._salvar_id:
            GLib.source_remove(self._salvar_id)
        self._salvar_id = GLib.timeout_add(700, self._salvar_tempo)

    def _salvar_tempo(self):
        self._salvar_id = 0
        self.salvar_agora()
        self.pagina.atualizar()
        return GLib.SOURCE_REMOVE

    def salvar_agora(self) -> None:
        if self._salvar_id:
            GLib.source_remove(self._salvar_id)
            self._salvar_id = 0
        if self.id is None:
            return
        t = self.tarefas.tarefa(self.id)
        if t is None:
            return
        titulo = self.titulo.get_text().strip() or t.get("titulo", "")
        descricao = self.descricao.texto()
        if titulo != t.get("titulo") or descricao != (t.get("descricao") or ""):
            self.tarefas.atualizar(self.id, titulo=titulo, descricao=descricao)
