#!/usr/bin/env bash
# Instala o app "Notas e tarefas" (plugin pedro/notas-rapidas do Noctalia + app GTK).
# Feito para Ubuntu 25.10/26.04: GNOME (o Ubuntu padrão), KDE (KWin) ou Hyprland,
# com ou sem o Noctalia.
#
# Uso:  bash instalar.sh          (rode como você mesmo, NÃO com sudo)
#       bash instalar.sh --sem-apt   (pula a instalação dos pacotes)
set -euo pipefail

AQUI=$(cd "$(dirname "$0")" && pwd)
ORIGEM="$AQUI/plugin"
DADOS="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"
ESTADO="${XDG_STATE_HOME:-$HOME/.local/state}"
DESTINO="$DADOS/noctalia/plugins/notas-rapidas"
APP="$DESTINO/app/notas.py"
SEM_APT=0
[ "${1:-}" = "--sem-apt" ] && SEM_APT=1

passo() { printf '\n\033[1;35m==>\033[0m %s\n' "$*"; }
aviso() { printf '\033[1;33m  !\033[0m %s\n' "$*"; }
ok()    { printf '\033[1;32m  ✓\033[0m %s\n' "$*"; }

if [ "$(id -u)" = 0 ]; then
  echo "Rode sem sudo (o script pede a senha só para instalar os pacotes)." >&2
  exit 1
fi
[ -d "$ORIGEM" ] || { echo "Pasta plugin/ não encontrada ao lado deste script." >&2; exit 1; }

# ── 1. Pacotes ────────────────────────────────────────────────
PACOTES=(python3 python3-gi gir1.2-gtk-4.0 gir1.2-adw-1 gir1.2-gtk4layershell-1.0
         libglib2.0-bin libsecret-tools zenity python3-pil)
if [ "$SEM_APT" = 0 ] && command -v apt-get >/dev/null; then
  passo "Pacotes do sistema"
  FALTAM=()
  for p in "${PACOTES[@]}"; do
    dpkg -s "$p" >/dev/null 2>&1 || FALTAM+=("$p")
  done
  if [ "${#FALTAM[@]}" -gt 0 ]; then
    echo "  Vou instalar: ${FALTAM[*]}"
    sudo apt-get install -y "${FALTAM[@]}"
  fi
  ok "Pacotes prontos"
fi

GNOME=0
case "${XDG_CURRENT_DESKTOP:-}" in *GNOME*) GNOME=1 ;; esac
TEM_NOCTALIA=0
command -v noctalia >/dev/null && TEM_NOCTALIA=1
if [ "$TEM_NOCTALIA" = 0 ] && [ "$GNOME" = 0 ]; then
  aviso "Noctalia não encontrado. O app (Super+N) funciona mesmo assim, mas o ícone da barra,"
  aviso "o cartão da mesa e os lançadores nt/td precisam do Noctalia."
fi

# libadwaita 1.8 ou mais nova (Ubuntu 25.10+): antes disso o app não abre
if ! python3 -c 'import gi; gi.require_version("Adw","1"); from gi.repository import Adw; import sys; sys.exit(0 if (Adw.get_major_version(), Adw.get_minor_version()) >= (1, 8) else 1)' 2>/dev/null; then
  aviso "A libadwaita deste sistema é mais velha que a 1.8 (Ubuntu 25.10+): o app pode não abrir."
fi

# ── 2. Arquivos do plugin ─────────────────────────────────────
passo "Copiando o plugin para $DESTINO"
if [ -d "$DESTINO" ]; then
  # fora de plugins/, senão o Noctalia carregaria a cópia velha como outro plugin
  BACKUP="$DADOS/noctalia/backup-notas-rapidas-$(date +%Y%m%d-%H%M%S)"
  mv "$DESTINO" "$BACKUP"
  aviso "Já existia uma versão: guardei em $BACKUP"
fi
mkdir -p "$(dirname "$DESTINO")"
cp -a "$ORIGEM" "$DESTINO"
ok "Plugin copiado"

# ── 3. App: menu, ícone e serviço D-Bus ───────────────────────
passo "Registrando o app (menu de apps, ícone, serviço em segundo plano)"
sh "$DESTINO/instalar.sh" >/dev/null
ok "dev.pedro.Notas registrado"

