"""Aba Notas: pastas | lista (busca, cores, fixadas, separada por dia) | editor com estilo ao vivo."""

from __future__ import annotations

from pathlib import Path

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, GObject, Gtk  # noqa: E402

from armazem import CORES, ORDENS, ler_config, normalizar  # noqa: E402
from comum import Chips, Dividido, barra_detalhe, bolinha, dia_de, esvaziar, relativo, rotulo, separar_por_dia  # noqa: E402
from editor import Editor, Leitor  # noqa: E402

PLUGIN = Path(__file__).resolve().parent.parent
# Arrastando uma pasta (para reordenar), o valor leva este prefixo; uma nota leva o nome do arquivo
PREFIXO_PASTA = "\x01pasta:"

FERRAMENTAS = [
    ("<b>B</b>", "Negrito (Ctrl+B)", "win.negrito"),
    ("<i>I</i>", "Itálico (Ctrl+I)", "win.italico"),
    ("<s>S</s>", "Riscado (Ctrl+Shift+X)", "win.riscado"),
    ("<tt>&lt;/&gt;</tt>", "Código (Ctrl+Shift+C)", "win.codigo"),
    None,
    ("<b>H</b>", "Título — de novo troca o nível (Ctrl+1, 2, 3)", "win.titulo"),
    ("•", "Lista", "win.lista"),
    ("1.", "Lista numerada", "win.numerada"),
    ("☐", "Lista de tarefas — Ctrl+Enter marca", "win.tarefa"),
    ("❝", "Citação", "win.citacao"),
    None,
    ("<u>link</u>", "Link (Ctrl+K)", "win.link"),
    ("⊞", "Tabela — Tab anda entre as células, Enter cria uma linha", "win.tabela"),
    ("—", "Linha divisória", "win.divisoria"),
]


def barra_ferramentas() -> Gtk.Widget:
    barra = Gtk.Box(spacing=2, halign=Gtk.Align.START)
    barra.add_css_class("ferramentas")
    for item in FERRAMENTAS:
        if item is None:
            sep = Gtk.Box()
            sep.add_css_class("sep")
            barra.append(sep)
            continue
        rotulo, dica, acao = item
        botao = Gtk.Button(tooltip_text=dica, action_name=acao, focus_on_click=False)
        botao.add_css_class("flat")
        texto = Gtk.Label()
        texto.set_markup(rotulo)
        botao.set_child(texto)
        barra.append(botao)
    return barra


