"""Configuração dos testes.

Os testes cobrem só a lógica pura do app (datas, linguagem natural, durações,
tabelas, armazenamento). Para importar os módulos sem GTK/libadwaita instalados
(CI, Windows, macOS), o `gi` é trocado por um módulo falso: qualquer
`Gtk.Algo` vira uma classe vazia, então definições como `class X(Gtk.Box)`
funcionam, mas nada de interface é criado.
"""

from __future__ import annotations

import json
import sys
import types
from pathlib import Path

APP = Path(__file__).resolve().parents[1] / "plugin" / "app"
sys.path.insert(0, str(APP))


class _Falso(types.ModuleType):
    """Módulo em que todo atributo é uma classe vazia (e chamável)."""

    def __getattr__(self, nome: str):
        if nome.startswith("__"):
            raise AttributeError(nome)
        cls = type(nome, (), {"__init__": lambda self, *a, **k: None, "__getattr__": lambda self, n: _nada})
        setattr(self, nome, cls)
        return cls


def _nada(*_a, **_k):
    return None


def _instalar_gi_falso() -> None:
    try:
        import gi  # noqa: F401
        from gi.repository import Gtk  # noqa: F401
        return  # GTK de verdade disponível: usa ele
    except (ImportError, ValueError):
        pass
    gi = types.ModuleType("gi")
    gi.require_version = _nada
    repo = types.ModuleType("gi.repository")
    for nome in ("Gtk", "Adw", "GLib", "Gio", "Gdk", "GObject", "Pango", "GdkPixbuf"):
        mod = _Falso(f"gi.repository.{nome}")
        setattr(repo, nome, mod)
        sys.modules[f"gi.repository.{nome}"] = mod
    gi.repository = repo
    sys.modules["gi"] = gi
    sys.modules["gi.repository"] = repo


_instalar_gi_falso()

import pytest  # noqa: E402


@pytest.fixture
def armazem(tmp_path, monkeypatch):
    """Um Armazem numa pasta temporária, com config.json próprio."""
    import armazem as modulo

    config = tmp_path / "config.json"
    config.write_text(json.dumps({"notes_dir": str(tmp_path / "Notas")}), encoding="utf-8")
    monkeypatch.setattr(modulo, "CONFIG", config)
    return modulo.Armazem()