# ── 4. Configurações iniciais e pasta das notas ───────────────
passo "Configurações"
CFG_DIR="$ESTADO/noctalia/plugins/data/pedro/notas-rapidas"
mkdir -p "$CFG_DIR"
if [ ! -f "$CFG_DIR/config.json" ]; then
  printf '{\n  "notes_dir": "$XDG_DOCUMENTS_DIR/Notas"\n}\n' > "$CFG_DIR/config.json"
  ok "config.json criado (notas em Documentos/Notas)"
else
  ok "config.json já existia — mantido"
fi
DOCS=$(xdg-user-dir DOCUMENTS 2>/dev/null || echo "$HOME/Documentos")
mkdir -p "$DOCS/Notas"
ok "Pasta das notas: $DOCS/Notas"

# ── 5. Ligar o plugin no Noctalia ─────────────────────────────
if command -v noctalia >/dev/null || [ -d "$CONFIG/noctalia" ]; then
  passo "Ligando o plugin no Noctalia"
  mkdir -p "$CONFIG/noctalia"
  python3 - "$CONFIG/noctalia/config.toml" <<'PY'
import re, sys, tomllib, pathlib, shutil, time
caminho = pathlib.Path(sys.argv[1])
ID = "pedro/notas-rapidas"
texto = caminho.read_text() if caminho.exists() else ""
dados = tomllib.loads(texto) if texto else {}
ativos = dados.get("plugins", {}).get("enabled", [])
if ID in ativos:
    print("  ✓ já estava ligado"); sys.exit(0)

linhas = texto.splitlines()
secao = None
inicio = fim = None
for i, l in enumerate(linhas):
    m = re.match(r"\s*\[([^\[\]]+)\]\s*(#.*)?$", l)
    if m:
        secao = m.group(1).strip()
        if secao == "plugins":
            inicio = i
        elif inicio is not None and fim is None:
            fim = i
if inicio is not None and fim is None:
    fim = len(linhas)

feito = False
if inicio is not None:
    for i in range(inicio + 1, fim):
        m = re.match(r'(\s*enabled\s*=\s*\[)(.*)\](\s*(#.*)?)$', linhas[i])
        if m:
            meio = m.group(2).strip().rstrip(",").strip()
            meio = f'{meio}, "{ID}"' if meio else f'"{ID}"'
            linhas[i] = f"{m.group(1)} {meio} ]{m.group(3)}"
            feito = True
            break
        if re.match(r"\s*enabled\s*=", linhas[i]):
            print('  ! a lista "enabled" de [plugins] ocupa várias linhas; adicione "pedro/notas-rapidas" nela à mão')
            sys.exit(0)
    if not feito:
        linhas.insert(inicio + 1, f'enabled = [ "{ID}" ]')
        feito = True
else:
    linhas += ["", "[plugins]", f'enabled = [ "{ID}" ]']

novo = "\n".join(linhas) + "\n"
tomllib.loads(novo)  # só grava se continuar válido
if caminho.exists():
    shutil.copy2(caminho, f"{caminho}.antes-notas-{time.strftime('%Y%m%d-%H%M%S')}")
caminho.write_text(novo)
print("  ✓ plugin ligado em", caminho)
PY
  if command -v noctalia >/dev/null; then
    noctalia config validate >/dev/null 2>&1 && ok "config do Noctalia válida" || aviso "rode 'noctalia config validate' para conferir a config"
  fi
fi

# ── 6. Atalhos de teclado ─────────────────────────────────────
passo "Atalhos de teclado"
# KWin / KDE: um .desktop por atalho + entrada em kglobalshortcutsrc
if command -v kwriteconfig6 >/dev/null; then
  mkdir -p "$DADOS/applications"
  atalho_kde() { # arquivo nome comando tecla
    cat > "$DADOS/applications/net.local.$1.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$2
Exec=$3
NoDisplay=true
OnlyShowIn=KDE;
StartupNotify=false
X-KDE-GlobalAccel-CommandShortcut=true
X-KDE-Shortcuts=$4
EOF
    kwriteconfig6 --file kglobalshortcutsrc --group services --group "net.local.$1.desktop" --key _launch "$4"
  }
  atalho_kde noctalia-notas        "Notas (lateral)"          "gapplication action dev.pedro.Notas lateral"         "Meta+N"
  atalho_kde noctalia-notas-janela "Notas (janela)"           "gapplication action dev.pedro.Notas janela"          "Meta+Shift+N"
  atalho_kde noctalia-tarefas      "Notas: tarefas (lateral)" "gapplication action dev.pedro.Notas lateral-tarefas" "Meta+Shift+T"
  command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
  ok "KWin: Super+N, Super+Shift+N, Super+Shift+T (valem depois de sair e entrar na sessão)"
