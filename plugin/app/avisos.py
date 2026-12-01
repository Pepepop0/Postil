"""Lembretes, resumo da manhã, limpeza do Arquivo e contador no dock, sem o Noctalia.

No Noctalia quem faz isso é o serviço do plugin (servico.luau). Em outros
ambientes (GNOME) o app, que fica rodando em segundo plano, faz o mesmo e usa
o mesmo arquivo de estado (lembretes.json), então um aviso nunca sai duas vezes.
Enquanto o Noctalia estiver rodando, o app não avisa (o plugin já avisa).
"""

from __future__ import annotations

import datetime as dt
import json
import os
import time
import traceback
from pathlib import Path

from gi.repository import Gio, GLib

import armazem as armazem_mod
from armazem import ESTADO, Armazem
from comum import PRIORIDADES, hoje, rotulo_data
from tarefas import NOME_REPETICAO, Tarefas

ARQUIVO_ESTADO = ESTADO / "noctalia/plugins/data/pedro/notas-rapidas/lembretes.json"
INTERVALO = 20          # segundos entre as conferências (o mesmo do plugin)
JANELA_ATRASO = 6 * 3600  # não lembra coisa de mais de 6 h atrás
DESKTOP = "application://dev.pedro.Notas.desktop"


def noctalia_rodando() -> bool:
    """O Noctalia está rodando nesta sessão (mesma tela Wayland)? Aí o plugin avisa."""
    tela = os.environ.get("WAYLAND_DISPLAY", "wayland-0")
    for p in Path("/proc").iterdir():
        if not p.name.isdigit():
            continue
        try:
            if (p / "comm").read_text().strip() != "noctalia":
                continue
        except OSError:
            continue
        try:
            ambiente = dict(x.split("=", 1) for x in (p / "environ").read_text(errors="replace").split("\0") if "=" in x)
        except OSError:
            return True  # não deu para conferir: na dúvida, deixa com o Noctalia
        if ambiente.get("WAYLAND_DISPLAY", "wayland-0") == tela:
            return True
    return False


def _instante(dia: str, hora: str) -> float:
    try:
        h, m = (int(x) for x in hora.split(":")[:2])
    except ValueError:
        h, m = 23, 59
    d = dt.date.fromisoformat(dia)
    return dt.datetime(d.year, d.month, d.day, h, m).timestamp()