class PaginaNotas(Gtk.Box):
    def __init__(self, janela, compacto: bool = False) -> None:
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.janela = janela
        self.compacto = compacto
        self.armazem = janela.armazem
        self.notas: list[dict] = []
        self.atual: str | None = None
        self.sujo = False
        self.ultimo_salvo = ""
        self.filtro_cor: str | None = None
        self.pasta_filtro = "*"  # "*" todas, "-" sem pasta, ou o id da pasta
        self._montando_pastas = False
        self.consulta = ""
        self._salvar_id = 0
        self._renomear_id = 0
        self._carregando = False
        # Modo de leitura (Markdown renderizado); começa como a configuração do plugin manda
        self.lendo = ler_config().get("abrir_em_previa") is True
        # Como a cor aparece na lista: "barra" (só a faixa), "ambos" (faixa e fundo) ou "fundo"
        self.estilo_cor = ler_config().get("estilo_cor") or "barra"
        self.divisao = Dividido(self._lateral(), self._conteudo(), compacto, "Notas", "Nota")
        if compacto:
            self.append(self.divisao)
        else:
            # Janela grande: pastas | lista | nota, como as Tarefas e o Jira
            self.externo = Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL, wide_handle=True, hexpand=True,
                                     resize_start_child=False, shrink_start_child=False, shrink_end_child=False)
            self.coluna_pastas = self._coluna_pastas()
            self.coluna_pastas.set_visible(self.botao_pastas.get_active())
            self.externo.set_start_child(self.coluna_pastas)
            self.externo.set_end_child(self.divisao)
            self.append(self.externo)

    # ── montagem ────────────────────────────────────────────────

    def _lateral(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, width_request=0 if self.compacto else 240)
        caixa.add_css_class("lateral")
        topo = Gtk.Box(spacing=6, margin_start=10, margin_end=10, margin_top=4 if self.compacto else 10)
        self.busca = Gtk.SearchEntry(placeholder_text="Buscar notas", hexpand=self.compacto)
        self.busca.connect("search-changed", self._buscar)
        # Ícone discreto que mostra/esconde as pastas (a coluna na janela, os chips na lateral)
        chave = "lateral_pastas" if self.compacto else "pastas_visiveis"
        self.botao_pastas = Gtk.ToggleButton(icon_name="folder-symbolic" if self.compacto else "sidebar-show-symbolic",
                                             tooltip_text="Mostrar/esconder as pastas (F9)", valign=Gtk.Align.CENTER,
                                             active=self.janela.estado.get(chave, True) is not False)
        self.botao_pastas.add_css_class("flat")
        self.botao_pastas.connect("toggled", lambda b: self._mostrar_pastas(b.get_active(), chave))
        if self.compacto:
            # Na lateral o "+" fica no cabeçalho: aqui só busca, pastas e o menu
            topo.append(self.busca)
            topo.append(self.botao_pastas)
        else:
            topo.append(self.botao_pastas)
            nova = Gtk.Button(action_name="win.nova", tooltip_text="Nova nota (Ctrl+N)", hexpand=True)
            nova.set_child(Adw.ButtonContent(icon_name="list-add-symbolic", label="Nova nota"))
            nova.add_css_class("suggested-action")
            topo.append(nova)
        menu = Gio.Menu()
        menu.append("Importar arquivos (.md, .txt)…", "win.importar")
        pastas = Gio.Menu()
        pastas.append("Nova pasta…", "win.nova-pasta")
        pastas.append("Renomear esta pasta…", "win.renomear-pasta")
        pastas.append("Excluir esta pasta…", "win.apagar-pasta")
        menu.append_section("Pastas", pastas)
        exibir = Gio.Menu()
        exibir.append("Separar por dia", "win.por-dia")
        exibir.append("Dia em que foi criada", "win.dia-por::criacao")
        exibir.append("Dia da última edição", "win.dia-por::edicao")
        menu.append_section("Exibição", exibir)
        ordem = Gio.Menu()
        for valor, nome in ORDENS:
            ordem.append(nome, f"win.ordem::{valor}")
        menu.append_section("Ordenar por", ordem)
        topo.append(Gtk.MenuButton(icon_name="view-more-symbolic", menu_model=menu, tooltip_text="Mais opções"))
        caixa.append(topo)
        if not self.compacto:
            self.busca.set_margin_start(10)
            self.busca.set_margin_end(10)
            caixa.append(self.busca)
        if self.compacto:
            # Na lateral, as pastas viram chips (só aparecem se houver alguma)
            self.pastas_caixa = Gtk.Box(margin_start=12, margin_end=12, visible=self.botao_pastas.get_active())
            caixa.append(self.pastas_caixa)
        self.cores_filtro = Gtk.Box(spacing=6, margin_start=12, margin_end=12)
        caixa.append(self.cores_filtro)
        self.lista = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)
        self.lista.add_css_class("navigation-sidebar")
        separar_por_dia(self.lista)
        # Na lateral, tocar de novo na mesma nota também abre (row-activated)
        self.lista.connect("row-activated" if self.compacto else "row-selected", self._escolheu)
        caixa.append(Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.lista))
        return caixa

    def _conteudo(self) -> Gtk.Widget:
        vista = Adw.ToolbarView(top_bar_style=Adw.ToolbarStyle.FLAT, width_request=0 if self.compacto else 380)
        if self.compacto:
            # ‹ Notas · · · ler, fixar, exportar, apagar | abrir na janela, esconder
            acoes = barra_detalhe(self.janela, "Notas", lambda: self.divisao.voltar())
            destino = acoes.extras
        else:
            acoes = Gtk.Box(spacing=4, margin_start=12, margin_end=12, margin_top=6)
            acoes.append(Gtk.Box(hexpand=True))
            destino = acoes
        self.botao_ler = Gtk.ToggleButton(icon_name="view-reveal-symbolic", tooltip_text="Ver formatado (Ctrl+E)", active=self.lendo)
        self.botao_ler.add_css_class("flat")
        self.botao_ler.connect("toggled", lambda b: self.ler(b.get_active()))
        destino.append(self.botao_ler)
        self.botao_fixar = Gtk.ToggleButton(icon_name="view-pin-symbolic", tooltip_text="Fixar no topo (Ctrl+P)")
        self.botao_fixar.add_css_class("flat")
        self.botao_fixar.connect("toggled", self._fixar_clicado)
        destino.append(self.botao_fixar)
        exportar = Gio.Menu()
        exportar.append("Markdown (.md)", "win.exportar::md")
        exportar.append("Texto (.txt)", "win.exportar::txt")
        # PDF: a linha é um widget próprio — "PDF" exporta com as opções salvas,
        # o "…" ao lado abre a janela de opções (tema, papel, capa) com prévia
        pdf = Gio.MenuItem.new(None, None)
        pdf.set_attribute_value("custom", GLib.Variant.new_string("pdf"))
        exportar.append_item(pdf)
        self.botao_exportar = Gtk.MenuButton(icon_name="document-send-symbolic", menu_model=exportar, tooltip_text="Exportar")
        self.botao_exportar.add_css_class("flat")
        self.botao_exportar.get_popover().add_child(self._linha_pdf(self.botao_exportar.get_popover()), "pdf")
        destino.append(self.botao_exportar)
        self.botao_apagar = Gtk.Button(icon_name="user-trash-symbolic", tooltip_text="Apagar (vai para as notas antigas)", action_name="win.apagar")
        self.botao_apagar.add_css_class("flat")
        destino.append(self.botao_apagar)
        self.acoes = acoes
        vista.add_top_bar(acoes)

        cabecalho = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10, margin_bottom=6)
        # Pasta da nota, como um caminho em cima do título (clicar troca)
        self.botao_pasta = Gtk.MenuButton(halign=Gtk.Align.START, tooltip_text="Mover para outra pasta")
        self.botao_pasta.add_css_class("flat")
        self.botao_pasta.add_css_class("pasta-migalha")
        migalha = Gtk.Box(spacing=6)
        migalha.append(Gtk.Image(icon_name="folder-symbolic", pixel_size=14))
        self.rotulo_pasta = Gtk.Label()
        migalha.append(self.rotulo_pasta)
        self.botao_pasta.set_child(migalha)
        self.botao_pasta.set_create_popup_func(self._popup_pasta)
        cabecalho.append(self.botao_pasta)
        self.titulo = Gtk.Entry(placeholder_text="Sem título")
        self.titulo.add_css_class("titulo-nota")
        self.titulo.connect("changed", self._titulo_mudou)
        self.titulo.connect("activate", lambda *_: (self._renomear(), self.editor.grab_focus()))
        cabecalho.append(self.titulo)
        self.linha_cores = Gtk.Box(spacing=8)
        cabecalho.append(self.linha_cores)
        self.ferramentas = barra_ferramentas()
        if self.compacto:
            # Coluna estreita: a barra rola de lado em vez de alargar a janela
            rolagem = Gtk.ScrolledWindow(vscrollbar_policy=Gtk.PolicyType.NEVER, hscrollbar_policy=Gtk.PolicyType.EXTERNAL, child=self.ferramentas)
            cabecalho.append(rolagem)
            self.ferramentas_caixa = rolagem
        else:
            cabecalho.append(self.ferramentas)
            self.ferramentas_caixa = self.ferramentas
        margem = 16 if self.compacto else 36
        self.cabecalho = Adw.Clamp(maximum_size=820, tightening_threshold=600, child=cabecalho, margin_start=margem, margin_end=margem)
        vista.add_top_bar(self.cabecalho)

        self.editor = Editor()
        self.editor.pasta = self.armazem.dir
        self.editor.ao_converter = self.converter_trecho
        self.editor.buffer.connect("changed", self._texto_mudou)
        self.pilha = Gtk.Stack(transition_type=Gtk.StackTransitionType.CROSSFADE)
        self.pilha.add_named(Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.editor), "editor")
        self.leitor = Leitor()
        self.leitor.pasta = self.armazem.dir
        # Dois cliques no texto formatado voltam para a edição (como no Obsidian)
        dois = Gtk.GestureClick()
        dois.connect("pressed", lambda _g, n, *_: n == 2 and self.botao_ler.set_active(False))
        self.leitor.add_controller(dois)
        self.pilha.add_named(Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.leitor), "leitura")
        self.pilha.add_named(Adw.StatusPage(icon_name="dev.pedro.Notas", title="Nenhuma nota aberta",
                                            description="Escolha uma nota na lista ou crie uma nova com Ctrl+N."), "vazio")
        vista.set_content(self.pilha)
        self.status = Gtk.Label(xalign=0)
        self.status.add_css_class("status")
        vista.add_bottom_bar(self.status)
        return vista

    # ── lista ───────────────────────────────────────────────────

    def atualizar(self) -> None:
        self.notas = self.armazem.listar()
        self._montar_pastas()
        self._montar_filtro_cores()
        self._preencher()
        if self.atual and not any(n["arquivo"] == self.atual for n in self.notas):
            self.abrir(None)
        self._mostrar_cabecalho()
        self.janela.atualizar_contagens()

    def _montar_filtro_cores(self) -> None:
        esvaziar(self.cores_filtro)
        usadas = {n["cor"] for n in self.notas if n["cor"]}
        todas = Gtk.ToggleButton(label="Todas", active=self.filtro_cor is None, valign=Gtk.Align.CENTER)
        todas.add_css_class("filtro-todas")
        todas.add_css_class("flat")
        todas.connect("clicked", lambda *_: self._filtrar_cor(None))
        self.cores_filtro.append(todas)
        for cor, _nome, _hex in CORES:
            if cor in usadas:
                self.cores_filtro.append(bolinha(cor, self.filtro_cor == cor, self._filtrar_cor, True, self.armazem.rotulo(cor)))

    def _filtrar_cor(self, cor) -> None:
        self.filtro_cor = None if cor == self.filtro_cor else cor
        self._montar_filtro_cores()
        self._preencher()

    def _buscar(self, entrada) -> None:
        self.consulta = normalizar(entrada.get_text().strip())
        self._preencher()

    def _passa(self, n: dict) -> bool:
        if self.filtro_cor and n["cor"] != self.filtro_cor:
            return False
        if self.pasta_filtro == "-" and n["pasta"]:
            return False
        if self.pasta_filtro not in ("*", "-") and n["pasta"] != self.pasta_filtro:
            return False
        return not self.consulta or self.consulta in normalizar(n["titulo"] + " " + n["subtitulo"])

    def _preencher(self) -> None:
        self._carregando = True
        self.lista.remove_all()
        escolher = None
        visiveis = [n for n in self.notas if self._passa(n)]
        por_dia = self.armazem.notas_por_dia()
        self.lista.contagem_dia = {}
        if por_dia:
            # Fixadas primeiro; depois um bloco por dia, do mais recente
            pela_edicao = self.armazem.preferencia("notas_dia_por", "criacao") == "edicao"
            for n in visiveis:
                n["quando"] = n["mtime"] if pela_edicao else n["criada"]
                n["dia"] = "fixadas" if n["fixada"] else dia_de(n["quando"])
                self.lista.contagem_dia[n["dia"]] = self.lista.contagem_dia.get(n["dia"], 0) + 1
            visiveis.sort(key=lambda n: (not n["fixada"], -n["quando"], n["arquivo"]))
        for n in visiveis:
            linha = self._linha(n, por_dia)
            self.lista.append(linha)
            if n["arquivo"] == self.atual:
                escolher = linha
        if escolher:
            self.lista.select_row(escolher)
        self._carregando = False

    def _linha(self, n: dict, por_dia: bool = False) -> Gtk.ListBoxRow:
        linha = Gtk.ListBoxRow()
        linha.arquivo = n["arquivo"]
        linha.dia = n["dia"] if por_dia else None
        if n["cor"] and self.estilo_cor in ("ambos", "fundo"):
            linha.add_css_class(f"fundo-{n['cor']}")
        caixa = Gtk.Box(spacing=10, margin_top=6, margin_bottom=6, margin_start=4, margin_end=4)
        barra = Gtk.Box(visible=self.estilo_cor != "fundo")
        barra.add_css_class("barra-cor")
        if n["cor"]:
            barra.add_css_class(f"cor-{n['cor']}")
        caixa.append(barra)
        textos = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, hexpand=True)
        topo = Gtk.Box(spacing=6)
        if n["fixada"]:
            topo.append(Gtk.Image(icon_name="view-pin-symbolic", pixel_size=12))
        titulo = Gtk.Label(label=n["titulo"], xalign=0, hexpand=True, ellipsize=3)
        titulo.add_css_class("nota-titulo")
        topo.append(titulo)
        # Separada por dia, o dia já está no separador: aqui só a hora
        quando = GLib.DateTime.new_from_unix_local(n["quando"]).format("%H:%M") if por_dia and n["dia"] != "fixadas" else relativo(n["mtime"])
        if self.pasta_filtro == "*" and n["pasta"]:
            quando = f"{self.armazem.nome_pasta(n['pasta'])} · {quando}"
        tempo = Gtk.Label(label=quando, ellipsize=3, max_width_chars=24)
        tempo.add_css_class("nota-tempo")
        topo.append(tempo)
        textos.append(topo)
        sub = Gtk.Label(label=n["subtitulo"] or "Sem texto", xalign=0, wrap=True, lines=2, ellipsize=3)
        sub.set_wrap_mode(2)
        sub.add_css_class("nota-sub")
        textos.append(sub)
        caixa.append(textos)
        linha.set_child(caixa)
        clique = Gtk.GestureClick(button=Gdk.BUTTON_SECONDARY)
        clique.connect("pressed", lambda g, _n, x, y, arq=n["arquivo"], w=linha: self._menu_nota(w, arq, x, y))
        linha.add_controller(clique)
        # Arrastar a nota até uma pasta move ela
        arrasto = Gtk.DragSource(actions=Gdk.DragAction.MOVE)
        arrasto.connect("prepare", lambda *_, arq=n["arquivo"]: Gdk.ContentProvider.new_for_value(arq))
        arrasto.connect("drag-begin", lambda fonte, _d, w=linha: fonte.set_icon(Gtk.WidgetPaintable.new(w), 0, 0))
        linha.add_controller(arrasto)
        self._alvo_nota(linha, n["arquivo"])
        return linha

    def _alvo_nota(self, linha: Gtk.ListBoxRow, arquivo: str) -> None:
        """Soltar uma nota em outra: nas bordas de cima/baixo, reordena (a lista vira
        manual); no meio, cria uma pasta com as duas. Separada por dia, a ordem é a
        data, então só dá para juntar em pasta."""
        soltar = Gtk.DropTarget.new(GObject.TYPE_STRING, Gdk.DragAction.MOVE)
        soltar.set_preload(True)

        def zona(y):
            if self.armazem.notas_por_dia():
                return "pasta"
            altura = linha.get_height() or 1
            return "antes" if y < altura * 0.28 else "depois" if y > altura * 0.72 else "pasta"

        def marcar(z):
            for classe in ("soltar-antes", "soltar-depois", "alvo-soltar"):
                linha.remove_css_class(classe)
            if z:
                linha.add_css_class({"antes": "soltar-antes", "depois": "soltar-depois", "pasta": "alvo-soltar"}[z])

        def serve(valor):
            return isinstance(valor, str) and not valor.startswith(PREFIXO_PASTA) and valor != arquivo

        def passando(alvo, _x, y):
            valor = alvo.get_value()
            if valor is not None and not serve(valor):
                marcar(None)
                return 0
            marcar(zona(y))
            return Gdk.DragAction.MOVE

        def solto(_alvo, valor, _x, y):
            z = zona(y)
            marcar(None)
            if not serve(valor):
                return False
            GLib.idle_add(lambda: (self._soltou_em_nota(valor, arquivo, z), False)[1])
            return True

        soltar.connect("enter", passando)
        soltar.connect("motion", passando)
        soltar.connect("leave", lambda *_: marcar(None))
        soltar.connect("drop", solto)
        linha.add_controller(soltar)

    def _soltou_em_nota(self, arrastada: str, alvo: str, zona: str) -> None:
        if zona in ("antes", "depois"):
            self.armazem.reordenar(arrastada, alvo, zona == "depois")
            self.janela.sincronizar_preferencias()  # o menu passa a mostrar "Manual"
            self.atualizar()
            return

        def criar(nome):
            id_ = self.armazem.criar_pasta(nome)
            for arquivo in (alvo, arrastada):
                self.armazem.mover(arquivo, id_)
            self.atualizar()

            def abrir_pasta():
                self.pasta_filtro = id_
                self.atualizar()
            self.janela.avisar(f"Pasta “{nome}” criada com as duas notas", botao="Abrir", acao=abrir_pasta)
        self._pedir_nome("Nova pasta com as duas notas", "", "Criar", criar)

    def _escolheu(self, _lista, linha) -> None:
        if self._carregando or linha is None:
            return
        if linha.arquivo != self.atual:
            self.abrir(linha.arquivo)
        self.divisao.mostrar_fim()

    def _menu_nota(self, linha, arquivo, x, y) -> None:
        n = next((z for z in self.notas if z["arquivo"] == arquivo), None)
        if n is None:
            return
        pop = Gtk.Popover()
        pop.set_parent(linha)
        r = Gdk.Rectangle()
        r.x, r.y, r.width, r.height = int(x), int(y), 1, 1
        pop.set_pointing_to(r)
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin_top=8, margin_bottom=8, margin_start=8, margin_end=8)
        cores = Gtk.Box(spacing=8)

        def mudar_cor(cor):
            self.armazem.definir_cor(arquivo, cor)
            pop.popdown()
            self.atualizar()

        cores.append(bolinha(None, not n["cor"], mudar_cor, dica="Sem cor"))
        for cor, _nome, _hex in CORES:
            cores.append(bolinha(cor, n["cor"] == cor, mudar_cor, dica=self.armazem.rotulo(cor)))
        caixa.append(cores)

        def botao(texto, funcao):
            b = Gtk.Button(label=texto)
            b.add_css_class("flat")
            b.get_child().set_xalign(0)
            b.connect("clicked", lambda *_: (pop.popdown(), funcao()))
            caixa.append(b)

        botao("Desafixar" if n["fixada"] else "Fixar no topo", lambda: (self.armazem.alternar_fixada(arquivo), self.atualizar()))
        pastas = self.armazem.pastas()
        if pastas:
            caixa.append(rotulo("MOVER PARA", "secao"))
            for id_, nome in [(None, "Sem pasta")] + [(p["id"], p["nome"]) for p in pastas]:
                if id_ != n["pasta"]:
                    botao(nome, lambda i=id_: self._mover(arquivo, i))
            caixa.append(Gtk.Separator())
        botao("Mover para uma pasta nova…", lambda: self.nova_pasta(mover=arquivo))
        botao("Converter em tarefa", lambda: self.converter(arquivo))
        for formato, nome in (("md", "Exportar como Markdown"), ("txt", "Exportar como Texto"), ("pdf", "Exportar como PDF"),
                              ("pdf-opcoes", "Exportação avançada (PDF)…")):
            botao(nome, lambda f=formato: (self.abrir(arquivo), self.exportar(f)))
        botao("Apagar", lambda: (self.abrir(arquivo), self.apagar()))
        pop.set_child(caixa)
        pop.connect("closed", lambda p: GLib.idle_add(p.unparent))
        pop.popup()

    # ── pastas ──────────────────────────────────────────────────

    def _mostrar_pastas(self, visivel: bool, chave: str) -> None:
        if self.compacto:
            self.pastas_caixa.set_visible(visivel)
        else:
            self.coluna_pastas.set_visible(visivel)
        self.janela.lembrar(**{chave: visivel})

    def _coluna_pastas(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, width_request=180)
        caixa.add_css_class("lateral")
        topo = Gtk.Box(spacing=4, margin_start=10, margin_end=6, margin_top=8)
        topo.append(rotulo("PASTAS", "secao", hexpand=True))
        nova = Gtk.Button(icon_name="folder-new-symbolic", tooltip_text="Nova pasta", action_name="win.nova-pasta")
        nova.add_css_class("flat")
        topo.append(nova)
        caixa.append(topo)
        self.nav_pastas = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)
        self.nav_pastas.add_css_class("navigation-sidebar")
        self.nav_pastas.connect("row-selected", lambda _l, linha: linha and self.filtrar_pasta(linha.pasta))
        caixa.append(Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER, child=self.nav_pastas))
        dica = rotulo("Arraste uma nota até a pasta para mover, ou uma nota em cima da outra para criar uma pasta.", "meta",
                      wrap=True, margin_start=14, margin_end=10, margin_bottom=12)
        caixa.append(dica)
        return caixa

    def _montar_pastas(self) -> None:
        contagem: dict[str, int] = {}
        for n in self.notas:
            contagem[n["pasta"] or "-"] = contagem.get(n["pasta"] or "-", 0) + 1
        pastas = self.armazem.pastas()
        itens = [("*", "Todas as notas", "view-list-symbolic", len(self.notas))]
        if pastas:
            itens.append(("-", "Sem pasta", "document-open-symbolic", contagem.get("-", 0)))
        itens += [(p["id"], p["nome"], "folder-symbolic", contagem.get(p["id"], 0)) for p in pastas]
        if self.pasta_filtro not in {i for i, *_ in itens}:
            self.pasta_filtro = "*"
        self._montando_pastas = True
        if self.compacto:
            esvaziar(self.pastas_caixa)
            chips = Chips([(i, nome, icone) for i, nome, icone, _n in itens if i != "-"], self.pasta_filtro, self.filtrar_pasta,
                          hexpand=True)
            for id_, botao in chips.botoes.items():
                if id_ != "*":
                    self._alvo_pasta(botao, id_)
            nova = Gtk.Button(icon_name="folder-new-symbolic", tooltip_text="Nova pasta", action_name="win.nova-pasta")
            nova.add_css_class("chip-filtro")
            chips.append(nova)
            self.pastas_caixa.append(chips)
        else:
            self.nav_pastas.remove_all()
            for id_, nome, icone, n in itens:
                linha = Gtk.ListBoxRow()
                linha.pasta = id_
                b = Gtk.Box(spacing=10, margin_top=3, margin_bottom=3)
                b.append(Gtk.Image(icon_name=icone))
                b.append(rotulo(nome, hexpand=True, ellipsize=3))
                b.append(rotulo(str(n) if n else "", "contagem"))
                linha.set_child(b)
                if id_ != "*":
                    self._alvo_pasta(linha, None if id_ == "-" else id_)
                if id_ not in ("*", "-"):
                    # Pastas também se arrastam (para mudar a ordem)
                    arrasto = Gtk.DragSource(actions=Gdk.DragAction.MOVE)
                    arrasto.connect("prepare", lambda *_, i=id_: Gdk.ContentProvider.new_for_value(PREFIXO_PASTA + i))
                    arrasto.connect("drag-begin", lambda fonte, _d, w=linha: fonte.set_icon(Gtk.WidgetPaintable.new(w), 0, 0))
                    linha.add_controller(arrasto)
                    clique = Gtk.GestureClick(button=Gdk.BUTTON_SECONDARY)
                    clique.connect("pressed", lambda _g, _n, x, y, w=linha, i=id_: self._menu_pasta(w, i, x, y))
                    linha.add_controller(clique)
                self.nav_pastas.append(linha)
                if id_ == self.pasta_filtro:
                    self.nav_pastas.select_row(linha)
        self._montando_pastas = False
        self.janela.atualizar_acoes_pasta()

    def filtrar_pasta(self, id_: str) -> None:
        if self._montando_pastas or id_ == self.pasta_filtro:
            return
        self.pasta_filtro = id_
        self._preencher()
        self.janela.atualizar_acoes_pasta()

    def pasta_aberta(self) -> str | None:
        """O id da pasta escolhida no filtro (None em "Todas" e "Sem pasta")."""
        return self.pasta_filtro if self.pasta_filtro not in ("*", "-") else None

    def _alvo_pasta(self, alvo: Gtk.Widget, pasta: str | None) -> None:
        """Uma nota solta na pasta vai para ela; uma pasta solta em outra muda de
        lugar (antes ou depois, pela metade em que soltou)."""
        soltar = Gtk.DropTarget.new(GObject.TYPE_STRING, Gdk.DragAction.MOVE)
        soltar.set_preload(True)

        def marcar(classe):
            for c in ("soltar-antes", "soltar-depois", "alvo-soltar"):
                alvo.remove_css_class(c)
            if classe:
                alvo.add_css_class(classe)

        def tipo(valor, y):
            if isinstance(valor, str) and valor.startswith(PREFIXO_PASTA):
                if not pasta or valor == PREFIXO_PASTA + pasta or not isinstance(alvo, Gtk.ListBoxRow):
                    return None
                return "soltar-antes" if y < (alvo.get_height() or 1) / 2 else "soltar-depois"
            return "alvo-soltar"

        def passando(t, _x, y):
            classe = tipo(t.get_value(), y)
            marcar(classe)
            return Gdk.DragAction.MOVE if classe else 0

        def solto(_t, valor, _x, y):
            classe = tipo(valor, y)
            marcar(None)
            if not classe or not isinstance(valor, str):
                return False
            if classe == "alvo-soltar":
                # Depois do soltar: mover refaz a lista de pastas (inclusive este alvo)
                GLib.idle_add(lambda: (self._mover(valor, pasta), False)[1])
            else:
                id_ = valor[len(PREFIXO_PASTA):]
                GLib.idle_add(lambda: (self.armazem.reordenar_pasta(id_, pasta, classe == "soltar-depois"), self.atualizar(), False)[2])
            return True

        soltar.connect("enter", passando)
        soltar.connect("motion", passando)
        soltar.connect("leave", lambda *_: marcar(None))
        soltar.connect("drop", solto)
        alvo.add_controller(soltar)

    def _mover(self, arquivo: str, pasta: str | None) -> None:
        antes = self.armazem.info(arquivo).get("pasta")
        if antes == pasta or (not antes and not pasta):
            return
        if arquivo == self.atual:
            self.salvar_agora()
        self.armazem.mover(arquivo, pasta)
        self.atualizar()
        self.janela.avisar(f"Movida para “{self.armazem.nome_pasta(pasta)}”",
                           desfazer=lambda: (self.armazem.mover(arquivo, antes), self.atualizar()))

    def _popup_pasta(self, botao: Gtk.MenuButton) -> None:
        """Menu da migalha em cima do título: as pastas, para mover a nota aberta."""
        if not self.atual:
            return
        atual = self.armazem.info(self.atual).get("pasta")
        pop = Gtk.Popover()
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, margin_top=6, margin_bottom=6, margin_start=6, margin_end=6)
        for id_, nome, icone in [(None, "Sem pasta", "document-open-symbolic")] + [(p["id"], p["nome"], "folder-symbolic") for p in self.armazem.pastas()]:
            b = Gtk.Button()
            b.add_css_class("flat")
            conteudo = Gtk.Box(spacing=8)
            conteudo.append(Gtk.Image(icon_name=icone))
            conteudo.append(rotulo(nome, hexpand=True))
            if (id_ or None) == (atual if self.armazem.pasta(atual) else None):
                conteudo.append(Gtk.Image(icon_name="object-select-symbolic"))
            b.set_child(conteudo)
            b.connect("clicked", lambda *_, i=id_: (pop.popdown(), self._mover(self.atual, i)))
            caixa.append(b)
        caixa.append(Gtk.Separator(margin_top=4, margin_bottom=4))
        nova = Gtk.Button()
        nova.add_css_class("flat")
        nova.set_child(Adw.ButtonContent(icon_name="folder-new-symbolic", label="Nova pasta…"))
        nova.connect("clicked", lambda *_: (pop.popdown(), self.nova_pasta(mover=self.atual)))
        caixa.append(nova)
        pop.set_child(caixa)
        botao.set_popover(pop)

    def _menu_pasta(self, linha, id_: str, x, y) -> None:
        pop = Gtk.Popover()
        pop.set_parent(linha)
        r = Gdk.Rectangle()
        r.x, r.y, r.width, r.height = int(x), int(y), 1, 1
        pop.set_pointing_to(r)
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, margin_top=6, margin_bottom=6, margin_start=6, margin_end=6)
        for texto, funcao in (("Renomear…", lambda: self.renomear_pasta(id_)), ("Excluir…", lambda: self.apagar_pasta(id_))):
            b = Gtk.Button(label=texto)
            b.add_css_class("flat")
            b.get_child().set_xalign(0)
            b.connect("clicked", lambda *_, f=funcao: (pop.popdown(), f()))
            caixa.append(b)
        pop.set_child(caixa)
        pop.connect("closed", lambda p: GLib.idle_add(p.unparent))
        pop.popup()

    def _pedir_nome(self, titulo: str, inicial: str, botao: str, ao_ok) -> None:
        dialogo = Adw.AlertDialog(heading=titulo)
        entrada = Gtk.Entry(text=inicial, placeholder_text="Nome da pasta", activates_default=True)
        dialogo.set_extra_child(entrada)
        dialogo.add_response("cancelar", "Cancelar")
        dialogo.add_response("ok", botao)
        dialogo.set_response_appearance("ok", Adw.ResponseAppearance.SUGGESTED)
        dialogo.set_default_response("ok")
        dialogo.set_close_response("cancelar")
        dialogo.set_response_enabled("ok", bool(inicial.strip()))
        entrada.connect("changed", lambda e: dialogo.set_response_enabled("ok", bool(e.get_text().strip())))
        dialogo.connect("response", lambda _d, r: r == "ok" and entrada.get_text().strip() and ao_ok(entrada.get_text().strip()))
        dialogo.present(self.janela)
        entrada.grab_focus()

    def nova_pasta(self, mover: str | None = None) -> None:
        def criar(nome):
            id_ = self.armazem.criar_pasta(nome)
            if mover:
                self._mover(mover, id_)
            else:
                self.pasta_filtro = id_
                self.atualizar()
        self._pedir_nome("Nova pasta", "", "Criar", criar)

    def renomear_pasta(self, id_: str | None = None) -> None:
        id_ = id_ or self.pasta_aberta()
        if not self.armazem.pasta(id_):
            return
        self._pedir_nome("Renomear pasta", self.armazem.nome_pasta(id_), "Renomear",
                         lambda nome: (self.armazem.renomear_pasta(id_, nome), self.atualizar()))

    def apagar_pasta(self, id_: str | None = None) -> None:
        id_ = id_ or self.pasta_aberta()
        pasta = self.armazem.pasta(id_)
        if not pasta:
            return
        dentro = [n["arquivo"] for n in self.notas if n["pasta"] == id_]
        n = len(dentro)
        dialogo = Adw.AlertDialog(heading=f"Excluir a pasta “{pasta['nome']}”?",
                                  body=(f"{'A nota dela continua' if n == 1 else f'As {n} notas dela continuam'} no app, em “Sem pasta”."
                                        if n else "A pasta está vazia."))
        dialogo.add_response("cancelar", "Cancelar")
        if n:
            dialogo.add_response("com-notas", "Excluir com as notas")
            dialogo.set_response_appearance("com-notas", Adw.ResponseAppearance.DESTRUCTIVE)
        dialogo.add_response("excluir", "Excluir pasta")
        dialogo.set_response_appearance("excluir", Adw.ResponseAppearance.DESTRUCTIVE if not n else Adw.ResponseAppearance.SUGGESTED)
        dialogo.set_default_response("cancelar")
        dialogo.set_close_response("cancelar")

        def respondeu(_d, resposta):
            if resposta == "excluir":
                self.armazem.apagar_pasta(id_)
                self.atualizar()

                def desfazer():
                    self.armazem.carregar()
                    self.armazem.meta["pastas"].append(pasta)
                    for arquivo in dentro:
                        self.armazem.meta["notas"].setdefault(arquivo, {})["pasta"] = id_
                    self.armazem.salvar_meta()
                    self.atualizar()
                self.janela.avisar("Pasta excluída", desfazer=desfazer)
            elif resposta == "com-notas":
                if self.atual in dentro:
                    self.salvar_agora()
                    self.abrir(None)
                for arquivo in dentro:
                    self.armazem.apagar(arquivo)
                self.armazem.apagar_pasta(id_)
                self.janela.recarregar_tudo()
                self.janela.avisar(f"Pasta excluída · {n} nota{'' if n == 1 else 's'} nas notas antigas")
        dialogo.connect("response", respondeu)
        dialogo.present(self.janela)

    def definir_por_dia(self, ligado: bool) -> None:
        self.armazem.definir_preferencia("notas_modo", "dia" if ligado else "cartoes")
        self._preencher()

    def definir_dia_por(self, qual: str) -> None:
        self.armazem.definir_preferencia("notas_dia_por", qual)
        if self.armazem.notas_por_dia():
            self._preencher()

    def mudar_ordem(self, ordem: str) -> None:
        self.armazem.definir_ordem(ordem)
        self.atualizar()

    # ── nota aberta ─────────────────────────────────────────────

    def abrir(self, arquivo: str | None) -> None:
        self.salvar_agora()
        self._renomear()
        self.atual = arquivo
        self._carregando = True
        if arquivo is None:
            self.editor.definir("")
            self.titulo.set_text("")
            self.pilha.set_visible_child_name("vazio")
            self.divisao.voltar()
        else:
            texto = self.armazem.ler(arquivo)
            self.editor.definir(texto)
            self.ultimo_salvo = texto
            n = next((z for z in self.notas if z["arquivo"] == arquivo), None)
            if self.armazem.nome_padrao(arquivo):
                self.titulo.set_text("")
                self.titulo.set_placeholder_text((n or {}).get("titulo") or "Sem título")
            else:
                self.titulo.set_text(self.armazem.nome_base(arquivo))
                self.titulo.set_placeholder_text("Sem título")
            self._mostrar_modo()
            linha = self.lista.get_first_child()
            while linha:
                if getattr(linha, "arquivo", None) == arquivo:
                    self.lista.select_row(linha)
                    break
                linha = linha.get_next_sibling()
        self.sujo = False
        self._carregando = False
        self._mostrar_cabecalho()

    def ler(self, ativo: bool) -> None:
        """Alterna entre editar e ver o Markdown formatado (Ctrl+E)."""
        if self.botao_ler.get_active() != ativo:
            self.botao_ler.set_active(ativo)  # chama de novo pelo toggled
            return
        self.lendo = ativo
        self.salvar_agora()
        self._mostrar_modo()
        if not ativo and self.atual:
            self.editor.grab_focus()

    def _mostrar_modo(self) -> None:
        if self.atual is None:
            return
        if self.lendo:
            self.leitor.mostrar(self.editor.texto() or "*Nota vazia — Ctrl+E para escrever.*")
        self.ferramentas_caixa.set_visible(not self.lendo)
        self.botao_ler.set_tooltip_text("Editar (Ctrl+E)" if self.lendo else "Ver formatado (Ctrl+E)")
        self.pilha.set_visible_child_name("leitura" if self.lendo else "editor")

    def _mostrar_cabecalho(self) -> None:
        aberta = self.atual is not None
        self.cabecalho.set_visible(aberta)
        self.acoes.set_visible(aberta)
        if not aberta:
            self.status.set_text("")
            return
        n = next((z for z in self.notas if z["arquivo"] == self.atual), {})
        self._carregando = True
        self.botao_fixar.set_active(n.get("fixada", False))
        self._carregando = False
        self.rotulo_pasta.set_text(self.armazem.nome_pasta(n.get("pasta")))
        esvaziar(self.linha_cores)
        cor = n.get("cor")
        self.linha_cores.append(bolinha(None, not cor, self._definir_cor, True, "Sem cor"))
        for c, _nome, _hex in CORES:
            self.linha_cores.append(bolinha(c, cor == c, self._definir_cor, True, self.armazem.rotulo(c)))
        rotulo = Gtk.Label(label=self.armazem.rotulo(cor) if cor else "")
        rotulo.add_css_class("rotulo-cor")
        if cor:
            rotulo.add_css_class(f"texto-{cor}")
        self.linha_cores.append(rotulo)
        self.atualizar_status()

    def atualizar_status(self) -> None:
        if self.atual is None:
            return
        palavras = len(self.editor.texto().split())
        try:
            editada = relativo(int(self.armazem.caminho(self.atual).stat().st_mtime))
        except OSError:
            editada = ""
        self.status.set_text(f"{'Salvando…' if self.sujo else 'Salvo'}  ·  {palavras} palavra{'' if palavras == 1 else 's'}"
                             + (f"  ·  editada {editada}" if editada else ""))

    def _definir_cor(self, cor) -> None:
        if self.atual:
            self.armazem.definir_cor(self.atual, cor)
            self.atualizar()

    def _fixar_clicado(self, botao) -> None:
        if self._carregando or not self.atual:
            return
        n = next((z for z in self.notas if z["arquivo"] == self.atual), {})
        if n.get("fixada", False) != botao.get_active():
            self.armazem.alternar_fixada(self.atual)
            self.atualizar()

    def alternar_fixada(self) -> None:
        self.botao_fixar.set_active(not self.botao_fixar.get_active())

    # ── salvar e renomear ───────────────────────────────────────

    def _texto_mudou(self, *_):
        if self._carregando or self.atual is None:
            return
        self.sujo = True
        self.atualizar_status()
        if self._salvar_id:
            GLib.source_remove(self._salvar_id)
        self._salvar_id = GLib.timeout_add(700, self._salvar_tempo)

    def _salvar_tempo(self):
        self._salvar_id = 0
        self.salvar_agora()
        return GLib.SOURCE_REMOVE

    def salvar_agora(self) -> None:
        if self._salvar_id:
            GLib.source_remove(self._salvar_id)
            self._salvar_id = 0
        if self.atual and self.sujo:
            texto = self.editor.texto()
            self.armazem.salvar(self.atual, texto)
            self.ultimo_salvo = texto
            self.sujo = False
            self.atualizar_status()

    def _titulo_mudou(self, *_):
        if self._carregando or self.atual is None:
            return
        if self._renomear_id:
            GLib.source_remove(self._renomear_id)
        self._renomear_id = GLib.timeout_add(1200, lambda: (self._renomear(), GLib.SOURCE_REMOVE)[1])

    def _renomear(self) -> None:
        if self._renomear_id:
            GLib.source_remove(self._renomear_id)
            self._renomear_id = 0
        if not self.atual:
            return
        titulo = self.titulo.get_text().strip()
        if titulo:
            novo = self.armazem.renomear(self.atual, titulo)
            if novo != self.atual:
                self.atual = novo
                self.atualizar()

    # ── criar, apagar, converter, exportar, importar ────────────

    def nova(self) -> None:
        self.busca.set_text("")
        self.filtro_cor = None
        # Nasce na pasta que está aberta
        pasta = self.pasta_filtro if self.pasta_filtro not in ("*", "-") else None
        nome = self.armazem.criar("", "", pasta=pasta)
        self.atualizar()
        self.abrir(nome)
        self.divisao.mostrar_fim()
        self.titulo.grab_focus()

    def apagar(self) -> None:
        if not self.atual:
            return
        self.sujo = self.sujo or self.editor.texto() != self.ultimo_salvo
        self.salvar_agora()
        resultado, desfazer = self.armazem.apagar(self.atual)
        self.abrir(None)
        self.atualizar()
        self.janela.avisar("Nota vazia apagada" if resultado == "apagada" else "Movida para as notas antigas",
                           desfazer=lambda: (desfazer(), self.janela.recarregar_tudo()))

    def converter(self, arquivo: str) -> None:
        """Nota → tarefa (o título vira a tarefa e o texto, a descrição), como no plugin."""
        if arquivo == self.atual:
            self.salvar_agora()
        texto = self.armazem.ler(arquivo)
        titulo, _ = self.armazem.resumo(arquivo, texto)
        descricao = texto.split("\n", 1)[1] if self.armazem.nome_padrao(arquivo) and "\n" in texto else ("" if self.armazem.nome_padrao(arquivo) else texto)
        cor = self.armazem.info(arquivo).get("cor")
        t = self.janela.tarefas.adicionar({"titulo": titulo, "descricao": descricao.strip(), "cor": cor})
        self.armazem.carregar()
        self.armazem.caminho(arquivo).unlink(missing_ok=True)
        self.armazem.meta["notas"].pop(arquivo, None)
        self.armazem.salvar_meta()
        if arquivo == self.atual:
            self.atual = None
        self.janela.recarregar_tudo()
        self.janela.avisar("Convertida em tarefa", botao="Ver", acao=lambda: self.janela.ir_para_tarefa(t["id"]))

    def converter_trecho(self, tarefas: list[dict], removido: str, posicao: int) -> None:
        """Botão direito no texto → tarefas. O trecho já saiu da nota; Desfazer devolve tudo."""
        arquivo = self.atual
        cor = self.armazem.info(arquivo).get("cor") if arquivo else None
        criadas = [self.janela.tarefas.adicionar({**t, "cor": cor}) for t in tarefas]
        self.salvar_agora()
        self.janela.pagina_tarefas.atualizar()
        self.janela.atualizar_contagens()
        ids = {t["id"] for t in criadas}

        def desfazer():
            tarefas_ = self.janela.tarefas
            tarefas_.carregar()
            tarefas_.lista = [t for t in tarefas_.lista if t["id"] not in ids]
            tarefas_.salvar()
            if arquivo == self.atual:
                b = self.editor.buffer
                b.begin_user_action()
                b.insert(b.get_iter_at_offset(min(posicao, b.get_char_count())), removido)
                b.end_user_action()
                self.salvar_agora()
            elif arquivo:
                texto = self.armazem.ler(arquivo)
                self.armazem.salvar(arquivo, texto[:posicao] + removido + texto[posicao:])
            self.janela.pagina_tarefas.atualizar()
            self.janela.atualizar_contagens()

        n = len(criadas)
        self.janela.avisar(f"{n} tarefa{'s' if n > 1 else ''} criada{'s' if n > 1 else ''}" if n > 1
                           else f"Tarefa criada: {criadas[0]['titulo'][:40]}", desfazer=desfazer, tempo=6)

    def _linha_pdf(self, popover: Gtk.Popover) -> Gtk.Widget:
        linha = Gtk.Box(spacing=2, hexpand=True)
        linha.add_css_class("linha-pdf")
        principal = Gtk.Button(hexpand=True, action_name="win.exportar", action_target=GLib.Variant.new_string("pdf"),
                               tooltip_text="Exportar com as opções da última vez")
        principal.set_child(Gtk.Label(label="PDF", xalign=0))
        principal.add_css_class("flat")
        principal.add_css_class("principal")
        opcoes = Gtk.Button(icon_name="view-more-horizontal-symbolic", action_name="win.exportar",
                            action_target=GLib.Variant.new_string("pdf-opcoes"),
                            tooltip_text="Exportação avançada: tema, papel, capa… com prévia")
        opcoes.add_css_class("flat")
        opcoes.add_css_class("opcoes")
        for b in (principal, opcoes):
            b.connect("clicked", lambda *_: popover.popdown())
        linha.append(principal)
        linha.append(opcoes)
        return linha

    def exportar(self, formato: str) -> None:
        if not self.atual:
            return
        self.salvar_agora()
        titulo = self.titulo.get_text().strip() or self.titulo.get_placeholder_text() or "nota"
        self.janela.exportar(self.armazem.caminho(self.atual), titulo, formato)

    def importar(self) -> None:
        filtro = Gtk.FileFilter(name="Markdown e texto")
        for padrao in ("*.md", "*.markdown", "*.txt"):
            filtro.add_pattern(padrao)
        filtros = Gio.ListStore.new(Gtk.FileFilter)
        filtros.append(filtro)
        dialogo = Gtk.FileDialog(title="Importar notas", filters=filtros, default_filter=filtro)

        def escolhidos(d, resultado):
            try:
                arquivos = d.open_multiple_finish(resultado)
            except GLib.Error:
                return
            criadas = []
            for i in range(arquivos.get_n_items()):
                caminho = Path(arquivos.get_item(i).get_path())
                try:
                    criadas.append(self.armazem.criar(caminho.stem, caminho.read_text(encoding="utf-8", errors="replace")))
                except OSError:
                    continue
            if criadas:
                self.atualizar()
                self.abrir(criadas[0])
                self.janela.avisar(f"{len(criadas)} nota{'s' if len(criadas) > 1 else ''} importada{'s' if len(criadas) > 1 else ''}")

        dialogo.open_multiple(self.janela, None, escolhidos)

    # ── mudanças de fora ────────────────────────────────────────

    def recarregar_de_fora(self) -> None:
        self.atualizar()
        if self.atual and not self.sujo:
            texto = self.armazem.ler(self.atual)
            if texto != self.ultimo_salvo and texto != self.editor.texto():
                b = self.editor.buffer
                cursor = b.get_iter_at_mark(b.get_insert()).get_offset()
                self._carregando = True
                self.editor.definir(texto)
                b.place_cursor(b.get_iter_at_offset(min(cursor, len(texto))))
                self._carregando = False
                self.ultimo_salvo = texto

    def tique(self) -> None:
        self._preencher()
        self.atualizar_status()