fi
# GNOME: atalhos personalizados (gsettings). O Super+N do GNOME ("focar a
# notificação") é liberado para o app; volta com:
#   gsettings reset org.gnome.shell.keybindings focus-active-notification
if command -v gsettings >/dev/null && gsettings list-schemas 2>/dev/null | grep -qx org.gnome.settings-daemon.plugins.media-keys; then
  python3 - <<'PY2'
import ast, subprocess
BASE = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/"
ESQ = "org.gnome.settings-daemon.plugins.media-keys"
def gs(*a):
    return subprocess.run(["gsettings", *a], capture_output=True, text=True, check=True).stdout.strip()
atuais = gs("get", ESQ, "custom-keybindings").removeprefix("@as ")
lista = ast.literal_eval(atuais) if atuais else []
for nome, rotulo, comando, tecla in (
    ("notas-lateral", "Notas (lateral)", "gapplication action dev.pedro.Notas lateral", "<Super>n"),
    ("notas-janela", "Notas (janela)", "gapplication action dev.pedro.Notas janela", "<Super><Shift>n"),
    ("notas-tarefas", "Notas: tarefas", "gapplication action dev.pedro.Notas lateral-tarefas", "<Super><Shift>t"),
):
    caminho = f"{BASE}{nome}/"
    if caminho not in lista:
        lista.append(caminho)
    alvo = f"{ESQ}.custom-keybinding:{caminho}"
    gs("set", alvo, "name", rotulo)
    gs("set", alvo, "command", comando)
    gs("set", alvo, "binding", tecla)
gs("set", ESQ, "custom-keybindings", str(lista))
if "<Super>n" in gs("get", "org.gnome.shell.keybindings", "focus-active-notification"):
    gs("set", "org.gnome.shell.keybindings", "focus-active-notification", "[]")
PY2
  ok "GNOME: Super+N, Super+Shift+N, Super+Shift+T (o Super+N de notificações foi liberado)"
fi
# Hyprland: bloco no fim do hyprland.conf
HYPR="$CONFIG/hypr/hyprland.conf"
if [ -f "$HYPR" ]; then
  if grep -q "# >>> notas-rapidas >>>" "$HYPR"; then
    ok "Hyprland: atalhos já estavam no hyprland.conf"
  else
    cp "$HYPR" "$HYPR.antes-notas-$(date +%Y%m%d-%H%M%S)"
    cat >> "$HYPR" <<'EOF'

# >>> notas-rapidas >>>
# Se o Super+N já fizer outra coisa acima, apague a linha antiga.
bind = SUPER, N, exec, gapplication action dev.pedro.Notas lateral
bind = SUPER SHIFT, N, exec, gapplication action dev.pedro.Notas janela
bind = SUPER SHIFT, T, exec, gapplication action dev.pedro.Notas lateral-tarefas
# <<< notas-rapidas <<<
EOF
    ok "Hyprland: atalhos adicionados ao hyprland.conf"
  fi
fi

# ── 7. Dolphin: botão direito → "Importar para as Notas" ──────
if command -v dolphin >/dev/null; then
  mkdir -p "$DADOS/kio/servicemenus"
  cat > "$DADOS/kio/servicemenus/importar-notas.desktop" <<EOF
[Desktop Entry]
Type=Service
MimeType=text/markdown;text/x-markdown;text/plain;
X-KDE-Priority=TopLevel
Actions=importarNotas
Icon=document-import

[Desktop Action importarNotas]
Name=Importar para as Notas
Icon=document-import
Exec=python3 $DESTINO/importar.py %F
EOF
  chmod +x "$DADOS/kio/servicemenus/importar-notas.desktop"
  ok "Dolphin: menu \"Importar para as Notas\""