class Avisos:
    def __init__(self, app) -> None:
        self.app = app
        self.contado: int | None = None
        self.voltas = 0
        GLib.timeout_add_seconds(INTERVALO, self._volta)
        GLib.timeout_add_seconds(3, lambda: (self._volta(), False)[1])

    # ── estado (o mesmo arquivo do servico.luau) ────────────────

    def _ler(self) -> dict:
        try:
            d = json.loads(ARQUIVO_ESTADO.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            d = {}
        if not isinstance(d, dict):
            d = {}
        if not isinstance(d.get("avisados"), dict):
            d["avisados"] = {}  # o JSON do Noctalia grava tabela vazia como []
        d.setdefault("resumo", "")
        d.setdefault("limpeza", "")
        return d

    def _gravar(self, estado: dict) -> None:
        try:
            ARQUIVO_ESTADO.parent.mkdir(parents=True, exist_ok=True)
            tmp = ARQUIVO_ESTADO.with_name(ARQUIVO_ESTADO.name + ".tmp")
            tmp.write_text(json.dumps(estado, ensure_ascii=False), encoding="utf-8")
            os.replace(tmp, ARQUIVO_ESTADO)
        except OSError:
            pass

    # ── a cada 20 s ─────────────────────────────────────────────

    def _volta(self) -> bool:
        try:
            self.conferir()
        except Exception:  # noqa: BLE001 — um erro aqui não pode derrubar o app
            traceback.print_exc()
        return GLib.SOURCE_CONTINUE

    def conferir(self, agora: float | None = None) -> None:
        if noctalia_rodando():
            return
        config = armazem_mod.ler_config()
        arm = Armazem()
        tarefas = Tarefas(arm)
        tarefas.carregar()
        self.contador(tarefas.contar("hoje"))
        agora = time.time() if agora is None else agora
        estado = self._ler()
        mudou = False
        if config.get("lembretes", True) is not False:
            mudou = self._lembrar(tarefas, estado, config, agora) or mudou
            mudou = self._resumo(tarefas, estado, config) or mudou
        mudou = self._limpeza(arm, estado, config, agora) or mudou
        if mudou:
            self._gravar(estado)

    def _lembrar(self, tarefas: Tarefas, estado: dict, config: dict, agora: float) -> bool:
        antecedencia = (config.get("lembrete_antecedencia") or 0) * 60
        dia_hoje = hoje()
        avisados = estado["avisados"]
        vivos = set()
        mudou = False
        for t in tarefas.lista:
            if t.get("feita"):
                continue
            dia = tarefas.data_efetiva(t)
            if dia is None and t.get("lembretes"):
                dia = dia_hoje  # lembrete sem data = hoje
            horarios = tarefas.horarios(t) if dia else []
            for n, h in enumerate(horarios, 1):
                chave = f"{t['id']}@{dia} {h}"
                vivos.add(chave)
                quando = _instante(dia, h)
                if agora >= quando - antecedencia and agora - quando < JANELA_ATRASO and chave not in avisados:
                    avisados[chave] = int(agora)
                    mudou = True
                    self._notificar_tarefa(t, dia, h, n, len(horarios), quando, agora, chave)
        for chave in list(avisados):
            if chave not in vivos:
                del avisados[chave]
                mudou = True
        return mudou

    def _notificar_tarefa(self, t, dia, hora, n, total, quando, agora, chave) -> None:
        partes = [rotulo_data(dia, hora)]
        if total > 1:
            partes.append(f"lembrete {n} de {total}")
        if t.get("repetir"):
            partes.append(NOME_REPETICAO.get(t["repetir"], ""))
        prioridade = t.get("prioridade") or 4
        if prioridade < 4:
            partes.append(PRIORIDADES[prioridade][0])
        corpo = "  ·  ".join(p for p in partes if p)
        if agora < quando:
            corpo = f"Em {int(-(-(quando - agora) // 60))} min  ·  " + corpo
        aviso = Gio.Notification.new(("📅 " if t.get("evento") else "⏰ ") + t.get("titulo", ""))
        aviso.set_body(corpo)
        aviso.set_default_action_and_target("app.lateral-item", GLib.Variant("s", f"tarefa:{t['id']}"))
        if not t.get("evento"):
            aviso.add_button_with_target("Concluir", "app.concluir-tarefa", GLib.Variant("s", t["id"]))
        if prioridade == 1:
            aviso.set_priority(Gio.NotificationPriority.HIGH)
        self.app.send_notification(f"lembrete-{chave}", aviso)

    def _resumo(self, tarefas: Tarefas, estado: dict, config: dict) -> bool:
        if config.get("resumo_matinal", True) is False:
            return False
        dia_hoje = hoje()
        if estado["resumo"] == dia_hoje or dt.datetime.now().hour < 8:
            return False
        estado["resumo"] = dia_hoje
        n = atrasadas = 0
        for t in tarefas.lista:
            d = tarefas.data_efetiva(t)
            if not t.get("feita") and not tarefas.evento_passado(t) and d and d <= dia_hoje:
                n += 1
                atrasadas += d < dia_hoje
        if n:
            corpo = f"{n} tarefa{'s' if n > 1 else ''} para hoje"
            if atrasadas:
                corpo += f" ({atrasadas} atrasada{'s' if atrasadas > 1 else ''})"
            aviso = Gio.Notification.new("☀️ Bom dia!")
            aviso.set_body(corpo + ". Super+N para ver.")
            aviso.set_default_action("app.lateral-tarefas")
            self.app.send_notification("resumo", aviso)
        return True

    def _limpeza(self, arm: Armazem, estado: dict, config: dict, agora: float) -> bool:
        dia_hoje = hoje()
        if estado["limpeza"] == dia_hoje:
            return False
        estado["limpeza"] = dia_hoje
        dias = config.get("limpar_arquivo_dias") or 0
        if dias > 0:
            import arquivo
            limite = agora - dias * 86400
            velhos = [x for x in arm.meta["arquivo"] if isinstance(x, dict) and (x.get("em") or 0) < limite]
            for item in velhos:
                arquivo._remover_arquivo(arm, item)
                arm.meta["arquivo"].remove(item)
            if velhos:
                arm.salvar_meta()
        return True

    # ── contador no ícone do dock (Ubuntu Dock / Dash to Dock) ──

    def contador(self, n: int) -> None:
        self.voltas += 1
        # repete de vez em quando: o dock esquece se for reiniciado
        if n == self.contado and self.voltas % 15:
            return
        self.contado = n
        conexao = self.app.get_dbus_connection()
        if conexao is None:
            return
        props = {"count": GLib.Variant("x", n), "count-visible": GLib.Variant("b", n > 0)}
        try:
            conexao.emit_signal(None, "/dev/pedro/Notas/contador", "com.canonical.Unity.LauncherEntry", "Update",
                                GLib.Variant("(sa{sv})", (DESKTOP, props)))
        except GLib.Error:
            pass
