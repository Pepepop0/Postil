"""Imagens nas notas: colar (Ctrl+V), guardar em anexos/ e mostrar no texto.

A nota continua Markdown puro: a imagem é uma linha `![](anexos/arquivo.png)`,
com o caminho relativo à pasta das notas (abre igual no Obsidian e afins).

Para mostrar a imagem, o buffer do TextView NÃO ganha nenhum caractere (isso
bagunçaria as posições usadas pelo realce e pelo desfazer): a linha da imagem
ganha um espaço embaixo (pixels_below_lines de uma tag) e a figura é posta ali
como sobreposição do TextView (add_overlay), que rola junto com o texto.
"""

from __future__ import annotations

import datetime as dt
import re
import shutil
import urllib.parse
from pathlib import Path

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, Gio, GLib, Gtk  # noqa: E402

PASTA_ANEXOS = "anexos"
IMAGEM_LINHA = re.compile(r"^\s*!\[([^\]]*)\]\(<?([^)>]+?)>?\)\s*$")
EXTENSOES = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".svg", ".avif", ".tif", ".tiff"}
ESPACO = 8          # px entre a linha do Markdown, a figura e o texto seguinte
ALTURA_MAXIMA = 420


def resolver(pasta: Path | None, alvo: str) -> Path | None:
    alvo = alvo.strip()
    if not alvo or re.match(r"^[a-z][a-z0-9+.-]*://", alvo, re.I) and not alvo.startswith("file://"):
        return None  # imagens da internet não são baixadas
    if alvo.startswith("file://"):
        return Path(urllib.parse.unquote(urllib.parse.urlparse(alvo).path))
    caminho = Path(urllib.parse.unquote(alvo)).expanduser()
    if not caminho.is_absolute() and pasta is not None:
        caminho = pasta / caminho
    return caminho


def _nome_livre(pasta: Path, base: str, ext: str) -> Path:
    base = re.sub(r"[^\w.-]+", "-", base).strip("-.") or "imagem"
    destino = pasta / f"{base}{ext}"
    n = 2
    while destino.exists():
        destino = pasta / f"{base}-{n}{ext}"
        n += 1
    return destino


def _relativo(pasta_notas: Path, destino: Path) -> str:
    return urllib.parse.quote(destino.relative_to(pasta_notas).as_posix(), safe="/-_.~")


def salvar_textura(textura: Gdk.Texture, pasta_notas: Path) -> str:
    anexos = pasta_notas / PASTA_ANEXOS
    anexos.mkdir(parents=True, exist_ok=True)
    destino = _nome_livre(anexos, dt.datetime.now().strftime("imagem-%Y-%m-%d-%H%M%S"), ".png")
    textura.save_to_png(str(destino))
    return _relativo(pasta_notas, destino)


def copiar_arquivo(origem: Path, pasta_notas: Path) -> str:
    """Imagem copiada no gerenciador de arquivos: guarda uma cópia nos anexos."""
    try:
        origem.resolve().relative_to(pasta_notas.resolve())
        return _relativo(pasta_notas.resolve(), origem.resolve())  # já está na pasta das notas
    except ValueError:
        pass
    anexos = pasta_notas / PASTA_ANEXOS
    anexos.mkdir(parents=True, exist_ok=True)
    destino = _nome_livre(anexos, origem.stem, origem.suffix.lower())
    shutil.copy2(origem, destino)
    return _relativo(pasta_notas, destino)


def tipo_na_area(clipboard: Gdk.Clipboard) -> str | None:
    """'textura', 'arquivos' ou None (texto comum: o Ctrl+V normal resolve)."""
    formatos = clipboard.get_formats()
    tipos = formatos.get_mime_types() or []
    if "text/uri-list" in tipos or formatos.contain_gtype(Gdk.FileList):
        return "arquivos"
    tem_texto = any(t.startswith("text/plain") or t in ("UTF8_STRING", "STRING", "TEXT") for t in tipos)
    # vinda de outro app: "image/png" etc.; copiada aqui dentro: o tipo GdkTexture (ou um derivado)
    tem_imagem = any(t.startswith("image/") for t in tipos) or any(
        g.is_a(Gdk.Texture.__gtype__) for g in (formatos.get_gtypes() or []))
    if tem_imagem and not tem_texto:
        return "textura"
    return None


