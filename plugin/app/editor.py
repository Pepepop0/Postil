"""Editor de Markdown com estilo ao vivo (como o modo de edição do Obsidian).

O texto continua sendo Markdown puro (o arquivo .md não muda de formato), mas
negrito, itálico, títulos, listas, citações e código aparecem formatados
enquanto se digita, com os símbolos (**, #, >…) esmaecidos.

A barra e os atalhos agem direto na seleção; Enter continua listas e Ctrl+Enter
marca/desmarca a tarefa da linha.
"""

from __future__ import annotations

import re
from pathlib import Path

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk, Pango  # noqa: E402

import converter  # noqa: E402
import imagens  # noqa: E402
import tabelas  # noqa: E402

PREFIXO_BLOCO = re.compile(r"^(\s*)(#{1,6} |> |[-*+] \[[ xX]\] |[-*+] |\d+[.)] )")
ITEM_LISTA = re.compile(r"^(\s*)([-*+] \[[ xX]\] |[-*+] |(\d+)([.)]) |> )")


def _rgba(r, g, b, a):
    c = Gdk.RGBA()
    c.red, c.green, c.blue, c.alpha = r, g, b, a
    return c


def _iter_linha(buffer, linha):
    resultado = buffer.get_iter_at_line(linha)
    return resultado[1] if isinstance(resultado, tuple) else resultado


def criar_tags(buffer) -> None:
    """Estilos do Markdown (os mesmos no editor e no modo de leitura)."""
    tabela = buffer.get_tag_table()
    escuro = Adw.StyleManager.get_default().get_dark()
    claro = 1.0 if escuro else 0.0
    definicoes = {
        "h1": dict(scale=1.75, weight=800, pixels_above_lines=14, pixels_below_lines=6),
        "h2": dict(scale=1.45, weight=750, pixels_above_lines=12, pixels_below_lines=4),
        "h3": dict(scale=1.22, weight=700, pixels_above_lines=8, pixels_below_lines=2),
        "h4": dict(scale=1.06, weight=700, pixels_above_lines=6),
        "negrito": dict(weight=700),
        "italico": dict(style=Pango.Style.ITALIC),
        "riscado": dict(strikethrough=True),
        "codigo": dict(family="monospace", background_rgba=_rgba(claro, claro, claro, 0.08)),
        "bloco": dict(family="monospace", paragraph_background_rgba=_rgba(claro, claro, claro, 0.05)),
        "citacao": dict(style=Pango.Style.ITALIC, foreground_rgba=_rgba(claro, claro, claro, 0.72)),
        "marca": dict(foreground_rgba=_rgba(claro, claro, claro, 0.34)),
        "lista": dict(weight=700, foreground_rgba=_rgba(claro, claro, claro, 0.55)),
        "link": dict(underline=Pango.Underline.SINGLE, foreground_rgba=_rgba(0.48, 0.66, 1.0, 1.0)),
        "feita": dict(strikethrough=True, foreground_rgba=_rgba(claro, claro, claro, 0.45)),
        "tabela": dict(family="monospace"),
    }
    for nome, props in definicoes.items():
        antiga = tabela.lookup(nome)
        if antiga is not None:
            tabela.remove(antiga)
        buffer.create_tag(nome, **props)
    for nome, props in (("oculto", dict(invisible=True)), ("marcador", dict(weight=800, foreground_rgba=_rgba(claro, claro, claro, 0.6)))):
        antiga = tabela.lookup(nome)
        if antiga is not None:
            tabela.remove(antiga)
        buffer.create_tag(nome, **props)


