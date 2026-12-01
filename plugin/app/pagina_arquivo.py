"""Aba Arquivo (notas antigas): lista | prévia formatada, com restaurar e apagar de vez."""

from __future__ import annotations

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gtk  # noqa: E402

import arquivo  # noqa: E402
from comum import Dividido, barra_detalhe, esvaziar, relativo, rotulo  # noqa: E402
from editor import Leitor  # noqa: E402


class PaginaArquivo(Gtk.Box):
    def __init__(self, janela, compacto: bool = False) -> None:
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.janela = janela
        self.compacto = compacto
        self.itens: list[dict] = []
        self.atual: str | None = None
        self._montando = False

        lateral = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, width_request=0 if compacto else 240)
        lateral.add_css_class("lateral")
        topo = Gtk.Box(spacing=8, margin_start=14, margin_end=10, margin_top=12)
        self.contagem = rotulo("", "meta", hexpand=True)
        topo.append(self.contagem)
        self.esvaziar_botao = Gtk.Button(label="Esvaziar")
        self.esvaziar_botao.add_css_class("flat")
        self.esvaziar_botao.connect("clicked", lambda *_: self._confirmar_esvaziar())
        topo.append(self.esvaziar_botao)
        lateral.append(topo)
        if not compacto:  # na lateral, o cabeçalho já explica
            lateral.append(rotulo("Notas e tarefas apagadas que tinham texto ficam aqui até você apagar de vez.", "meta",
                                  wrap=True, margin_start=14, margin_end=14))
        self.lista = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)
        self.lista.add_css_class("navigation-sidebar")
        self.lista.connect("row-activated" if compacto else "row-selected", self._escolheu)
        lateral.append(Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.lista))

        vista = Adw.ToolbarView(top_bar_style=Adw.ToolbarStyle.FLAT, width_request=0 if compacto else 380)
        margem = 16 if compacto else 36
        self.cabecalho = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin_top=6 if compacto else 14, margin_bottom=8,
                                 margin_start=margem, margin_end=margem)
        if compacto:
            vista.add_top_bar(barra_detalhe(janela, "Arquivo", lambda: self.divisao.voltar()))
        vista.add_top_bar(self.cabecalho)
        self.leitor = Leitor()
        self.leitor.pasta = janela.armazem.dir
        self.pilha = Gtk.Stack()
        self.pilha.add_named(Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.leitor), "item")
        self.pilha.add_named(Adw.StatusPage(icon_name="user-trash-symbolic", title="Arquivo vazio",
                                            description="O que você apagar com texto vem para cá."), "vazio")
        vista.set_content(self.pilha)
        self.divisao = Dividido(lateral, vista, compacto, "Arquivo", "Item")
        self.append(self.divisao)

    def get_position(self) -> int:
        return self.divisao.get_position()

    def set_position(self, valor: int) -> None:
        self.divisao.set_position(valor)

    def atualizar(self) -> None:
        self._montando = True
        self.itens = arquivo.listar(self.janela.armazem)
        self.lista.remove_all()
        escolher = None
        for item in self.itens:
            linha = Gtk.ListBoxRow()
            linha.item = item["id"]
            caixa = Gtk.Box(spacing=10, margin_top=6, margin_bottom=6, margin_start=4, margin_end=4)
            barra = Gtk.Box()
            barra.add_css_class("barra-cor")
            if item.get("cor"):
                barra.add_css_class(f"cor-{item['cor']}")
            caixa.append(barra)
            caixa.append(Gtk.Image(icon_name="text-x-generic-symbolic" if item.get("tipo") == "nota" else "object-select-symbolic", valign=Gtk.Align.START))
            textos = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, hexpand=True)
            topo = Gtk.Box(spacing=6)
            topo.append(rotulo(item.get("titulo") or "Sem título", "nota-titulo", hexpand=True, ellipsize=3))
            topo.append(rotulo(relativo(item.get("em") or 0), "nota-tempo"))
            textos.append(topo)
            sub = rotulo(item.get("subtitulo") or "Sem texto", "nota-sub", wrap=True, lines=2, ellipsize=3)
            textos.append(sub)
            caixa.append(textos)
            linha.set_child(caixa)
            self.lista.append(linha)
            if item["id"] == self.atual:
                escolher = linha
        n = len(self.itens)
        self.contagem.set_text(f"{n} ite{'m' if n == 1 else 'ns'}" if n else "Nada aqui")
        self.esvaziar_botao.set_sensitive(n > 0)
        if escolher is None and self.itens:
            escolher = self.lista.get_row_at_index(0)
        if escolher:
            self.lista.select_row(escolher)
            self.atual = escolher.item
        else:
            self.atual = None
        self._montando = False
        self._mostrar()
        self.janela.atualizar_contagens()

    def _escolheu(self, _lista, linha) -> None:
        if not self._montando and linha is not None:
            self.atual = linha.item
            self._mostrar()
            self.divisao.mostrar_fim()

    def _mostrar(self) -> None:
        esvaziar(self.cabecalho)
        item = next((x for x in self.itens if x["id"] == self.atual), None)
        if item is None:
            self.pilha.set_visible_child_name("vazio")
            return
        self.pilha.set_visible_child_name("item")
        self.cabecalho.append(rotulo(item.get("titulo") or "Sem título", "title-1", wrap=True))
        tipo = "Nota" if item.get("tipo") == "nota" else "Tarefa"
        self.cabecalho.append(rotulo(f"{tipo} · apagada {relativo(item.get('em') or 0)}", "meta"))
        botoes = Gtk.Box(spacing=8, margin_top=4)
        restaurar = Gtk.Button(label="Restaurar")
        restaurar.add_css_class("suggested-action")
        restaurar.connect("clicked", lambda *_: self.restaurar(item["id"]))
        botoes.append(restaurar)
        apagar = Gtk.Button(label="Apagar para sempre")
        apagar.add_css_class("destructive-action")
        apagar.connect("clicked", lambda *_: self._confirmar_apagar(item))
        botoes.append(apagar)
        self.cabecalho.append(botoes)
        self.leitor.mostrar(arquivo.ler(self.janela.armazem, item) or "*Sem texto*")

    def restaurar(self, id_: str) -> None:
        item = next((x for x in self.itens if x["id"] == id_), None)
        resultado = arquivo.restaurar(self.janela.armazem, self.janela.tarefas, id_)
        self.atual = None
        self.divisao.voltar()
        self.janela.recarregar_tudo()
        if resultado is None:
            return
        if item and item.get("tipo") == "nota":
            self.janela.avisar("Nota restaurada", botao="Abrir", acao=lambda: self.janela.ir_para_nota(resultado))
        else:
            self.janela.avisar("Tarefa restaurada", botao="Ver", acao=lambda: self.janela.ir_para_tarefa(resultado))

    def _confirmar(self, titulo: str, corpo: str, ao_confirmar) -> None:
        dialogo = Adw.AlertDialog(heading=titulo, body=corpo)
        dialogo.add_response("cancelar", "Cancelar")
        dialogo.add_response("apagar", "Apagar")
        dialogo.set_response_appearance("apagar", Adw.ResponseAppearance.DESTRUCTIVE)
        dialogo.set_default_response("cancelar")
        dialogo.connect("response", lambda _d, r: r == "apagar" and ao_confirmar())
        dialogo.present(self.janela)

    def _confirmar_apagar(self, item: dict) -> None:
        def apagar():
            arquivo.apagar_de_vez(self.janela.armazem, item["id"])
            self.atual = None
            self.divisao.voltar()
            self.atualizar()
            self.janela.avisar("Apagada para sempre")
        self._confirmar("Apagar para sempre?", f"“{item.get('titulo') or 'Sem título'}” não vai poder ser recuperada.", apagar)

    def _confirmar_esvaziar(self) -> None:
        def esvaziar_tudo():
            n = arquivo.esvaziar(self.janela.armazem)
            self.atual = None
            self.atualizar()
            self.janela.avisar(f"{n} ite{'m' if n == 1 else 'ns'} apagado{'' if n == 1 else 's'} para sempre")
        self._confirmar("Esvaziar o arquivo?", "Tudo o que está aqui vai ser apagado para sempre.", esvaziar_tudo)

    def recarregar_de_fora(self) -> None:
        self.atualizar()
