"""Peças compartilhadas pelas páginas: estilo, bolinhas de cor e datas em português."""

from __future__ import annotations

import datetime as dt
import time

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gtk  # noqa: E402

from armazem import CORES  # noqa: E402

MESES = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"]
SEMANA = ["segunda", "terça", "quarta", "quinta", "sexta", "sábado", "domingo"]  # weekday() do Python
SEMANA_CURTA = ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"]
MESES_LONGOS = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro",
                "outubro", "novembro", "dezembro"]

# Iguais ao tema.luau
PRIORIDADES = {1: ("Urgente", "P1", "#f0606a"), 2: ("Alta", "P2", "#f59e4b"), 3: ("Média", "P3", "#5aa6ff"), 4: ("Sem prioridade", "P4", None)}
COR_PRAZO = {"atrasada": "#f0606a", "hoje": "#4fcf8f", "amanha": "#f59e4b", "semana": "#b18cff", "futura": None}

CSS = """
.linha-pdf > button { min-height: 30px; padding: 0 12px; border-radius: 6px; font-weight: normal; }
.linha-pdf > button.opcoes { min-width: 30px; padding: 0; opacity: 0.7; }
.linha-pdf > button.opcoes:hover { opacity: 1; }
.bolinha { min-width: 20px; min-height: 20px; padding: 0; border-radius: 4px; border: none; box-shadow: none; }
.bolinha.pequena { min-width: 14px; min-height: 14px; }
.bolinha.ativa { box-shadow: 0 0 0 2px @window_bg_color, 0 0 0 4px alpha(currentColor, 0.85); }
.cor-nenhuma { background: alpha(currentColor, 0.08); border: 1px dashed alpha(currentColor, 0.35); }
.barra-cor { min-width: 3px; border-radius: 1px; }
.nota-titulo { font-weight: 700; }
.nota-sub { font-size: 0.86em; opacity: 0.62; }
.nota-tempo { font-size: 0.78em; opacity: 0.5; }
.titulo-nota { font-size: 1.75em; font-weight: 800; background: none; border: none; box-shadow: none; outline: none; padding: 0; min-height: 0; }
.titulo-tarefa { font-size: 1.4em; font-weight: 750; background: none; border: none; box-shadow: none; outline: none; padding: 0; min-height: 0; }
.ferramentas { padding: 3px 6px; border-radius: 5px; background: alpha(currentColor, 0.05); }
.ferramentas button { min-width: 32px; min-height: 30px; padding: 0 6px; }
.ferramentas .sep { min-width: 1px; margin: 6px 4px; background: alpha(currentColor, 0.18); }
.editor, .editor text { background: transparent; font-size: 1.06em; }
.descricao, .descricao text { background: transparent; font-size: 1em; }
.status { font-size: 0.82em; opacity: 0.6; padding: 5px 14px; }
.rotulo-cor { font-size: 0.86em; font-weight: 700; }
.filtro-todas { min-height: 22px; padding: 0 10px; border-radius: 4px; font-size: 0.86em; font-weight: 600; }
.lateral { background: alpha(currentColor, 0.025); }
.secao { font-size: 0.74em; font-weight: 800; letter-spacing: 0.06em; opacity: 0.55; margin: 10px 4px 2px 4px; }
.chip { font-size: 0.8em; font-weight: 600; padding: 1px 8px; border-radius: 3px; background: alpha(currentColor, 0.08); }
.chip-forte { font-size: 0.74em; font-weight: 800; padding: 1px 7px; border-radius: 3px; }
.meta { font-size: 0.8em; opacity: 0.65; }
.tarefa-feita { opacity: 0.5; }
.checkbox-tarefa { min-width: 18px; min-height: 18px; padding: 0; border-radius: 4px; border: 2px solid alpha(currentColor, 0.45); background: none; box-shadow: none; }
.checkbox-tarefa.feita { background: alpha(currentColor, 0.75); }
.captura { font-size: 1.02em; }
.cartao { padding: 10px 12px; border-radius: 6px; background: alpha(currentColor, 0.04); }
.vazio-pagina { opacity: 0.6; }
.numero { font-feature-settings: "tnum"; }
.celula { padding: 6px 8px; }
.celula-cabecalho { font-size: 0.8em; font-weight: 800; opacity: 0.7; padding: 6px 8px; }
.celula-compacta { padding: 4px 3px; min-width: 0; }
button.celula-compacta { padding: 2px 4px; min-height: 0; }
.total { font-weight: 800; }
.barra-progresso trough, .barra-progresso progress { min-height: 5px; border-radius: 1px; }
.alca { background: transparent; transition: background 150ms; }
.alca:hover { background: alpha(currentColor, 0.07); }
.alca-pino { min-height: 44px; margin: 0 2px; border-radius: 1px; background: alpha(currentColor, 0.2); transition: background 150ms; }
.alca:hover .alca-pino { background: alpha(currentColor, 0.55); }
/* Camada presa à borda: sem sombra de janela */
window.lateral-camada, window.csd.lateral-camada { border-radius: 8px; border: 1px solid alpha(currentColor, 0.1); box-shadow: none; margin: 0; }
/* ── Identidade mais reta (sobre o libadwaita, que usa 9–18 px e pílulas) ── */
:root { --window-radius: 8px; }
button, menubutton > button, splitbutton, splitbutton > button, splitbutton > menubutton > button, dropdown > button,
button.pill, menubutton.pill > button, button.circular, menubutton.circular > button, button.sidebar-button,
menubutton.suggested-action, menubutton.opaque, menubutton.suggested-action.circular, menubutton.opaque.circular,
entry, spinbutton, row.spin, toggle-group, checkbutton, checkbutton.grouped, tooltip,
.navigation-sidebar > row, .navigation-sidebar > child, popover.menu modelbutton, popover.menu list > row,
flowbox > flowboxchild, gridview > child, calendar > grid > label.day-number, tabbar tab, viewswitcher button,
windowcontrols > button > image, toast { border-radius: 4px; }
toggle-group > toggle, toggle-group.round toggle { border-radius: 3px; }
list.boxed-list, list.content, list.boxed-list-separate > row, .card, frame, menubutton.card > button,
dialog.alert .response-area > button, popover > contents, .toolbar.osd { border-radius: 6px; }
floating-sheet > sheet, dialog-host > dialog.alert sheet, window.messagedialog.csd:not(.solid-csd) { border-radius: 8px; }
check, shortcut > .keycap, shortcut-label .keycap { border-radius: 3px; }
switch { border-radius: 4px; }
switch > slider { border-radius: 2px; }
progressbar > trough, progressbar > trough > progress, scale > trough, scale > trough > fill, scale > trough > highlight,
levelbar trough > block, scrollbar > range > trough, scrollbar > range > trough > slider { border-radius: 2px; }
scale > trough > slider { border-radius: 3px; }
.view:selected, textview > text:selected { border-radius: 2px; }

.titulo-lateral { font-size: 1.6em; font-weight: 800; }
.sub-lateral { font-size: 0.84em; opacity: 0.6; }
.cabecalho-lateral viewswitcher { margin-top: 2px; }
.chip-filtro { min-height: 28px; padding: 0 10px; border-radius: 4px; font-size: 0.88em; font-weight: 600;
               background: alpha(currentColor, 0.07); box-shadow: none; }
.chip-filtro:hover { background: alpha(currentColor, 0.13); }
.chip-filtro:checked { background: @accent_bg_color; color: @accent_fg_color; }
.chip-filtro:checked:hover { background: mix(@accent_bg_color, currentColor, 0.1); }
.barra-detalhe { padding: 6px 8px 0 4px; }
.dia-separador { margin: 0 6px; padding: 12px 6px 4px 6px; border-top: 1px solid alpha(currentColor, 0.08); }
.dia-separador.primeiro { border-top: none; padding-top: 4px; }
.dia-nome { font-size: 0.76em; font-weight: 800; letter-spacing: 0.05em; opacity: 0.62; }
.pasta-migalha { padding: 0 6px; min-height: 24px; margin: 0 0 -6px -6px; font-size: 0.86em; font-weight: 600; opacity: 0.75; }
.pasta-migalha:hover { opacity: 1; }
.contagem { font-size: 0.8em; opacity: 0.5; }
row.alvo-soltar, .chip-filtro.alvo-soltar { background: alpha(@accent_bg_color, 0.25); box-shadow: inset 0 0 0 1px alpha(@accent_bg_color, 0.7); }
row.soltar-antes { box-shadow: inset 0 2px 0 @accent_bg_color; }
row.soltar-depois { box-shadow: inset 0 -2px 0 @accent_bg_color; }
"""
for _id, _nome, _hex in CORES:
    CSS += f".cor-{_id} {{ background: {_hex}; }}\n.texto-{_id} {{ color: {_hex}; }}\n"
    CSS += (f"row.fundo-{_id} {{ background: alpha({_hex}, 0.10); }}\nrow.fundo-{_id}:hover {{ background: alpha({_hex}, 0.16); }}\n"
            f"row.fundo-{_id}:selected {{ background: alpha({_hex}, 0.24); }}\n")
