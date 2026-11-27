#!/bin/sh
# Avvia Desk Panel sulla STM32MP157F-DK2 (OpenSTLinux Starter Package o Buildroot).
# Ferma Weston se attivo per liberare il framebuffer /dev/fb0 e il touch capacitivo.

set -e
DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
cd "$DIR"

# Ferma Weston / demo ST sull'immagine Starter Package (ignora errori su Buildroot minimale)
if command -v systemctl >/dev/null 2>&1; then
    systemctl stop weston-graphical-session.service 2>/dev/null || true
    systemctl stop weston.service 2>/dev/null || true
    systemctl stop pulseaudio.service 2>/dev/null || true
fi
killall weston 2>/dev/null || true

# Nasconde il cursore lampeggiante della console Linux su tty1
if [ -w /sys/class/graphics/fbcon/cursor_blink ]; then
    echo 0 > /sys/class/graphics/fbcon/cursor_blink || true
fi

chmod +x ./desk_panel
echo "[MP157] Avvio Desk Panel su /dev/fb0 (TCP :7777)..."
exec ./desk_panel "$@"
