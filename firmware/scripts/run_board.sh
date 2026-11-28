#!/bin/sh
# Avvia Desk Panel sulla STM32MP157F-DK2 (OpenSTLinux Starter Package kernel 6.18 o Buildroot).
# Ferma Weston se attivo, disabilita il console blanking del kernel e avvia il binario su /dev/fb0.

set -e
DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
cd "$DIR"

# 1. Ferma Weston / demo ST sull'immagine Starter Package (ignora errori su Buildroot minimale)
if command -v systemctl >/dev/null 2>&1; then
    systemctl stop weston-graphical-session.service 2>/dev/null || true
    systemctl stop weston.service 2>/dev/null || true
    systemctl stop pulseaudio.service 2>/dev/null || true
fi
killall weston 2>/dev/null || true

# 2. Risveglia il framebuffer e disabilita il console blanking automatico di 10 minuti del kernel Linux
if [ -w /sys/class/graphics/fb0/blank ]; then
    echo 0 > /sys/class/graphics/fb0/blank 2>/dev/null || true
fi
if [ -w /sys/class/graphics/fbcon/cursor_blink ]; then
    echo 0 > /sys/class/graphics/fbcon/cursor_blink 2>/dev/null || true
fi
if [ -w /dev/tty1 ]; then
    printf '\033[9;0]\033[14;0]\033[?25l' > /dev/tty1 2>/dev/null || true
    if command -v setterm >/dev/null 2>&1; then
        TERM=linux setterm -blank 0 -powerdown 0 -cursor off > /dev/tty1 2>/dev/null || true
    fi
fi

chmod +x ./desk_panel
echo "[MP157] Avvio Desk Panel su /dev/fb0 (TCP/UDP :7777)..."
exec ./desk_panel "$@"