for _n, (_nome, _curto, _hex) in PRIORIDADES.items():
    if _hex:
        CSS += f".prio-{_n} {{ color: {_hex}; }}\n.checkbox-tarefa.prio-{_n} {{ border-color: {_hex}; }}\n.checkbox-tarefa.feita.prio-{_n} {{ background: {_hex}; }}\n"
for _tipo, _hex in COR_PRAZO.items():
    if _hex:
        CSS += f".prazo-{_tipo} {{ color: {_hex}; }}\n"


def hoje() -> str:
    return dt.date.today().isoformat()


def data(iso: str) -> dt.date:
    return dt.date.fromisoformat(iso)


def data_extenso(d: dt.date | None = None) -> str:
    """"terça-feira, 28 de outubro"."""
    d = d or dt.date.today()
    dia = SEMANA[d.weekday()] + ("-feira" if d.weekday() < 5 else "")
    return f"{dia}, {d.day} de {MESES_LONGOS[d.month - 1]}"


def relativo(t: int) -> str:
    """"agora", "há 5 min", "há 3 h", "ontem", "há 4 dias", "3 nov"."""
    agora = time.time()
    s = agora - t
    if s < 60:
        return "agora"
    if s < 3600:
        return f"há {int(s // 60)} min"
    quando = dt.date.fromtimestamp(t)
    dias = (dt.date.today() - quando).days
    if dias == 0:
        return f"há {int(s // 3600)} h"
    if dias == 1:
        return "ontem"
    if dias < 7:
        return f"há {dias} dias"
    texto = f"{quando.day} {MESES[quando.month - 1]}"
    return texto if quando.year == dt.date.today().year else f"{texto} {quando.year}"