fi

# ── 8. Sem Noctalia (GNOME): app em segundo plano + busca + Nautilus ──
if [ "$TEM_NOCTALIA" = 0 ]; then
  passo "Lembretes e busca (sem o Noctalia)"
  # Os lembretes vêm do app, que precisa estar rodando desde o login
  mkdir -p "$CONFIG/autostart"
  cat > "$CONFIG/autostart/dev.pedro.Notas-segundo-plano.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Postil (segundo plano)
Comment=Lembretes das tarefas e atalho Super+N rápido
Exec=/usr/bin/python3 $APP --gapplication-service
Icon=dev.pedro.Notas
NoDisplay=true
X-GNOME-Autostart-enabled=true
EOF
  ok "Inicia junto com a sessão (lembretes mesmo com a janela fechada)"
  if [ "$GNOME" = 1 ] || [ -d /usr/share/gnome-shell ]; then
    # O GNOME só lê provedores de busca da pasta do sistema
    INI=/usr/share/gnome-shell/search-providers/dev.pedro.Notas.search-provider.ini
    TMP_INI=$(mktemp)
    printf '[Shell Search Provider]\nDesktopId=dev.pedro.Notas.desktop\nBusName=dev.pedro.Notas\nObjectPath=/dev/pedro/Notas/SearchProvider\nVersion=2\n' > "$TMP_INI"
    if cmp -s "$TMP_INI" "$INI" 2>/dev/null || sudo install -Dm644 "$TMP_INI" "$INI"; then
      ok "Busca do GNOME (tecla Super): notas, tarefas, 'td …' cria tarefa, 'nt …' cria nota"
    else
      aviso "Não deu para instalar a busca do GNOME (precisa da senha de administrador)"
    fi
    rm -f "$TMP_INI"
  fi
  if command -v nautilus >/dev/null; then
    mkdir -p "$DADOS/nautilus/scripts"
    cat > "$DADOS/nautilus/scripts/Importar para as Notas" <<EOF
#!/bin/sh
# Arquivos (Nautilus): botão direito → Scripts → Importar para as Notas
IFS='
'
exec python3 "$DESTINO/importar.py" \$NAUTILUS_SCRIPT_SELECTED_FILE_PATHS
EOF
    chmod +x "$DADOS/nautilus/scripts/Importar para as Notas"
    ok "Arquivos (Nautilus): botão direito → Scripts → Importar para as Notas"
  fi
fi

# ── 9. Deixar o app pronto ────────────────────────────────────
passo "Iniciando o app em segundo plano"
if [ -n "${DBUS_SESSION_BUS_ADDRESS:-}${XDG_RUNTIME_DIR:-}" ] && command -v gdbus >/dev/null; then
  # se já havia uma versão rodando, encerra para carregar a nova
  PID=$(gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
        --method org.freedesktop.DBus.GetConnectionUnixProcessID dev.pedro.Notas 2>/dev/null | grep -o '[0-9]\+' | tail -1 || true)
  if [ -n "$PID" ]; then kill -TERM "$PID" 2>/dev/null || true; sleep 1; fi
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.StartServiceByName dev.pedro.Notas 0 >/dev/null 2>&1 \
    && ok "App rodando" || aviso "Não deu para iniciar agora; ele abre sozinho no primeiro Super+N"
fi

cat <<EOF

Pronto!
  Super+N        lateral (Notas · Tarefas · Arquivo · Jira)
  Super+Shift+N  janela grande
  Super+Shift+T  lateral direto nas tarefas
EOF
if [ "$GNOME" = 1 ]; then
  cat <<EOF
No GNOME:
  - os atalhos já valem (o Super+N de "focar notificação" do GNOME foi liberado);
  - tecla Super e digite: acha notas e tarefas; "td Ligar pro João amanhã 15h" cria
    uma tarefa e "nt Ideias" cria uma nota;
  - o ícone das Notas no dock mostra quantas tarefas há para hoje (fixe-o no dock).
EOF
else
  echo "Saia e entre de novo na sessão para os atalhos e o plugin do Noctalia valerem."
  echo "Ícone na barra e cartão na área de trabalho: veja o README.md."
fi
