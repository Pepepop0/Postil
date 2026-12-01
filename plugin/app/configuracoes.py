"""Configurações (janela grande, Ctrl+,): as mesmas do plugin, no mesmo config.json
(o plugin relê sozinho). Exibição das listas vai nas preferências do .notas.json,
como no plugin. A chave do Jira vai para o chaveiro do sistema, nunca para arquivo."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gio, GLib, Gtk  # noqa: E402

from armazem import CORES, ORDENS, gravar_config, ler_config  # noqa: E402

SERVICO_CHAVE = "noctalia-jira"


def tem_chave() -> bool:
    try:
        r = subprocess.run(["secret-tool", "lookup", "service", SERVICO_CHAVE], capture_output=True, text=True, timeout=5)
        return r.returncode == 0 and bool(r.stdout.strip())
    except (OSError, subprocess.SubprocessError):
        return False


def guardar_chave(valor: str) -> bool:
    try:
        r = subprocess.run(["secret-tool", "store", "--label=Jira (Noctalia)", "service", SERVICO_CHAVE],
                           input=valor, capture_output=True, text=True, timeout=10)
        return r.returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False


class Configuracoes(Adw.PreferencesDialog):
    def __init__(self, app) -> None:
        super().__init__(title="Configurações", search_enabled=True)
        self.app = app
        self.armazem = app.janela().armazem
        self.cfg = ler_config()
        self.jira_mudou = False
        self.chave_nova = False
        self.add(self._pagina_notas())
        self.add(self._pagina_cores())
        self.add(self._pagina_tarefas())
        self.add(self._pagina_jira())
        self.connect("closed", lambda *_: self.jira_mudou and self.app.jira_mudou(self.chave_nova))

    # ── peças ───────────────────────────────────────────────────

    def _gravar(self, chave: str, valor) -> None:
        self.cfg = gravar_config(**{chave: valor})

    def _troca(self, titulo: str, chave: str, padrao: bool, subtitulo: str = "", depois=None) -> Adw.SwitchRow:
        valor = self.cfg.get(chave)
        linha = Adw.SwitchRow(title=titulo, subtitle=subtitulo, active=padrao if valor is None else valor is True)
        linha.connect("notify::active", lambda r, _p: (self._gravar(chave, r.get_active()), depois and depois(r.get_active())))
        return linha

    def _numero(self, titulo: str, chave: str, padrao: float, minimo: float, maximo: float, passo: float = 1,
                subtitulo: str = "", casas: int = 0, depois=None) -> Adw.SpinRow:
        linha = Adw.SpinRow.new_with_range(minimo, maximo, passo)
        linha.set_title(titulo)
        linha.set_subtitle(subtitulo)
        linha.set_digits(casas)
        try:
            linha.set_value(float(self.cfg.get(chave, padrao)))
        except (TypeError, ValueError):
            linha.set_value(padrao)

        def mudou(r, _p):
            v = r.get_value()
            self._gravar(chave, v if casas else int(v))
            if depois:
                depois()
        linha.connect("notify::value", mudou)
        return linha

    def _escolha(self, titulo: str, opcoes: list[tuple[str, str]], atual: str, ao_mudar, subtitulo: str = "") -> Adw.ComboRow:
        linha = Adw.ComboRow(title=titulo, subtitle=subtitulo, model=Gtk.StringList.new([n for _v, n in opcoes]))
        valores = [v for v, _n in opcoes]
        linha.set_selected(valores.index(atual) if atual in valores else 0)
        linha.connect("notify::selected", lambda r, _p: ao_mudar(valores[r.get_selected()]))
        return linha

    def _texto(self, titulo: str, chave: str, depois=None) -> Adw.EntryRow:
        """Salva no Enter ou no ✓ (não a cada letra)."""
        linha = Adw.EntryRow(title=titulo, text=str(self.cfg.get(chave) or ""), show_apply_button=True)
        linha.connect("apply", lambda r: (self._gravar(chave, r.get_text().strip()), depois and depois()))
        return linha

    def _janelas(self, funcao) -> None:
        for j in self.app.janelas():
            funcao(j)

    # ── Notas ───────────────────────────────────────────────────

    def _pagina_notas(self) -> Adw.PreferencesPage:
        pagina = Adw.PreferencesPage(title="Notas", icon_name="document-edit-symbolic")

        pasta = Adw.PreferencesGroup(title="Pasta das notas", description="Notas (.md), tarefas e notas antigas ficam aqui.")
        self.linha_pasta = Adw.ActionRow(title="Pasta", subtitle=str(self.armazem.dir).replace(str(Path.home()), "~"))
        self.linha_pasta.add_prefix(Gtk.Image(icon_name="folder-documents-symbolic"))
        escolher = Gtk.Button(label="Escolher…", valign=Gtk.Align.CENTER)
        escolher.connect("clicked", lambda *_: self._escolher_pasta())
        self.linha_pasta.add_suffix(escolher)
        abrir = Gtk.Button(icon_name="folder-open-symbolic", valign=Gtk.Align.CENTER, tooltip_text="Abrir a pasta")
        abrir.add_css_class("flat")
        abrir.connect("clicked", lambda *_: Gtk.FileLauncher.new(Gio.File.new_for_path(str(self.armazem.dir))).launch(self.get_root(), None, None))
        self.linha_pasta.add_suffix(abrir)
        pasta.add(self.linha_pasta)
        pagina.add(pasta)

        lista = Adw.PreferencesGroup(title="Lista")

        def ordem(valor):
            self.armazem.definir_ordem(valor)
            self._gravar("ordem_notas", valor)
            self._janelas(lambda j: (j.sincronizar_preferencias(), j.notas.atualizar()))
        lista.add(self._escolha("Ordem", ORDENS, self.armazem.ordem(), ordem))

        def por_dia(ligado):
            self.armazem.definir_preferencia("notas_modo", "dia" if ligado else "cartoes")
            self._janelas(lambda j: (j.sincronizar_preferencias(), j.notas._preencher()))
            self.linha_dia_por.set_sensitive(ligado)
        dia = Adw.SwitchRow(title="Separar por dia", subtitle="Um separador para cada dia; as fixadas ficam no topo",
                            active=self.armazem.notas_por_dia())
        dia.connect("notify::active", lambda r, _p: por_dia(r.get_active()))
        lista.add(dia)

        def dia_por(valor):
            self.armazem.definir_preferencia("notas_dia_por", valor)
            self._janelas(lambda j: (j.sincronizar_preferencias(), j.notas._preencher()))
        self.linha_dia_por = self._escolha("Dia de cada nota", [("criacao", "Quando foi criada"), ("edicao", "Última edição")],
                                           self.armazem.preferencia("notas_dia_por", "criacao"), dia_por)
        self.linha_dia_por.set_sensitive(self.armazem.notas_por_dia())
        lista.add(self.linha_dia_por)
        pagina.add(lista)

        abrir_apagar = Adw.PreferencesGroup(title="Abrir e apagar")
        abrir_apagar.add(self._troca("Abrir notas já formatadas", "abrir_em_previa", False,
                                     "Mostra o Markdown formatado ao abrir; Ctrl+E edita"))

        def vazias(ligado):
            self._janelas(lambda j: setattr(j.armazem, "apagar_vazias", ligado))
        abrir_apagar.add(self._troca("Apagar direto notas vazias", "apagar_vazias", True,
                                     "Sem texto não vão para as notas antigas (dá para desfazer)", vazias))
        abrir_apagar.add(self._numero("Limpar as notas antigas após", "limpar_arquivo_dias", 0, 0, 365,
                                      subtitulo="Em dias; 0 = nunca"))
        pagina.add(abrir_apagar)
        return pagina

    def _escolher_pasta(self) -> None:
        dialogo = Gtk.FileDialog(title="Pasta das notas", initial_folder=Gio.File.new_for_path(str(self.armazem.dir)))

        def escolhida(d, resultado):
            try:
                pasta = d.select_folder_finish(resultado)
            except GLib.Error:
                return
            caminho = pasta.get_path()
            if not caminho or Path(caminho) == self.armazem.dir:
                return
            casa = str(Path.home())
            self._gravar("notes_dir", caminho.replace(casa, "~", 1) if caminho.startswith(casa + os.sep) else caminho)
            # As janelas são refeitas lendo a pasta nova (depois de fechar aqui)
            self.close()
            GLib.idle_add(lambda: (self.app.recriar_janelas(), False)[1])
        dialogo.select_folder(self.get_root(), None, escolhida)

    # ── Cores ───────────────────────────────────────────────────

    def _pagina_cores(self) -> Adw.PreferencesPage:
        pagina = Adw.PreferencesPage(title="Cores", icon_name="preferences-color-symbolic")
        nomes = Adw.PreferencesGroup(title="Nomes das cores",
                                     description="Dê um nome a cada cor (ex.: vermelho = Trabalho, rosa = Pessoal). O nome aparece nos "
                                                 "filtros e nas dicas, e vale na captura rápida das tarefas (#trabalho).")
        for cor, nome, _hex in CORES:
            linha = Adw.EntryRow(title=nome, text=str(self.armazem.meta["rotulos"].get(cor) or ""), show_apply_button=True)
            ponto = Gtk.Box(valign=Gtk.Align.CENTER)
            for classe in ("bolinha", "pequena", f"cor-{cor}"):
                ponto.add_css_class(classe)
            linha.add_prefix(ponto)
            linha.connect("apply", lambda r, c=cor: self._nomear_cor(c, r.get_text()))
            nomes.add(linha)
        pagina.add(nomes)

        lista = Adw.PreferencesGroup(title="Na lista de notas")

        def estilo(valor):
            self._gravar("estilo_cor", valor)
            self._janelas(lambda j: (setattr(j.notas, "estilo_cor", valor), j.notas._preencher()))
        lista.add(self._escolha("Como a cor aparece", [("barra", "Só a faixa"), ("ambos", "Faixa e fundo"), ("fundo", "Só o fundo")],
                                self.cfg.get("estilo_cor") or "barra", estilo))
        pagina.add(lista)
        return pagina

    def _nomear_cor(self, cor: str, nome: str) -> None:
        self.armazem.definir_rotulo(cor, nome)
        self._janelas(lambda j: (j.armazem.carregar(), j.recarregar_tudo()))
        self.add_toast(Adw.Toast(title=f"{dict((c, n) for c, n, _h in CORES)[cor]}: {nome.strip() or 'sem nome'}", timeout=2))

    # ── Tarefas ─────────────────────────────────────────────────

    def _pagina_tarefas(self) -> Adw.PreferencesPage:
        pagina = Adw.PreferencesPage(title="Tarefas", icon_name="object-select-symbolic")
        grupo = Adw.PreferencesGroup(title="Lembretes", description="Avisos na hora das tarefas, mesmo com a janela fechada (o app fica rodando em segundo plano).")
        lembretes = self._troca("Notificações de lembrete", "lembretes", True, "Avisa na hora de cada lembrete das tarefas")
        grupo.add(lembretes)
        antes = self._numero("Avisar com antecedência", "lembrete_antecedencia", 0, 0, 240, 5, "Em minutos")
        resumo = self._troca("Resumo às 8h", "resumo_matinal", True, "Uma notificação com as tarefas do dia")
        for linha in (antes, resumo):
            lembretes.bind_property("active", linha, "sensitive", 2)  # SYNC_CREATE
            grupo.add(linha)
        pagina.add(grupo)
        return pagina

    # ── Jira ────────────────────────────────────────────────────

    def _pagina_jira(self) -> Adw.PreferencesPage:
        pagina = Adw.PreferencesPage(title="Jira", icon_name="network-server-symbolic")

        def marcar():
            self.jira_mudou = True

        conta = Adw.PreferencesGroup(title="Conta", description="Jira Cloud: endereço, e-mail e uma chave (API token) gerada em id.atlassian.com → Segurança.")
        conta.add(self._texto("Endereço (https://…atlassian.net)", "jira_url", marcar))
        conta.add(self._texto("E-mail da conta", "jira_email", marcar))
        self.linha_chave = Adw.PasswordEntryRow(title="Chave (API token)", show_apply_button=True)
        self.linha_chave.connect("apply", lambda r: self._salvar_chave(r))
        conta.add(self.linha_chave)
        self.situacao_chave = Adw.ActionRow(title="Chave no chaveiro do sistema")
        self.situacao_chave.add_prefix(Gtk.Image(icon_name="dialog-password-symbolic"))
        self._mostrar_chave()
        conta.add(self.situacao_chave)

        def auth(valor):
            self._gravar("jira_auth", valor)
            marcar()
        conta.add(self._escolha("Autenticação", [("auto", "Automática"), ("basic", "E-mail + chave"), ("bearer", "Bearer (Jira Server)")],
                                self.cfg.get("jira_auth") or "auto", auth))
        pagina.add(conta)

        sprint = Adw.PreferencesGroup(title="Sprint e horas",
                                      description="Quadro: cole o link dele no Jira (…/boards/123) ou só o número. "
                                                  "Vazio = sprints abertas em que você participa.")
        sprint.add(self._texto("Quadro da “Minha sprint”", "jira_quadro", marcar))
        sprint.add(self._numero("Horas por dia (padrão)", "jira_horas_padrao", 8, 0, 24, 0.5,
                                "Meta de segunda a sexta; cada dia se ajusta na planilha", casas=1, depois=marcar))
        pagina.add(sprint)

        lista = Adw.PreferencesGroup(title="Lista")
        lista.add(self._numero("Tickets por filtro", "jira_max", 30, 5, 100, 5, depois=marcar))
        dia = Adw.SwitchRow(title="Separar tickets por dia", subtitle="Pela última atualização de cada ticket",
                            active=self.armazem.preferencia("jira_por_dia", False) is True)
        dia.connect("notify::active", lambda r, _p: self._janelas(lambda j: j.pagina_jira.por_dia.set_active(r.get_active())))
        lista.add(dia)
        pagina.add(lista)
        return pagina

    def _mostrar_chave(self) -> None:
        if tem_chave():
            self.situacao_chave.set_subtitle("Salva — para trocar, cole a nova acima e confirme")
        else:
            self.situacao_chave.set_subtitle("Nenhuma salva ainda")

    def _salvar_chave(self, linha: Adw.PasswordEntryRow) -> None:
        valor = linha.get_text().strip()
        if not valor:
            return
        if guardar_chave(valor):
            linha.set_text("")
            self.jira_mudou = self.chave_nova = True
            self.add_toast(Adw.Toast(title="Chave salva no chaveiro do sistema"))
        else:
            self.add_toast(Adw.Toast(title="Não deu para salvar (o secret-tool está instalado?)"))
        self._mostrar_chave()