def ler_area(clipboard: Gdk.Clipboard, pasta_notas: Path, pronto) -> None:
    """Lê a imagem (ou os arquivos de imagem) da área de transferência e chama
    pronto(lista de caminhos relativos); lista vazia = não era imagem."""
    tipo = tipo_na_area(clipboard)
    if tipo == "textura":
        def chegou(c, resultado):
            try:
                pronto([salvar_textura(c.read_texture_finish(resultado), pasta_notas)])
            except (GLib.Error, OSError):
                pronto([])
        clipboard.read_texture_async(None, chegou)
    elif tipo == "arquivos":
        def chegaram(c, resultado):
            try:
                lista = c.read_value_finish(resultado)
                arquivos = [Path(f.get_path()) for f in lista.get_files() if f.get_path()]
            except (GLib.Error, TypeError, AttributeError):
                arquivos = []
            imagens = [a for a in arquivos if a.suffix.lower() in EXTENSOES and a.is_file()]
            try:
                pronto([copiar_arquivo(a, pasta_notas) for a in imagens])
            except OSError:
                pronto([])
        clipboard.read_value_async(Gdk.FileList, GLib.PRIORITY_DEFAULT, None, chegaram)
    else:
        pronto([])


class _Figura:
    def __init__(self, galeria: "Galeria", indice: int) -> None:
        self.galeria = galeria
        self.linha = 0
        self.caminho: Path | None = None
        self.textura: Gdk.Texture | None = None
        self.tamanho = (0, 0)
        self.posicao: tuple[int, int] | None = None
        self.espaco = -1
        self.tag = galeria.view.get_buffer().create_tag(None)
        self.figura = Gtk.Picture(can_shrink=True, content_fit=Gtk.ContentFit.CONTAIN,
                                  halign=Gtk.Align.START, valign=Gtk.Align.START)
        self.figura.add_css_class("imagem-nota")
        self.figura.set_overflow(Gtk.Overflow.HIDDEN)
        self.figura.set_cursor_from_name("pointer")
        self.figura.set_tooltip_text("Clique para abrir · botão direito para mais opções")
        clique = Gtk.GestureClick()
        clique.connect("released", lambda *_: self._abrir())
        self.figura.add_controller(clique)
        # Botão direito: abrir, copiar e (no editor) excluir
        acoes = Gio.SimpleActionGroup()
        for nome, funcao in (("abrir", self._abrir), ("copiar", self._copiar), ("excluir", self._excluir)):
            acao = Gio.SimpleAction.new(nome, None)
            acao.connect("activate", lambda *_a, f=funcao: f())
            acoes.add_action(acao)
        self.figura.insert_action_group("imagem", acoes)
        self.menu: Gtk.PopoverMenu | None = None
        direito = Gtk.GestureClick(button=Gdk.BUTTON_SECONDARY)
        direito.connect("pressed", lambda g, _n, x, y: (g.set_state(Gtk.EventSequenceState.CLAIMED), self._menu(x, y)))
        self.figura.add_controller(direito)

    def _menu(self, x, y) -> None:
        modelo = Gio.Menu()
        modelo.append("Abrir imagem", "imagem.abrir")
        modelo.append("Copiar imagem", "imagem.copiar")
        if self.galeria.ao_excluir is not None:
            excluir = Gio.Menu()
            excluir.append("Excluir imagem", "imagem.excluir")
            modelo.append_section(None, excluir)
        if self.menu is None:
            self.menu = Gtk.PopoverMenu(has_arrow=False, halign=Gtk.Align.START)
            self.menu.set_parent(self.figura)
        self.menu.set_menu_model(modelo)
        r = Gdk.Rectangle()
        r.x, r.y, r.width, r.height = int(x), int(y), 1, 1
        self.menu.set_pointing_to(r)
        self.menu.popup()

    def _abrir(self) -> None:
        if self.caminho and self.caminho.exists():
            Gtk.FileLauncher.new(Gio.File.new_for_path(str(self.caminho))).launch(self.galeria.view.get_root(), None, None, None)

    def _copiar(self) -> None:
        if self.textura is not None:
            self.figura.get_clipboard().set_content(Gdk.ContentProvider.new_for_value(self.textura))

    def _excluir(self) -> None:
        if self.galeria.ao_excluir is not None:
            self.galeria.ao_excluir(self.linha)

    def desativar(self) -> None:
        """Fora de uso: some da tela, mas continua guardada para a próxima imagem.
        (O TextView.remove() do GTK não tira sobreposições: só avisa "is not a
        child" e a figura ficaria presa na tela. Por isso nunca removemos.)"""
        self.caminho = None
        self.textura = None
        self.tamanho = (0, 0)
        self.figura.set_paintable(None)
        self.figura.set_visible(False)
        if self.menu is not None:
            self.menu.popdown()
        if self.espaco != 0:
            self.espaco = 0
            self.tag.set_property("pixels-below-lines", 0)