def tipo_prazo(d: str | None, hora: str | None = None) -> str | None:
    if not d:
        return None
    dias = (data(d) - dt.date.today()).days
    if dias < 0:
        return "atrasada"
    if dias == 0:
        if hora and time.strftime("%H:%M") > hora:
            return "atrasada"
        return "hoje"
    if dias == 1:
        return "amanha"
    return "semana" if dias < 7 else "futura"


def rotulo_data(d: str | None, hora: str | None = None) -> str:
    """"Hoje", "Amanhã", "Ontem", "Sexta", "3 nov", "3 nov 2027" (+ " · 15:00")."""
    if not d:
        return ""
    alvo = data(d)
    dias = (alvo - dt.date.today()).days
    if dias == 0:
        texto = "Hoje"
    elif dias == 1:
        texto = "Amanhã"
    elif dias == -1:
        texto = "Ontem"
    elif 1 < dias < 7:
        texto = SEMANA[alvo.weekday()].capitalize()
    else:
        texto = f"{alvo.day} {MESES[alvo.month - 1]}" + ("" if alvo.year == dt.date.today().year else f" {alvo.year}")
    return f"{texto} · {hora}" if hora else texto


def cabecalho_data(d: str) -> str:
    alvo = data(d)
    base = f"{SEMANA_CURTA[alvo.weekday()]} {alvo.day} {MESES[alvo.month - 1]}"
    dias = (alvo - dt.date.today()).days
    if dias == 0:
        return f"Hoje · {base}"
    if dias == 1:
        return f"Amanhã · {base}"
    return f"{SEMANA[alvo.weekday()].capitalize()} · {alvo.day} {MESES[alvo.month - 1]}"