class Editor(Gtk.TextView):
    def __init__(self) -> None:
        super().__init__(
            wrap_mode=Gtk.WrapMode.WORD_CHAR, top_margin=6, bottom_margin=160,
            left_margin=36, right_margin=36, pixels_below_lines=3, pixels_inside_wrap=2,
            vexpand=True, hexpand=True,
        )
        self.add_css_class("editor")
        self.buffer = self.get_buffer()
        self.buffer.set_enable_undo(True)
        self._criar_tags()
        self._agendado = 0
        self._largura = 0
        self.pasta: Path | None = None   # pasta das notas (imagens relativas a ela)
        self.ao_converter = None          # callback(tarefas, trecho_removido, posicao) da página
        self.galeria = imagens.Galeria(self)
        self.galeria.ao_excluir = self.excluir_linha
        self._opcoes: list[dict] = []
        self._linha_menu: int | None = None
        self.connect("paste-clipboard", self._colar)
        acoes = Gio.SimpleActionGroup()
        converter_acao = Gio.SimpleAction.new("converter", GLib.VariantType.new("i"))
        converter_acao.connect("activate", lambda _a, v: self._converter(v.get_int32()))
        acoes.add_action(converter_acao)
        colar_imagem = Gio.SimpleAction.new("colar-imagem", None)
        colar_imagem.connect("activate", lambda *_: self._colar_imagem())
        acoes.add_action(colar_imagem)
        excluir_imagem = Gio.SimpleAction.new("excluir-imagem", GLib.VariantType.new("i"))
        excluir_imagem.connect("activate", lambda _a, v: self.excluir_linha(v.get_int32()))
        acoes.add_action(excluir_imagem)
        self.insert_action_group("editor", acoes)
        # Botão direito: monta o menu com o que dá para converter em tarefa ali
        direito = Gtk.GestureClick(button=Gdk.BUTTON_SECONDARY, propagation_phase=Gtk.PropagationPhase.CAPTURE)
        direito.connect("pressed", lambda _g, _n, x, y: self._montar_menu(x, y))
        self.add_controller(direito)
        self._montar_menu(None, None)
        self.buffer.connect("changed", lambda *_: self._agendar())
        Adw.StyleManager.get_default().connect("notify::dark", lambda *_: (self._criar_tags(), self._agendar()))
        teclas = Gtk.EventControllerKey(propagation_phase=Gtk.PropagationPhase.CAPTURE)
        teclas.connect("key-pressed", self._tecla)
        self.add_controller(teclas)
        # Margens que centralizam o texto em telas largas (como uma folha)
        self.add_tick_callback(self._ajustar_margens)

    # ── aparência ───────────────────────────────────────────────

    def _criar_tags(self) -> None:
        criar_tags(self.buffer)

    def _ajustar_margens(self, *_):
        largura = self.get_width()
        if getattr(self, "centralizar", True) and largura != self._largura:
            self._largura = largura
            margem = max(36, (largura - 820) // 2)
            self.set_left_margin(margem)
            self.set_right_margin(margem)
        self.galeria.posicionar()
        return GLib.SOURCE_CONTINUE

    def _agendar(self) -> None:
        if not self._agendado:
            self._agendado = GLib.timeout_add(30, self._realcar)

    def _tag(self, nome, ini, fim) -> None:
        if fim > ini:
            self.buffer.apply_tag_by_name(nome, self.buffer.get_iter_at_offset(ini), self.buffer.get_iter_at_offset(fim))

    def _realcar(self):
        self._agendado = 0
        b = self.buffer
        ini, fim = b.get_bounds()
        b.remove_all_tags(ini, fim)
        texto = b.get_text(ini, fim, True)
        pos = 0
        em_bloco = False
        figuras = []
        linhas = texto.split("\n")
        for i, linha in enumerate(linhas):
            n = len(linha)
            if linha.lstrip().startswith("```"):
                self._tag("bloco", pos, pos + n)
                self._tag("marca", pos, pos + n)
                em_bloco = not em_bloco
            elif em_bloco:
                self._tag("bloco", pos, pos + n)
            elif tabelas.eh_linha(linha):
                self._realcar_tabela(linhas, i, pos)
            else:
                img = imagens.IMAGEM_LINHA.match(linha)
                if img:
                    self._tag("marca", pos, pos + n)
                    figuras.append((i, imagens.resolver(self.pasta, img.group(2))))
                else:
                    self._realcar_linha(linha, pos)
            pos += n + 1
        self.galeria.definir(figuras)
        return GLib.SOURCE_REMOVE

    def _realcar_tabela(self, linhas: list[str], i: int, pos: int) -> None:
        linha = linhas[i]
        self._tag("tabela", pos, pos + len(linha))
        if tabelas.eh_separador(linha):
            self._tag("marca", pos, pos + len(linha))
            return
        self._realcar_linha(linha, pos)
        if i + 1 < len(linhas) and tabelas.eh_separador(linhas[i + 1]):
            self._tag("negrito", pos, pos + len(linha))
        for p in tabelas.pipes(linha):
            self._tag("marca", pos + p, pos + p + 1)

    def _realcar_linha(self, linha: str, pos: int) -> None:
        m = re.match(r"^(#{1,6})\s+", linha)
        if m:
            self._tag(f"h{min(len(m.group(1)), 4)}", pos, pos + len(linha))
            self._tag("marca", pos, pos + m.end())
        elif re.fullmatch(r"\s*([-*_])\1{2,}\s*", linha):
            self._tag("marca", pos, pos + len(linha))
            return
        else:
            m = re.match(r"^(\s*)>\s?", linha)
            if m:
                self._tag("citacao", pos, pos + len(linha))
                self._tag("marca", pos + len(m.group(1)), pos + m.end())
            m = re.match(r"^(\s*)[-*+] \[([ xX])\] ", linha)
            if m:
                self._tag("lista", pos + len(m.group(1)), pos + m.end())
                if m.group(2) in "xX":
                    self._tag("feita", pos + m.end(), pos + len(linha))
            else:
                m = re.match(r"^(\s*)([-*+]|\d+[.)]) ", linha)
                if m:
                    self._tag("lista", pos + len(m.group(1)), pos + m.end())
        regras = [
            (r"`([^`]+)`", "codigo"),
            (r"(\*\*|__)(?=\S)(.+?)(?<=\S)\1", "negrito"),
            (r"(?<![*\w])\*(?=[^\s*])(.+?)(?<=[^\s*])\*(?![*\w])", "italico"),
            (r"(?<![_\w])_(?=[^\s_])(.+?)(?<=[^\s_])_(?![_\w])", "italico"),
            (r"~~(?=\S)(.+?)(?<=\S)~~", "riscado"),
        ]
        for padrao, tag in regras:
            for mm in re.finditer(padrao, linha):
                miolo = mm.lastindex
                a, z = mm.start(miolo), mm.end(miolo)
                self._tag(tag, pos + a, pos + z)
                self._tag("marca", pos + mm.start(), pos + a)
                self._tag("marca", pos + z, pos + mm.end())
        for mm in re.finditer(r"\[([^\]]+)\]\(([^)]+)\)", linha):
            self._tag("link", pos + mm.start(1), pos + mm.end(1))
            self._tag("marca", pos + mm.start(), pos + mm.start(1))
            self._tag("marca", pos + mm.end(1), pos + mm.end())

    # ── texto ───────────────────────────────────────────────────

    def texto(self) -> str:
        ini, fim = self.buffer.get_bounds()
        return self.buffer.get_text(ini, fim, True)

    def definir(self, texto: str) -> None:
        """Troca o texto sem entrar no desfazer (abrir outra nota)."""
        self.buffer.begin_irreversible_action()
        self.buffer.set_text(texto)
        self.buffer.end_irreversible_action()
        self.buffer.place_cursor(self.buffer.get_start_iter())
        self._realcar()

    # ── formatação ──────────────────────────────────────────────

    def envolver(self, antes: str, depois: str) -> None:
        """Envolve a seleção (ou o cursor) com os marcadores; de novo, tira."""
        b = self.buffer
        b.begin_user_action()
        if b.get_has_selection():
            ini, fim = b.get_selection_bounds()
            a, z = ini.get_offset(), fim.get_offset()
            texto = self.texto()
            sel = texto[a:z]
            if sel.startswith(antes) and sel.endswith(depois) and len(sel) >= len(antes) + len(depois):
                miolo = sel[len(antes):len(sel) - len(depois)]
                b.delete(ini, fim)
                b.insert(b.get_iter_at_offset(a), miolo)
                b.select_range(b.get_iter_at_offset(a), b.get_iter_at_offset(a + len(miolo)))
            elif texto[max(0, a - len(antes)):a] == antes and texto[z:z + len(depois)] == depois:
                b.delete(b.get_iter_at_offset(z), b.get_iter_at_offset(z + len(depois)))
                b.delete(b.get_iter_at_offset(a - len(antes)), b.get_iter_at_offset(a))
                b.select_range(b.get_iter_at_offset(a - len(antes)), b.get_iter_at_offset(z - len(antes)))
            else:
                b.insert(b.get_iter_at_offset(z), depois)
                b.insert(b.get_iter_at_offset(a), antes)
                b.select_range(b.get_iter_at_offset(a + len(antes)), b.get_iter_at_offset(z + len(antes)))
        else:
            cursor = b.get_iter_at_mark(b.get_insert())
            a = cursor.get_offset()
            b.insert(cursor, antes + depois)
            b.place_cursor(b.get_iter_at_offset(a + len(antes)))
        b.end_user_action()
        self.grab_focus()

    def link(self) -> None:
        b = self.buffer
        b.begin_user_action()
        if b.get_has_selection():
            ini, fim = b.get_selection_bounds()
            a = ini.get_offset()
            sel = b.get_text(ini, fim, True)
            b.delete(ini, fim)
            novo = f"[{sel}](https://)"
            b.insert(b.get_iter_at_offset(a), novo)
            url = a + len(sel) + 3
            b.select_range(b.get_iter_at_offset(url), b.get_iter_at_offset(url + len("https://")))
        else:
            cursor = b.get_iter_at_mark(b.get_insert())
            a = cursor.get_offset()
            b.insert(cursor, "[](https://)")
            b.place_cursor(b.get_iter_at_offset(a + 1))
        b.end_user_action()
        self.grab_focus()

    def _linhas_da_selecao(self) -> range:
        b = self.buffer
        if b.get_has_selection():
            ini, fim = b.get_selection_bounds()
            ultima = fim.get_line()
            if fim.starts_line() and fim.get_line() > ini.get_line():
                ultima -= 1
            return range(ini.get_line(), ultima + 1)
        linha = b.get_iter_at_mark(b.get_insert()).get_line()
        return range(linha, linha + 1)

    def _texto_linha(self, linha: int) -> str:
        ini = _iter_linha(self.buffer, linha)
        fim = ini.copy()
        if not fim.ends_line():
            fim.forward_to_line_end()
        return self.buffer.get_text(ini, fim, True)

    def prefixar(self, prefixo: str, numerar: bool = False) -> None:
        """Põe o prefixo de bloco (lista, citação…) nas linhas da seleção,
        trocando o que já houver; se todas já têm esse prefixo, tira."""
        b = self.buffer
        linhas = list(self._linhas_da_selecao())
        textos = [self._texto_linha(n) for n in linhas]

        def tem(t):
            m = PREFIXO_BLOCO.match(t)
            if not m:
                return False
            atual = m.group(2)
            return re.fullmatch(r"\d+[.)] ", atual) is not None if numerar else atual == prefixo

        tirar = all(tem(t) for t in textos if t.strip()) and any(t.strip() for t in textos)
        b.begin_user_action()
        for i, (n, t) in enumerate(zip(linhas, textos)):
            if not t.strip() and len(linhas) > 1:
                continue
            m = PREFIXO_BLOCO.match(t)
            recuo = m.group(1) if m else re.match(r"^\s*", t).group(0)
            tamanho_atual = m.end() if m else len(recuo)
            inicio = _iter_linha(b, n)
            fim_prefixo = b.get_iter_at_offset(inicio.get_offset() + tamanho_atual)
            b.delete(inicio, fim_prefixo)
            if not tirar:
                novo = f"{i + 1}. " if numerar else prefixo
                b.insert(_iter_linha(b, n), recuo + novo)
            else:
                b.insert(_iter_linha(b, n), recuo)
        b.end_user_action()
        self.grab_focus()

    def titulo(self, nivel: int | None = None) -> None:
        """Ctrl+1/2/3 põem aquele nível; o botão H troca: nada → # → ## → ### → nada."""
        n = self._linhas_da_selecao()[0]
        t = self._texto_linha(n)
        m = re.match(r"^(#{1,6}) ", t)
        atual = len(m.group(1)) if m else 0
        if nivel is None:
            novo = 0 if atual >= 3 else atual + 1
        else:
            novo = 0 if atual == nivel else nivel
        self.prefixar("#" * novo + " " if novo else "")
        if novo == 0 and atual:
            pass  # prefixar("") já tirou o título

    def alternar_tarefa(self) -> None:
        b = self.buffer
        b.begin_user_action()
        for n in self._linhas_da_selecao():
            t = self._texto_linha(n)
            m = re.match(r"^(\s*[-*+] \[)([ xX])(\] )", t)
            inicio = _iter_linha(b, n)
            if m:
                pos = inicio.get_offset() + len(m.group(1))
                b.delete(b.get_iter_at_offset(pos), b.get_iter_at_offset(pos + 1))
                b.insert(b.get_iter_at_offset(pos), " " if m.group(2) in "xX" else "x")
            else:
                m2 = PREFIXO_BLOCO.match(t)
                recuo = m2.group(1) if m2 else re.match(r"^\s*", t).group(0)
                tamanho = m2.end() if m2 else len(recuo)
                b.delete(inicio, b.get_iter_at_offset(inicio.get_offset() + tamanho))
                b.insert(_iter_linha(b, n), recuo + "- [ ] ")
        b.end_user_action()
        self.grab_focus()

    def divisoria(self) -> None:
        b = self.buffer
        cursor = b.get_iter_at_mark(b.get_insert())
        b.begin_user_action()
        texto = "\n---\n" if cursor.get_line_offset() else "---\n"
        b.insert(cursor, texto)
        b.end_user_action()
        self.grab_focus()

    # ── teclas ──────────────────────────────────────────────────

    def _tecla(self, _controlador, tecla, _codigo, estado) -> bool:
        mods = estado & (Gdk.ModifierType.CONTROL_MASK | Gdk.ModifierType.SHIFT_MASK | Gdk.ModifierType.ALT_MASK)
        na_tabela = tabelas.eh_linha(self._texto_linha(self.buffer.get_iter_at_mark(self.buffer.get_insert()).get_line()))
        if na_tabela and not self.buffer.get_has_selection():
            if tecla in (Gdk.KEY_Return, Gdk.KEY_KP_Enter) and mods == 0:
                return self._tabela_enter()
            if tecla == Gdk.KEY_Tab and mods == 0:
                return self._tabela_tab(+1)
            if tecla == Gdk.KEY_ISO_Left_Tab or (tecla == Gdk.KEY_Tab and mods == Gdk.ModifierType.SHIFT_MASK):
                return self._tabela_tab(-1)
        if tecla in (Gdk.KEY_Return, Gdk.KEY_KP_Enter):
            if mods == Gdk.ModifierType.CONTROL_MASK:
                self.alternar_tarefa()
                return True
            if mods == 0 and not self.buffer.get_has_selection():
                return self._continuar_lista()
        if tecla == Gdk.KEY_Tab and mods == 0:
            return self._recuar(+1)
        if tecla == Gdk.KEY_ISO_Left_Tab or (tecla == Gdk.KEY_Tab and mods == Gdk.ModifierType.SHIFT_MASK):
            return self._recuar(-1)
        return False

    def _continuar_lista(self) -> bool:
        b = self.buffer
        cursor = b.get_iter_at_mark(b.get_insert())
        inicio = cursor.copy()
        inicio.set_line_offset(0)
        antes = b.get_text(inicio, cursor, True)
        m = ITEM_LISTA.match(antes)
        if not m:
            return False
        b.begin_user_action()
        if not antes[m.end():].strip():
            # item vazio: Enter termina a lista
            b.delete(inicio, cursor)
        else:
            marcador = m.group(2)
            if m.group(3):
                marcador = f"{int(m.group(3)) + 1}{m.group(4)} "
            elif marcador.startswith(("- [", "* [", "+ [")):
                marcador = marcador[0] + " [ ] "
            b.insert_at_cursor("\n" + m.group(1) + marcador)
        b.end_user_action()
        self.scroll_mark_onscreen(b.get_insert())
        return True

    def _recuar(self, direcao: int) -> bool:
        """Tab/Shift+Tab em itens de lista mudam o recuo (fora de lista, Tab é Tab)."""
        linhas = list(self._linhas_da_selecao())
        if not all(ITEM_LISTA.match(self._texto_linha(n)) for n in linhas):
            return direcao < 0 and False
        b = self.buffer
        b.begin_user_action()
        for n in linhas:
            inicio = _iter_linha(b, n)
            if direcao > 0:
                b.insert(inicio, "  ")
            else:
                t = self._texto_linha(n)
                tirar = min(2, len(t) - len(t.lstrip(" ")))
                if tirar:
                    b.delete(inicio, b.get_iter_at_offset(inicio.get_offset() + tirar))
        b.end_user_action()
        return True

    # ── tabelas ─────────────────────────────────────────────────

    def _trocar_linhas(self, ini: int, fim: int, novas: list[str]) -> None:
        """Troca as linhas [ini, fim) do buffer (dentro de uma ação de desfazer já aberta)."""
        b = self.buffer
        a = _iter_linha(b, ini)
        z = _iter_linha(b, fim - 1)
        if not z.ends_line():
            z.forward_to_line_end()
        if b.get_text(a, z, True) == "\n".join(novas):
            return
        deslocamento = a.get_offset()
        b.delete(a, z)
        b.insert(b.get_iter_at_offset(deslocamento), "\n".join(novas))

    def _ir_para_celula(self, linha: int, coluna: int, selecionar: bool = False) -> None:
        texto = self._texto_linha(linha)
        a, z = tabelas.inicio_celula(texto, coluna)
        inicio = _iter_linha(self.buffer, linha).get_offset()
        if selecionar and z > a:
            self.buffer.select_range(self.buffer.get_iter_at_offset(inicio + z), self.buffer.get_iter_at_offset(inicio + a))
        else:
            self.buffer.place_cursor(self.buffer.get_iter_at_offset(inicio + z))
        self.scroll_mark_onscreen(self.buffer.get_insert())

    def _tabela_tab(self, direcao: int) -> bool:
        """Tab/Shift+Tab: realinha a tabela e vai para a próxima/anterior célula
        (Tab na última célula cria uma linha nova)."""
        b = self.buffer
        cursor = b.get_iter_at_mark(b.get_insert())
        linhas = self.texto().split("\n")
        n = cursor.get_line()
        ini, fim = tabelas.bloco(linhas, n)
        coluna = tabelas.coluna_em(linhas[n], cursor.get_line_offset())
        novas = tabelas.formatar(linhas[ini:fim])
        colunas = len(tabelas.celulas(novas[0]))
        sep = 1 if len(novas) > 1 and tabelas.eh_separador(novas[1]) else None
        r, c = n - ini, coluna + direcao
        if c >= colunas:
            r, c = r + 1, 0
        elif c < 0:
            r, c = r - 1, colunas - 1
        if r == sep:
            r += 1 if direcao > 0 else -1
        if r < 0:
            r, c = 0, 0
        if r >= len(novas):
            novas = tabelas.formatar(novas + [tabelas.linha_vazia(colunas)])
        b.begin_user_action()
        self._trocar_linhas(ini, fim, novas)
        b.end_user_action()
        self._ir_para_celula(ini + r, c, selecionar=True)
        return True

    def _tabela_enter(self) -> bool:
        """Enter: linha nova embaixo; numa linha vazia, sai da tabela."""
        b = self.buffer
        cursor = b.get_iter_at_mark(b.get_insert())
        linhas = self.texto().split("\n")
        n = cursor.get_line()
        ini, fim = tabelas.bloco(linhas, n)
        bloco = linhas[ini:fim]
        sep = 1 if len(bloco) > 1 and tabelas.eh_separador(bloco[1]) else None
        r = n - ini
        colunas = max(len(tabelas.celulas(l)) for l in bloco)
        b.begin_user_action()
        if r > (sep or 0) and not any(tabelas.celulas(bloco[r])):
            # linha vazia: tira ela e continua o texto embaixo da tabela
            resto = bloco[:r] + bloco[r + 1:]
            # linha em branco entre a tabela e o texto: no Obsidian/GitHub, texto colado
            # embaixo da tabela viraria mais uma linha dela
            self._trocar_linhas(ini, fim, tabelas.formatar(resto) + ["", ""])
            b.end_user_action()
            b.place_cursor(_iter_linha(b, ini + len(resto) + 1))
            return True
        destino = max(r + 1, (sep + 1) if sep is not None else 1)
        novas = tabelas.formatar(bloco[:destino] + [tabelas.linha_vazia(colunas)] + bloco[destino:])
        self._trocar_linhas(ini, fim, novas)
        b.end_user_action()
        self._ir_para_celula(ini + destino, 0)
        return True

    def inserir_tabela(self) -> None:
        """Botão da barra: tabela de 3 colunas, já com o primeiro título selecionado."""
        b = self.buffer
        modelo = tabelas.formatar(["| Coluna 1 | Coluna 2 | Coluna 3 |", "| --- | --- | --- |", tabelas.linha_vazia(3)])
        cursor = b.get_iter_at_mark(b.get_insert())
        linha = cursor.get_line()
        texto_linha = self._texto_linha(linha)
        b.begin_user_action()
        if texto_linha.strip():
            fim = _iter_linha(b, linha)
            fim.forward_to_line_end()
            b.insert(fim, "\n\n" + "\n".join(modelo))
            primeira = linha + 2
        else:
            b.insert(_iter_linha(b, linha), "\n".join(modelo))
            primeira = linha
        b.end_user_action()
        self._ir_para_celula(primeira, 0, selecionar=True)
        self.grab_focus()

    # ── imagens ─────────────────────────────────────────────────

    def _colar(self, _view) -> None:
        """Ctrl+V com uma imagem (print, "copiar imagem", arquivo de imagem): vira anexo."""
        if self.pasta is None or imagens.tipo_na_area(self.get_clipboard()) is None:
            return  # texto: o colar normal do GTK
        self.stop_emission_by_name("paste-clipboard")
        self._colar_imagem()

    def _colar_imagem(self) -> None:
        if self.pasta is None:
            return
        marca = self.buffer.create_mark(None, self.buffer.get_iter_at_mark(self.buffer.get_insert()), False)

        def pronto(caminhos):
            b = self.buffer
            if marca.get_deleted():
                return
            if not caminhos:
                # não era imagem (ex.: arquivos de outro tipo): cola o texto como sempre
                if imagens.tipo_na_area(self.get_clipboard()) == "arquivos":
                    self.get_clipboard().read_text_async(None, lambda c, r: self._colar_texto(c.read_text_finish(r), marca))
                else:
                    b.delete_mark(marca)
                return
            onde = b.get_iter_at_mark(marca)
            b.delete_mark(marca)
            texto = "\n".join(f"![]({c})" for c in caminhos)
            if onde.get_line_offset() > 0:
                texto = "\n" + texto
            # o cursor vai para a linha de baixo: o que for digitado depois não gruda na imagem
            texto += "\n"
            b.begin_user_action()
            b.insert(onde, texto)
            b.end_user_action()
            self.scroll_mark_onscreen(b.get_insert())
        imagens.ler_area(self.get_clipboard(), self.pasta, pronto)

    def excluir_linha(self, linha: int) -> None:
        """Tira a linha da imagem da nota (Ctrl+Z traz de volta). O arquivo fica em anexos/."""
        b = self.buffer
        if not (0 <= linha < b.get_line_count()):
            return
        ini = b.get_iter_at_line(linha)
        ini = ini[1] if isinstance(ini, tuple) else ini
        fim = ini.copy()
        if not fim.forward_line():          # última linha: leva a quebra de antes
            fim = b.get_end_iter()
            if linha > 0:
                ini.backward_char()
        b.begin_user_action()
        b.delete(ini, fim)
        b.end_user_action()
        b.place_cursor(b.get_iter_at_offset(ini.get_offset()))

    def _colar_texto(self, texto, marca) -> None:
        b = self.buffer
        if not marca.get_deleted():
            onde = b.get_iter_at_mark(marca)
            b.delete_mark(marca)
            if texto:
                b.begin_user_action()
                b.insert(onde, texto)
                b.end_user_action()

    # ── menu de contexto: converter em tarefa ───────────────────

    def _montar_menu(self, x, y) -> None:
        b = self.buffer
        linha = None
        if x is not None:
            bx, by = self.window_to_buffer_coords(Gtk.TextWindowType.WIDGET, int(x), int(y))
            ok, it = self.get_iter_at_location(bx, by)
            if ok:
                linha = it.get_line()
                clicado = it.get_offset()
            else:
                linha, clicado = self.get_line_at_y(by)[0].get_line(), None
        else:
            clicado = None
        selecao = None
        if b.get_has_selection():
            a, z = b.get_selection_bounds()
            # clique fora da seleção vale como clique na linha, não na seleção
            if clicado is None or a.get_offset() <= clicado <= z.get_offset():
                selecao = (a.get_offset(), z.get_offset())
        if linha is None:
            linha = b.get_iter_at_mark(b.get_insert()).get_line()
        self._opcoes = converter.opcoes(self.texto(), selecao, linha) if self.ao_converter else []
        menu = Gio.Menu()
        secao = Gio.Menu()
        for i, op in enumerate(self._opcoes):
            item = Gio.MenuItem.new(op["rotulo"], None)
            item.set_action_and_target_value("editor.converter", GLib.Variant.new_int32(i))
            secao.append_item(item)
        if secao.get_n_items():
            menu.append_section(None, secao)
        linha_texto = self.texto().split("\n")[linha] if linha is not None else ""
        if imagens.IMAGEM_LINHA.match(linha_texto):
            excluir = Gio.Menu()
            item = Gio.MenuItem.new("Excluir imagem", None)
            item.set_action_and_target_value("editor.excluir-imagem", GLib.Variant.new_int32(linha))
            excluir.append_item(item)
            menu.append_section(None, excluir)
        if self.pasta is not None and imagens.tipo_na_area(self.get_clipboard()) is not None:
            colar = Gio.Menu()
            colar.append("Colar imagem", "editor.colar-imagem")
            menu.append_section(None, colar)
        self.set_extra_menu(menu)

    def _converter(self, indice: int) -> None:
        if not (0 <= indice < len(self._opcoes)) or self.ao_converter is None:
            return
        op = self._opcoes[indice]
        a, z = op["trecho"]
        b = self.buffer
        removido = b.get_text(b.get_iter_at_offset(a), b.get_iter_at_offset(z), True)
        b.begin_user_action()
        b.delete(b.get_iter_at_offset(a), b.get_iter_at_offset(z))
        b.end_user_action()
        self.ao_converter(op["tarefas"], removido, a)


# ── modo de leitura ─────────────────────────────────────────────

INLINE = re.compile(
    r"`(?P<codigo>[^`]+)`"
    r"|(?P<m>\*\*|__)(?=\S)(?P<negrito>.+?)(?<=\S)(?P=m)"
    r"|(?<![*\w])\*(?=[^\s*])(?P<italico>.+?)(?<=[^\s*])\*(?![*\w])"
    r"|(?<![_\w])_(?=[^\s_])(?P<italico2>.+?)(?<=[^\s_])_(?![_\w])"
    r"|~~(?=\S)(?P<riscado>.+?)(?<=\S)~~"
    r"|\[(?P<texto>[^\]]+)\]\((?P<url>[^)\s]+)\)"
)


def _inline(texto: str, inicio: int, tags: list, links: list) -> str:
    """Tira os marcadores de ênfase/código/link e devolve o texto, anotando onde cada estilo vai."""
    saida = []
    pos = 0
    tamanho = 0
    for m in INLINE.finditer(texto):
        antes = texto[pos:m.start()]
        saida.append(antes)
        tamanho += len(antes)
        a = inicio + tamanho
        if m.group("codigo") is not None:
            miolo = m.group("codigo")
            tags.append(("codigo", a, a + len(miolo)))
        elif m.group("texto") is not None:
            miolo = _inline(m.group("texto"), a, tags, links)
            tags.append(("link", a, a + len(miolo)))
            links.append((a, a + len(miolo), m.group("url")))
        else:
            nome = "negrito" if m.group("negrito") is not None else "riscado" if m.group("riscado") is not None else "italico"
            bruto = m.group("negrito") or m.group("italico") or m.group("italico2") or m.group("riscado")
            miolo = _inline(bruto, a, tags, links)
            tags.append((nome, a, a + len(miolo)))
        saida.append(miolo)
        tamanho += len(miolo)
        pos = m.end()
    saida.append(texto[pos:])
    return "".join(saida)


def renderizar(md: str):
    """Markdown → (texto para mostrar, [(estilo, início, fim)], [(início, fim, url)], blocos).

    blocos = [("imagem", nº da linha, alvo) | ("tabela", posição, linhas do Markdown)]:
    as imagens e tabelas ocupam uma linha vazia, preenchida depois pelo Leitor."""
    linhas_saida: list[str] = []
    tags: list = []
    links: list = []
    blocos: list = []
    pos = 0
    em_codigo = False
    md_linhas = md.split("\n")
    i = 0
    while i < len(md_linhas):
        linha = md_linhas[i]
        i += 1
        if linha.lstrip().startswith("```"):
            em_codigo = not em_codigo
            continue
        if not em_codigo and tabelas.comeca_tabela(md_linhas, i - 1):
            fim = i - 1
            while fim < len(md_linhas) and tabelas.eh_linha(md_linhas[fim]):
                fim += 1
            blocos.append(("tabela", pos, md_linhas[i - 1:fim]))
            i = fim
            linhas_saida.append("")
            pos += 1
            continue
        img = None if em_codigo else imagens.IMAGEM_LINHA.match(linha)
        if img:
            # um espaço, não vazia: a tag que reserva a altura da figura precisa de 1 caractere
            blocos.append(("imagem", len(linhas_saida), img.group(2)))
            linhas_saida.append(" ")
            pos += 2
            continue
        estilos = []
        if em_codigo:
            texto = linha
            estilos.append("bloco")
        elif re.fullmatch(r"\s*([-*_])\1{2,}\s*", linha):
            texto = "─" * 36
            estilos.append("marca")
        else:
            m = re.match(r"^(#{1,6})\s+(.*)", linha)
            q = re.match(r"^(\s*)>\s?(.*)", linha)
            c = re.match(r"^(\s*)[-*+] \[([ xX])\] (.*)", linha)
            l = re.match(r"^(\s*)([-*+]|\d+[.)]) (.*)", linha)
            prefixo, resto, extra = "", linha, []
            if m:
                resto = m.group(2)
                estilos.append(f"h{min(len(m.group(1)), 4)}")
            elif q:
                prefixo, resto = "▎ ", q.group(2)
                estilos.append("citacao")
                extra.append(("marca", 0, 1))
            elif c:
                feita = c.group(2) in "xX"
                prefixo, resto = c.group(1) + ("☑  " if feita else "☐  "), c.group(3)
                extra.append(("marcador", len(c.group(1)), len(prefixo)))
                if feita:
                    estilos.append("feita")
            elif l:
                marcador = "•" if l.group(2) in "-*+" else l.group(2)
                prefixo, resto = l.group(1) + marcador + "  ", l.group(3)
                extra.append(("marcador", len(l.group(1)), len(prefixo)))
            texto = prefixo + _inline(resto, pos + len(prefixo), tags, links)
            for nome, a, z in extra:
                tags.append((nome, pos + a, pos + z))
        for nome in estilos:
            tags.append((nome, pos, pos + len(texto)))
        linhas_saida.append(texto)
        pos += len(texto) + 1
    return "\n".join(linhas_saida), tags, links, blocos


class Leitor(Gtk.TextView):
    """A nota como fica formatada (só leitura); clicar num link abre no navegador."""

    def __init__(self) -> None:
        super().__init__(editable=False, cursor_visible=False, wrap_mode=Gtk.WrapMode.WORD_CHAR,
                         top_margin=6, bottom_margin=160, left_margin=36, right_margin=36,
                         pixels_below_lines=4, pixels_inside_wrap=2, vexpand=True, hexpand=True)
        self.add_css_class("editor")
        self.buffer = self.get_buffer()
        criar_tags(self.buffer)
        self.links: list = []
        self._largura = 0
        self.centralizar = True
        self.pasta: Path | None = None
        self.galeria = imagens.Galeria(self)
        self.add_tick_callback(Editor._ajustar_margens.__get__(self))
        clique = Gtk.GestureClick()
        clique.connect("released", self._clicou)
        self.add_controller(clique)
        movimento = Gtk.EventControllerMotion()
        movimento.connect("motion", self._mexeu)
        self.add_controller(movimento)

    def mostrar(self, md: str) -> None:
        texto, tags, links, blocos = renderizar(md)
        self.buffer.set_text(texto)
        for nome, a, z in tags:
            if z > a:
                self.buffer.apply_tag_by_name(nome, self.buffer.get_iter_at_offset(a), self.buffer.get_iter_at_offset(z))
        # Tabelas: um widget de verdade num ponto de ancoragem (de trás para a frente,
        # porque cada âncora ocupa 1 caractere e empurra o que vem depois)
        ancoras = sorted((pos for tipo, pos, _ in blocos if tipo == "tabela"))
        for tipo, pos, linhas in sorted((b for b in blocos if b[0] == "tabela"), key=lambda b: -b[1]):
            ancora = self.buffer.create_child_anchor(self.buffer.get_iter_at_offset(pos))
            self.add_child_at_anchor(tabelas.widget_tabela(linhas), ancora)
        self.links = [(a + sum(p <= a for p in ancoras), z + sum(p <= a for p in ancoras), url) for a, z, url in links]
        self.galeria.definir([(linha, imagens.resolver(self.pasta, alvo)) for tipo, linha, alvo in blocos if tipo == "imagem"])

    def _link_em(self, x, y):
        bx, by = self.window_to_buffer_coords(Gtk.TextWindowType.WIDGET, int(x), int(y))
        ok, it = self.get_iter_at_location(bx, by)
        if not ok:
            return None
        pos = it.get_offset()
        return next((url for a, z, url in self.links if a <= pos < z), None)

    def _clicou(self, _g, _n, x, y) -> None:
        url = self._link_em(x, y)
        if url:
            Gtk.UriLauncher.new(url if "://" in url else "https://" + url).launch(self.get_root(), None, None)

    def _mexeu(self, _c, x, y) -> None:
        self.set_cursor_from_name("pointer" if self._link_em(x, y) else "text")
