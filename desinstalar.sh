#!/usr/bin/env bash
# Desinstala o Postil (app dev.pedro.Notas + plugin pedro/notas-rapidas do Noctalia).
# As suas notas (~/Documentos/Notas) e as configurações NÃO são apagadas.
#
# Uso:  bash desinstalar.sh   (rode como você mesmo, NÃO com sudo)
set -euo pipefail

DADOS="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"

passo() { printf '\n\033[1;35m==>\033[0m %s\n' "$*"; }
aviso() { printf '\033[1;33m  !\033[0m %s\n' "$*"; }
ok()    { printf '\033[1;32m  ✓\033[0m %s\n' "$*"; }

if [ "$(id -u)" = 0 ]; then
  echo "Rode sem sudo (o script pede a senha só para tirar a busca do GNOME)." >&2
  exit 1
fi

# ── 1. Encerrar o app em segundo plano ────────────────────────
if command -v gdbus >/dev/null; then
  PID=$(gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
        --method org.freedesktop.DBus.GetConnectionUnixProcessID dev.pedro.Notas 2>/dev/null | grep -o '[0-9]\+' | tail -1 || true)
  if [ -n "$PID" ]; then kill -TERM "$PID" 2>/dev/null || true; ok "App encerrado"; fi
fi

# ── 2. Arquivos do app e do plugin ────────────────────────────
passo "Removendo arquivos"
rm -rf "$DADOS/noctalia/plugins/notas-rapidas"
rm -f "$DADOS/applications/dev.pedro.Notas.desktop" \
      "$DADOS"/applications/net.local.noctalia-notas*.desktop \
      "$DADOS/applications/net.local.noctalia-tarefas.desktop" \
      "$DADOS/dbus-1/services/dev.pedro.Notas.service" \
      "$DADOS/icons/hicolor/scalable/apps/dev.pedro.Notas.svg" \
      "$DADOS/kio/servicemenus/importar-notas.desktop" \
      "$CONFIG/autostart/dev.pedro.Notas-segundo-plano.desktop" \
      "$DADOS/nautilus/scripts/Importar para as Notas"
ok "Plugin, atalho do menu, ícone, serviço D-Bus e menus de contexto"

INI=/usr/share/gnome-shell/search-providers/dev.pedro.Notas.search-provider.ini
if [ -f "$INI" ]; then
  sudo rm -f "$INI" && ok "Busca do GNOME removida" || aviso "Não deu para remover $INI (precisa da senha)"
fi

# ── 3. Atalhos de teclado (só os do Postil) ───────────────────
passo "Atalhos de teclado"
if command -v kwriteconfig6 >/dev/null; then
  for nome in noctalia-notas noctalia-notas-janela noctalia-tarefas; do
    kwriteconfig6 --file kglobalshortcutsrc --group services --group "net.local.$nome.desktop" --key _launch --delete || true
  done
  command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
  ok "KWin: atalhos do Postil removidos"
fi

if command -v gsettings >/dev/null && gsettings list-schemas 2>/dev/null | grep -qx org.gnome.settings-daemon.plugins.media-keys; then
  # Tira só os 3 atalhos do Postil; os outros atalhos personalizados ficam
  python3 - <<'PY'
import ast, subprocess
BASE = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/"
ESQ = "org.gnome.settings-daemon.plugins.media-keys"
def gs(*a):
    return subprocess.run(["gsettings", *a], capture_output=True, text=True, check=True).stdout.strip()
atuais = gs("get", ESQ, "custom-keybindings").removeprefix("@as ")
lista = ast.literal_eval(atuais) if atuais else []
nossos = [f"{BASE}{n}/" for n in ("notas-lateral", "notas-janela", "notas-tarefas")]
for caminho in nossos:
    if caminho in lista:
        alvo = f"{ESQ}.custom-keybinding:{caminho}"
        for chave in ("name", "command", "binding"):
            gs("reset", alvo, chave)
gs("set", ESQ, "custom-keybindings", str([c for c in lista if c not in nossos]))
# Devolve o Super+N às notificações só se o instalador o tinha liberado (lista vazia)
if gs("get", "org.gnome.shell.keybindings", "focus-active-notification").endswith("[]"):
    gs("reset", "org.gnome.shell.keybindings", "focus-active-notification")
PY
  ok "GNOME: atalhos do Postil removidos (Super+N volta às notificações)"
fi

HYPR="$CONFIG/hypr/hyprland.conf"
if [ -f "$HYPR" ] && grep -q "# >>> notas-rapidas >>>" "$HYPR"; then
  cp "$HYPR" "$HYPR.antes-desinstalar-$(date +%Y%m%d-%H%M%S)"
  sed -i '/# >>> notas-rapidas >>>/,/# <<< notas-rapidas <<</d' "$HYPR"
  ok "Hyprland: bloco notas-rapidas removido (backup ao lado)"
fi

cat <<EOF

Pronto. Falta só, se você usa o Noctalia:
  tirar "pedro/notas-rapidas" de [plugins] enabled no $CONFIG/noctalia/config.toml
  (e os blocos [widget.notas] / [desktop_widgets.widget.notas], se adicionou).

As suas notas continuam em ~/Documentos/Notas.
EOF