def bolinha(cor: str | None, ativa: bool, ao_clicar, pequena: bool = False, dica: str | None = None) -> Gtk.Button:
    b = Gtk.Button(tooltip_text=dica, valign=Gtk.Align.CENTER)
    b.add_css_class("bolinha")
    b.add_css_class(f"cor-{cor}" if cor else "cor-nenhuma")
    if pequena:
        b.add_css_class("pequena")
    if ativa:
        b.add_css_class("ativa")
    b.connect("clicked", lambda *_: ao_clicar(cor))
    return b


def esvaziar(caixa: Gtk.Widget) -> None:
    filho = caixa.get_first_child()
    while filho:
        proximo = filho.get_next_sibling()
        caixa.remove(filho)
        filho = proximo


def rotulo(texto: str, *classes: str, **props) -> Gtk.Label:
    r = Gtk.Label(label=texto, xalign=props.pop("xalign", 0), **props)
    for c in classes:
        r.add_css_class(c)
    return r


class Dividido(Gtk.Box):
    """Lista | conteúdo. Na janela: lado a lado, com divisória de arrastar. Na
    lateral (compacto): uma tela de cada vez — a lista e, ao abrir um item, o
    conteúdo, com voltar."""

    def __init__(self, inicio: Gtk.Widget, fim: Gtk.Widget, compacto: bool, titulo_inicio: str, titulo_fim: str) -> None:
        super().__init__(hexpand=True, vexpand=True)
        self.compacto = compacto
        if compacto:
            self.nav = Adw.NavigationView(hexpand=True, vexpand=True)
            self.pag_inicio = Adw.NavigationPage(title=titulo_inicio, tag="inicio", child=inicio)
            self.pag_fim = Adw.NavigationPage(title=titulo_fim, tag="fim", child=fim)
            self.nav.add(self.pag_inicio)
            self.append(self.nav)
        else:
            self.paned = Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL, wide_handle=True, hexpand=True,
                                   resize_start_child=False, shrink_start_child=False, shrink_end_child=False)
            self.paned.set_start_child(inicio)
            self.paned.set_end_child(fim)
            self.append(self.paned)

    def mostrar_fim(self) -> None:
        if self.compacto and self.nav.get_visible_page() is not self.pag_fim:
            self.nav.push(self.pag_fim)

    def voltar(self) -> bool:
        if self.no_fim():
            self.nav.pop()
            return True
        return False

    def no_fim(self) -> bool:
        """Na lateral, se está mostrando o item (e não a lista)."""
        return self.compacto and self.nav.get_visible_page() is self.pag_fim

    def conectar(self, funcao) -> None:
        """funcao() a cada troca entre a lista e o item (só na lateral)."""
        if self.compacto:
            self.nav.connect("notify::visible-page", lambda *_: funcao())

    def get_position(self) -> int:
        return 0 if self.compacto else self.paned.get_position()

    def set_position(self, valor: int) -> None:
        if not self.compacto:
            self.paned.set_position(valor)