class Galeria:
    """As figuras de um TextView, presas às linhas que as citam."""

    _texturas: dict = {}  # caminho → (mtime, textura): compartilhado entre editor e leitura

    def __init__(self, view: Gtk.TextView) -> None:
        self.view = view
        self.figuras: list[_Figura] = []
        self.ativas = 0
        self.ao_excluir = None  # callback(linha) — só o editor exclui

    @classmethod
    def textura(cls, caminho: Path | None) -> Gdk.Texture | None:
        if caminho is None:
            return None
        try:
            mtime = caminho.stat().st_mtime_ns
        except OSError:
            return None
        guardada = cls._texturas.get(caminho)
        if guardada and guardada[0] == mtime:
            return guardada[1]
        try:
            textura = Gdk.Texture.new_from_filename(str(caminho))
        except GLib.Error:
            textura = None
        cls._texturas[caminho] = (mtime, textura)
        return textura

    def definir(self, itens: list[tuple[int, Path | None]]) -> None:
        """itens = [(número da linha no buffer, caminho da imagem)]."""
        while len(self.figuras) < len(itens):
            self.figuras.append(_Figura(self, len(self.figuras)))
        for f in self.figuras[len(itens):]:
            f.desativar()
        self.ativas = len(itens)
        buffer = self.view.get_buffer()
        for f, (linha, caminho) in zip(self.figuras, itens):
            f.linha = linha
            if caminho != f.caminho or f.textura is None:
                f.caminho = caminho
                f.textura = self.textura(caminho)
                f.figura.set_paintable(f.textura)
            # a tag some a cada realce (remove_all_tags): reaplica na linha
            ini = buffer.get_iter_at_line(linha)
            ini = ini[1] if isinstance(ini, tuple) else ini
            fim = ini.copy()
            if not fim.ends_line():
                fim.forward_to_line_end()
            buffer.apply_tag(f.tag, ini, fim)
        self.posicionar()

    def posicionar(self) -> None:
        """Chamado a cada quadro: acompanha largura, quebra de linha e edições acima."""
        v = self.view
        largura = v.get_width() - v.get_left_margin() - v.get_right_margin()
        if largura <= 40 or not self.figuras:
            return
        buffer = v.get_buffer()
        for f in self.figuras[:self.ativas]:
            t = f.textura
            if t is None or t.get_width() <= 0:
                if f.espaco != 0:
                    f.espaco = 0
                    f.tag.set_property("pixels-below-lines", 0)
                f.figura.set_visible(False)
                continue
            f.figura.set_visible(True)
            w = min(t.get_width(), largura)
            h = max(1, round(w * t.get_height() / t.get_width()))
            if h > ALTURA_MAXIMA:
                h = ALTURA_MAXIMA
                w = max(1, round(h * t.get_width() / t.get_height()))
            if (w, h) != f.tamanho:
                f.tamanho = (w, h)
                f.figura.set_size_request(w, h)
            espaco = h + 2 * ESPACO
            if espaco != f.espaco:
                f.espaco = espaco
                f.tag.set_property("pixels-below-lines", espaco)
            ini = buffer.get_iter_at_line(f.linha)
            ini = ini[1] if isinstance(ini, tuple) else ini
            fim = ini.copy()
            if not fim.ends_line():
                fim.forward_to_line_end()
            y, altura = v.get_line_yrange(fim)
            # a altura da linha já inclui o espaço reservado embaixo
            pos = (v.get_iter_location(ini).x, y + altura - espaco + ESPACO)
            if f.posicao is None:
                v.add_overlay(f.figura, *pos)
                f.posicao = pos
            elif pos != f.posicao:
                v.move_overlay(f.figura, *pos)
                f.posicao = pos
