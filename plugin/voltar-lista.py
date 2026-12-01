#!/usr/bin/env python3
"""Reabre a lista de notas quando o editor fecha pelo Esc (ou por um clique fora).

O Noctalia não deixa plugin capturar o Esc: ele sempre fecha o painel e o plugin
só recebe onClose, sem o motivo. O editor chama este script no onClose; se nenhum
painel do Noctalia ficou aberto (ou seja, não foi Super+N, o lançador ou um botão
da barra abrindo outro painel no lugar), abre a lista.

Só no KWin: quem enxerga os painéis é um script do KWin, que procura a proteção
de clique (superfície do Noctalia do tamanho da tela, acima das janelas) que todo
painel aberto tem. Em outra sessão não faz nada.
"""
import os
import re
import subprocess
import time

PAINEL_LISTA = "pedro/notas-rapidas:panel"
SCRIPT_KWIN = """
var aberto = false;
var janelas = workspace.stackingOrder;
for (var i = 0; i < janelas.length; i++) {
    var w = janelas[i];
    if (w.resourceClass != "noctalia" || w.layer < 3 || !w.output) continue;
    var g = w.frameGeometry, o = w.output.geometry;
    if (g.width == o.width && g.height == o.height) aberto = true;
}
print("%s " + (aberto ? "aberto" : "fechado"));
"""


def gdbus(caminho, metodo, *args):
    return subprocess.run(["gdbus", "call", "--session", "--dest", "org.kde.KWin", "--object-path", caminho,
                           "--method", metodo, *args], capture_output=True, text=True, timeout=2).stdout


def painel_aberto():
    """True/False, ou None se o KWin não respondeu."""
    marca = f"notas-rapidas-{os.getpid()}-{time.monotonic_ns()}"
    arquivo = os.path.join(os.environ.get("XDG_RUNTIME_DIR", "/tmp"), marca + ".js")
    with open(arquivo, "w") as f:
        f.write(SCRIPT_KWIN % marca)
    inicio = int(time.time()) - 1
    try:
        numero = re.search(r"\d+", gdbus("/Scripting", "org.kde.kwin.Scripting.loadScript", arquivo, marca))
        if numero is None:
            return None
        gdbus(f"/Scripting/Script{numero.group()}", "org.kde.kwin.Script.run")
        # O print() do script vai para o journal da sessão
        for _ in range(20):
            saida = subprocess.run(["journalctl", "--user", f"--since=@{inicio}", "-o", "cat", "--grep", marca],
                                   capture_output=True, text=True, timeout=2).stdout.split()
            if saida:
                return saida[-1] == "aberto"
            time.sleep(0.05)
        return None
    finally:
        gdbus("/Scripting", "org.kde.kwin.Scripting.unloadScript", marca)
        os.unlink(arquivo)


if os.environ.get("XDG_CURRENT_DESKTOP") == "KDE":
    # Segunda olhada: o painel que abriu no lugar pode criar a proteção de clique um instante depois
    if painel_aberto() is False:
        time.sleep(0.15)
        if painel_aberto() is False:
            subprocess.run(["noctalia", "msg", "panel-open", PAINEL_LISTA], capture_output=True, timeout=5)