class Chips(Adw.WrapBox):
    """Filtros em pílulas, um ativo por vez; quebram linha quando não cabem."""

    def __init__(self, itens, ativo: str, ao_trocar, **props) -> None:
        super().__init__(child_spacing=6, line_spacing=6, **props)
        self.botoes: dict[str, Gtk.ToggleButton] = {}
        self._mudando = False
        grupo = None
        for id_, texto, icone in itens:
            b = Gtk.ToggleButton(active=id_ == ativo, group=grupo, tooltip_text=texto)
            caixa = Gtk.Box(spacing=6)
            if icone:
                caixa.append(Gtk.Image(icon_name=icone, pixel_size=14))
            caixa.append(Gtk.Label(label=texto))
            b.set_child(caixa)
            b.add_css_class("chip-filtro")
            b.connect("toggled", lambda b, i=id_: b.get_active() and not self._mudando and ao_trocar(i))
            grupo = grupo or b
            self.append(b)
            self.botoes[id_] = b

    def ativar(self, id_: str) -> None:
        if id_ in self.botoes:
            self._mudando = True
            self.botoes[id_].set_active(True)
            self._mudando = False


def barra_detalhe(janela, texto_voltar: str, ao_voltar) -> Gtk.Box:
    """Topo do item aberto na lateral: ‹ voltar · · · [extras] abrir na janela, esconder.
    Os botões da própria tela entram em barra.extras."""
    barra = Gtk.Box(spacing=2)
    barra.add_css_class("barra-detalhe")
    voltar = Gtk.Button(tooltip_text="Voltar para a lista (Esc)")
    voltar.set_child(Adw.ButtonContent(icon_name="go-previous-symbolic", label=texto_voltar))
    voltar.add_css_class("flat")
    voltar.connect("clicked", lambda *_: ao_voltar())
    barra.append(voltar)
    barra.append(Gtk.Box(hexpand=True))
    barra.extras = Gtk.Box(spacing=2)
    barra.append(barra.extras)
    for icone, dica, funcao in (("view-fullscreen-symbolic", "Abrir na janela grande", janela.abrir_na_janela),
                                ("window-close-symbolic", "Esconder a lateral (Super+N)", janela.esconder)):
        b = Gtk.Button(icon_name=icone, tooltip_text=dica)
        b.add_css_class("flat")
        b.connect("clicked", lambda _b, f=funcao: f())
        barra.append(b)
    return barra


def nome_dia(dia: str) -> str:
    """Rótulo do separador: "Fixadas", "Hoje", "Ontem", "Segunda", "22 out", "3 nov 2025"."""
    if dia == "fixadas":
        return "Fixadas"
    alvo = data(dia)
    dias = (dt.date.today() - alvo).days
    if dias == 0:
        return "Hoje"
    if dias == 1:
        return "Ontem"
    if 1 < dias < 7:
        return SEMANA[alvo.weekday()].capitalize()
    texto = f"{alvo.day} {MESES[alvo.month - 1]}"
    return texto if alvo.year == dt.date.today().year else f"{texto} {alvo.year}"


def separar_por_dia(lista: Gtk.ListBox) -> None:
    """Separador antes da primeira linha de cada dia. Cada linha diz o seu em
    linha.dia ("AAAA-MM-DD" ou "fixadas"; None = sem separador) e a lista traz
    lista.contagem_dia = {dia: n}."""
    def cabecalho(linha, antes):
        dia = getattr(linha, "dia", None)
        if not dia or (antes is not None and getattr(antes, "dia", None) == dia):
            linha.set_header(None)
            return
        caixa = Gtk.Box(spacing=8)
        caixa.add_css_class("dia-separador")
        if antes is None:
            caixa.add_css_class("primeiro")
        caixa.append(rotulo(nome_dia(dia).upper(), "dia-nome", hexpand=True))
        n = getattr(lista, "contagem_dia", {}).get(dia, 0)
        if n:
            caixa.append(rotulo(str(n), "contagem"))
        linha.set_header(caixa)
    lista.set_header_func(cabecalho)


def dia_de(t: int) -> str:
    return dt.date.fromtimestamp(t).isoformat()
