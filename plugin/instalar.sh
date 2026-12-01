#!/bin/sh
# Instala o app de notas (janela e lateral) a partir de onde este plugin estiver:
# atalho no menu de apps, ícone e o serviço D-Bus (o app fica pronto em segundo plano).
# Uso: sh instalar.sh   (depois de copiar a pasta para ~/.local/share/noctalia/plugins/notas-rapidas)
set -e
AQUI=$(cd "$(dirname "$0")" && pwd)
APP="$AQUI/app/notas.py"
DADOS="${XDG_DATA_HOME:-$HOME/.local/share}"

mkdir -p "$DADOS/applications" "$DADOS/dbus-1/services" "$DADOS/icons/hicolor/scalable/apps"
cp "$AQUI/app/dev.pedro.Notas.svg" "$DADOS/icons/hicolor/scalable/apps/"

cat > "$DADOS/applications/dev.pedro.Notas.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Postil
GenericName=Notas e tarefas
Comment=Notas, tarefas e Jira numa janela
Exec=python3 $APP
Icon=dev.pedro.Notas
Terminal=false
Categories=Office;TextEditor;
Keywords=postil;notas;markdown;anotações;tarefas;jira;
StartupWMClass=dev.pedro.Notas
EOF

cat > "$DADOS/dbus-1/services/dev.pedro.Notas.service" <<EOF
[D-BUS Service]
Name=dev.pedro.Notas
Exec=/usr/bin/python3 $APP --gapplication-service
EOF

echo "Instalado. Precisa de: python3-gi, GTK 4, libadwaita (e, para a lateral presa à borda, gir1.2-gtk4layershell-1.0)."
echo "Atalhos sugeridos (configure no seu ambiente):"
echo "  Super+N        gapplication action dev.pedro.Notas lateral"
echo "  Super+Shift+N  gapplication action dev.pedro.Notas janela"
echo "  Super+Shift+T  gapplication action dev.pedro.Notas lateral-tarefas"
