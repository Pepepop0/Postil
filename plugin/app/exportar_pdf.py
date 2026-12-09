"""Exportação avançada (PDF): tema, cor, página e conteúdo, com prévia ao vivo.

As escolhas ficam em "pdf" no config.json do plugin: a próxima exportação (e a
do painel do Noctalia, que chama o exportar.py sem opções) usa as mesmas.
A prévia são as primeiras páginas do PDF de verdade (exportar.py --formato
previa), refeita um instante depois de cada mudança.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path
import shutil
import tempfile

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk  # noqa: E402

from armazem import gravar_config  # noqa: E402
from comum import bolinha, esvaziar, rotulo  # noqa: E402

PLUGIN = Path(__file__).resolve().parent.parent
SCRIPT = PLUGIN / "exportar.py"


def _modulo_exportar():
    spec = importlib.util.spec_from_file_location("exportar_nota", SCRIPT)
    modulo = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modulo)
    return modulo


EX = _modulo_exportar()

CSS = """
.pdf-previa { background: alpha(currentColor, 0.045); border-right: 1px solid alpha(currentColor, 0.08); }
.pdf-folha { border-radius: 3px; box-shadow: 0 1px 3px rgba(0,0,0,.35), 0 6px 18px rgba(0,0,0,.25); }
.pdf-paginas { font-size: 0.85em; opacity: 0.6; }
.tema-card { padding: 6px; border-radius: 12px; background: none; border: 2px solid transparent; }
.tema-card:hover { background: alpha(currentColor, 0.06); }
.tema-card:checked { border-color: @accent_color; background: alpha(@accent_color, 0.10); }
.tema-mini { min-width: 92px; min-height: 66px; border-radius: 6px; padding: 9px 10px; border: 1px solid alpha(black, 0.12); }
.tema-mini .t { min-height: 6px; min-width: 46px; border-radius: 3px; margin-bottom: 7px; }
.tema-mini .l { min-height: 3px; border-radius: 2px; margin-bottom: 4px; opacity: .55; }
.tema-nome { font-size: 0.88em; font-weight: 600; }
.cor-auto { min-height: 22px; padding: 1px 12px; border-radius: 99px; font-size: 0.88em; font-weight: 600; }
.cor-auto:checked { background: alpha(@accent_bg_color, 0.85); color: @accent_fg_color; }
.tema-desc { font-size: 0.78em; opacity: 0.6; }
"""
for _id, _t in EX.TEMAS.items():
    CSS += (f".tema-{_id} .tema-mini {{ background: {_t['fundo']}; }}"
            f".tema-{_id} .t {{ background: {_t['texto']}; }}"
            f".tema-{_id} .l {{ background: {_t['suave']}; }}"
            f".tema-{_id} .a {{ background: {_t['destaque']}; opacity: 1; }}\n")

ESCOLHAS = {
    "orientacao": [("retrato", "Retrato"), ("paisagem", "Paisagem")],
    "margens": [("estreita", "Estreitas"), ("normal", "Normais"), ("larga", "Largas")],
    "fonte": [("pequena", "Pequeno"), ("normal", "Normal"), ("grande", "Grande")],
    "imagens": [("pequena", "50%"), ("media", "75%"), ("inteira", "100%")],
}
TROCAS = [
    ("capa", "Página de capa", "Título, data e contagem de palavras numa página só"),
    ("info", "Data e palavras abaixo do título", ""),
    ("sumario", "Sumário", "Quando a nota tem duas ou mais seções (##)"),
    ("numeros", "Números de página", "“3 / 12” no canto de baixo"),
    ("cabecalho", "Título e data no alto das páginas", "A partir da segunda página"),
    ("legendas", "Numerar as imagens", "“Figura 1”, “Figura 2”… abaixo de cada uma"),
    ("quebrar", "Cada seção numa página nova", "Quebra de página antes de cada título ##"),
]

_css_carregado = False


def _carregar_css() -> None:
    global _css_carregado
    if not _css_carregado:
        estilo = Gtk.CssProvider()
        estilo.load_from_string(CSS)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), estilo, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        _css_carregado = True


def argumentos(op: dict) -> list[str]:
    """Opções → linha de comando do exportar.py (todas explícitas)."""
    args = []
    for chave in ("tema", "destaque", "papel", "orientacao", "margens", "fonte", "imagens"):
        args += [f"--{chave}", str(op[chave])]
    for chave in EX.BOOLEANAS:
        args.append(f"--{chave}" if op[chave] else f"--sem-{chave}")
    return args


class DialogoPdf(Adw.Dialog):
    def __init__(self, janela, caminho: Path, titulo: str) -> None:
        super().__init__(title="Exportação avançada · PDF", content_width=1000, content_height=700)
        _carregar_css()
        self.janela = janela
        self.caminho = caminho
        self.titulo = titulo
        self.op = EX.normalizar(EX.opcoes_salvas())
        self.cor_nota = EX.cor_da_nota(caminho)
        self.pasta = Path(tempfile.mkdtemp(prefix="nota-pdf-previa-"))
        self._previa_id = 0
        self._rodando = False
        self._pendente = False
        self._vivo = True

        cabeca = Adw.HeaderBar()
        self.botao_abrir = Gtk.Button(label="Abrir prévia", tooltip_text="Gera o PDF completo e abre no leitor de PDF")
        self.botao_abrir.connect("clicked", lambda *_: self._abrir_completo())
        cabeca.pack_start(self.botao_abrir)
        exportar = Gtk.Button(label="Exportar…")
        exportar.add_css_class("suggested-action")
        exportar.connect("clicked", lambda *_: self._escolher_destino())
        cabeca.pack_end(exportar)

        corpo = Gtk.Box()
        corpo.append(self._painel_previa())
        corpo.append(self._painel_opcoes())

        vista = Adw.ToolbarView(content=corpo)
        vista.add_top_bar(cabeca)
        self.set_child(vista)
        self.connect("closed", self._fechou)
        self._agendar_previa(0)

    # ── prévia ──────────────────────────────────────────────────

    def _painel_previa(self) -> Gtk.Widget:
        caixa = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, width_request=420, spacing=10)
        caixa.add_css_class("pdf-previa")
        self.folhas = Gtk.Box(spacing=14, halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER,
                              margin_top=18, margin_bottom=6, margin_start=18, margin_end=18)
        self.carregando = Adw.Spinner(width_request=32, height_request=32, halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
        sobre = Gtk.Overlay(child=self.folhas, vexpand=True)
        sobre.add_overlay(self.carregando)
        caixa.append(sobre)
        self.paginas = rotulo("Gerando prévia…", "pdf-paginas", margin_bottom=14, margin_start=18, margin_end=18,
                              wrap=True, justify=Gtk.Justification.CENTER, xalign=0.5)
        caixa.append(self.paginas)
        return caixa

    def _agendar_previa(self, atraso: int = 350) -> None:
        if self._previa_id:
            GLib.source_remove(self._previa_id)
        self._previa_id = GLib.timeout_add(atraso, self._gerar_previa)

    def _gerar_previa(self):
        self._previa_id = 0
        if self._rodando:
            self._pendente = True
            return GLib.SOURCE_REMOVE
        self._rodando = True
        self.carregando.set_visible(True)
        self.folhas.set_opacity(0.45)
        cmd = ["python3", str(SCRIPT), "--formato", "previa", "--entrada", str(self.caminho), "--titulo", self.titulo,
               "--saida", str(self.pasta / "pagina"), "--paginas-previa", "2"] + argumentos(self.op)
        proc = Gio.Subprocess.new(cmd, Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_PIPE)
        proc.communicate_utf8_async(None, None, self._previa_pronta)
        return GLib.SOURCE_REMOVE

    def _previa_pronta(self, proc, resultado) -> None:
        self._rodando = False
        if not self._vivo:
            return
        try:
            _ok, saida, erro = proc.communicate_utf8_finish(resultado)
        except GLib.Error as e:
            saida, erro = "", e.message
        if self._pendente:
            self._pendente = False
            self._agendar_previa(0)
            return
        self.carregando.set_visible(False)
        self.folhas.set_opacity(1)
        if not proc.get_successful():
            self.paginas.set_text("Sem prévia: " + (erro or "erro desconhecido").strip()[:160])
            return
        linhas = (saida or "").splitlines()
        pngs = [l for l in linhas if l.endswith(".png")]
        total = next((l.split(":", 1)[1] for l in linhas if l.startswith("paginas:")), None)
        esvaziar(self.folhas)
        paisagem = self.op["orientacao"] == "paisagem"
        largura = 186 if not paisagem else 360
        for png in pngs[: 1 if paisagem else 2]:
            textura = Gdk.Texture.new_from_filename(png)
            altura = round(largura * textura.get_height() / max(1, textura.get_width()))
            figura = Gtk.Picture(paintable=textura, can_shrink=True, content_fit=Gtk.ContentFit.CONTAIN,
                                 width_request=largura, height_request=altura, valign=Gtk.Align.CENTER)
            figura.add_css_class("pdf-folha")
            figura.set_overflow(Gtk.Overflow.HIDDEN)
            self.folhas.append(figura)
        if total:
            n = int(total)
            self.paginas.set_text(f"{n} página{'s' if n != 1 else ''} · {EX.PAPEIS[self.op['papel']]}"
                                  f"{' deitado' if paisagem else ''}")

    # ── opções ──────────────────────────────────────────────────

    def _painel_opcoes(self) -> Gtk.Widget:
        pagina = Adw.PreferencesPage(hexpand=True)

        temas = Adw.PreferencesGroup(title="Tema")
        grade = Gtk.FlowBox(selection_mode=Gtk.SelectionMode.NONE, homogeneous=True, max_children_per_line=3,
                            min_children_per_line=3, column_spacing=6, row_spacing=6)
        grupo = None
        for id_, t in EX.TEMAS.items():
            card = Gtk.ToggleButton(group=grupo, active=id_ == self.op["tema"], tooltip_text=t["descricao"])
            grupo = grupo or card
            card.add_css_class("tema-card")
            card.add_css_class(f"tema-{id_}")
            dentro = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
            mini = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            mini.add_css_class("tema-mini")
            titulo_mini = Gtk.Box(halign=Gtk.Align.START)
            titulo_mini.add_css_class("t")
            mini.append(titulo_mini)
            for i, (classe, largura) in enumerate((("a", 34), ("l", 72), ("l", 64), ("l", 70), ("l", 40))):
                linha = Gtk.Box(halign=Gtk.Align.START, width_request=largura)
                linha.add_css_class("l")
                if classe == "a":
                    linha.add_css_class("a")
                mini.append(linha)
            dentro.append(mini)
            dentro.append(rotulo(t["nome"], "tema-nome"))
            card.set_child(dentro)
            card.connect("toggled", lambda b, i=id_: b.get_active() and self._mudar("tema", i))
            grade.append(card)
        temas.add(grade)
        pagina.add(temas)

        cores = Adw.PreferencesGroup(title="Cor de destaque",
                                     description="Links, marcadores e detalhes do tema. "
                                                 "“Automática” usa a cor da nota, ou a do tema se ela não tiver.")
        self.caixa_cores = Gtk.Box(spacing=10, margin_top=4)
        cores.add(self.caixa_cores)
        self._montar_cores()
        pagina.add(cores)

        folha = Adw.PreferencesGroup(title="Página")
        papel = Adw.ComboRow(title="Papel", model=Gtk.StringList.new(list(EX.PAPEIS.values())))
        chaves_papel = list(EX.PAPEIS)
        papel.set_selected(chaves_papel.index(self.op["papel"]))
        papel.connect("notify::selected", lambda r, _p: self._mudar("papel", chaves_papel[r.get_selected()]))
        folha.add(papel)
        for chave, titulo in (("orientacao", "Orientação"), ("margens", "Margens"), ("fonte", "Tamanho do texto"),
                              ("imagens", "Tamanho das imagens")):
            folha.add(self._linha_escolha(chave, titulo))
        pagina.add(folha)

        conteudo = Adw.PreferencesGroup(title="Conteúdo")
        for chave, titulo, sub in TROCAS:
            linha = Adw.SwitchRow(title=titulo, subtitle=sub, active=self.op[chave])
            linha.connect("notify::active", lambda r, _p, c=chave: self._mudar(c, r.get_active()))
            conteudo.add(linha)
        restaurar = Gtk.Button(label="Voltar ao padrão", halign=Gtk.Align.CENTER, margin_top=12)
        restaurar.add_css_class("flat")
        restaurar.connect("clicked", lambda *_: self._restaurar())
        conteudo.add(restaurar)
        pagina.add(conteudo)
        self.pagina_opcoes = pagina
        return pagina

    def _linha_escolha(self, chave: str, titulo: str) -> Adw.ActionRow:
        linha = Adw.ActionRow(title=titulo)
        grupo = Adw.ToggleGroup(valign=Gtk.Align.CENTER)
        for valor, texto in ESCOLHAS[chave]:
            grupo.add(Adw.Toggle(name=valor, label=texto))
        grupo.set_active_name(self.op[chave])
        grupo.connect("notify::active-name", lambda g, _p: g.get_active_name() and self._mudar(chave, g.get_active_name()))
        linha.add_suffix(grupo)
        return linha

    def _montar_cores(self) -> None:
        esvaziar(self.caixa_cores)
        atual = self.op["destaque"]
        auto = Gtk.ToggleButton(label="Automática", active=atual == "auto", valign=Gtk.Align.CENTER)
        auto.add_css_class("cor-auto")
        auto.connect("clicked", lambda *_: self._mudar("destaque", "auto", recriar_cores=True))
        self.caixa_cores.append(auto)
        for id_ in EX.CORES:
            dica = id_.capitalize() + (" (cor da nota)" if id_ == self.cor_nota else "")
            self.caixa_cores.append(bolinha(id_, atual == id_, lambda c: self._mudar("destaque", c, recriar_cores=True), dica=dica))

    def _mudar(self, chave: str, valor, recriar_cores: bool = False) -> None:
        if self.op.get(chave) == valor and not recriar_cores:
            return
        self.op[chave] = valor
        gravar_config(pdf=self.op)
        if recriar_cores:
            self._montar_cores()
        self._agendar_previa()

    def _restaurar(self) -> None:
        self.op = EX.normalizar({})
        gravar_config(pdf=None)
        # remonta o painel de opções com os valores padrão
        corpo = self.pagina_opcoes.get_parent()
        corpo.remove(self.pagina_opcoes)
        corpo.append(self._painel_opcoes())
        self._agendar_previa(0)

    # ── exportar ────────────────────────────────────────────────

    def _rodar(self, destino: str, ao_terminar) -> None:
        cmd = ["python3", str(SCRIPT), "--formato", "pdf", "--entrada", str(self.caminho), "--titulo", self.titulo,
               "--saida", destino] + argumentos(self.op)
        proc = Gio.Subprocess.new(cmd, Gio.SubprocessFlags.STDERR_PIPE | Gio.SubprocessFlags.STDOUT_SILENCE)

        def terminou(p, r):
            try:
                _ok, _saida, erro = p.communicate_utf8_finish(r)
            except GLib.Error as e:
                erro = e.message
            ao_terminar(p.get_successful(), (erro or "erro desconhecido").strip())
        proc.communicate_utf8_async(None, None, terminou)

    def _abrir_completo(self) -> None:
        destino = str(self.pasta / (self._nome_arquivo() + ".pdf"))
        self.botao_abrir.set_sensitive(False)
        self.botao_abrir.set_label("Gerando…")

        def pronto(ok: bool, erro: str) -> None:
            if not self._vivo:
                return
            self.botao_abrir.set_sensitive(True)
            self.botao_abrir.set_label("Abrir prévia")
            if ok:
                Gtk.FileLauncher.new(Gio.File.new_for_path(destino)).launch(self.janela, None, None)
            else:
                self.janela.avisar("Não deu para gerar a prévia: " + erro[:120], tempo=6)
        self._rodar(destino, pronto)

    def _nome_arquivo(self) -> str:
        return "".join("-" if c in '/\\:*?"<>|' else c for c in self.titulo).strip() or "nota"

    def _escolher_destino(self) -> None:
        dialogo = Gtk.FileDialog(title="Exportar nota como PDF", initial_name=f"{self._nome_arquivo()}.pdf")
        downloads = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_DOWNLOAD)
        if downloads:
            dialogo.set_initial_folder(Gio.File.new_for_path(downloads))

        def escolhido(d, resultado):
            try:
                destino = d.save_finish(resultado).get_path()
            except GLib.Error:
                return
            if not destino.lower().endswith(".pdf"):
                destino += ".pdf"
            janela = self.janela
            janela.avisar("Exportando PDF…", tempo=2)
            self.close()

            def pronto(ok: bool, erro: str) -> None:
                if ok:
                    janela.avisar(f"Exportada: {Path(destino).name}", botao="Abrir",
                                  acao=lambda: Gtk.FileLauncher.new(Gio.File.new_for_path(destino)).launch(janela, None, None))
                else:
                    janela.avisar("Não deu para exportar: " + erro[:120], tempo=6)
            self._rodar(destino, pronto)

        dialogo.save(self.janela, None, escolhido)

    def _fechou(self, *_):
        self._vivo = False
        if self._previa_id:
            GLib.source_remove(self._previa_id)
            self._previa_id = 0
        # a prévia aberta no leitor ainda pode estar lendo o arquivo: apaga depois
        pasta = self.pasta
        GLib.timeout_add_seconds(600, lambda: (shutil.rmtree(pasta, ignore_errors=True), GLib.SOURCE_REMOVE)[1])
