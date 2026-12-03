#!/bin/sh
# Avvia Desk Panel sulla STM32MP157F-DK2 (OpenSTLinux Starter Package kernel 6.18 o Buildroot).
# Ferma Weston se attivo, disabilita il console blanking del kernel e avvia il binario (DRM/KMS, o /dev/fb0 se presente).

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
# Lo splash di avvio di ST (psplash) e un'eventuale altra istanza del Desk Panel tengono occupato
# il display DRM: vanno chiusi, altrimenti il nostro binario non riesce a prenderlo
if command -v systemctl >/dev/null 2>&1; then
    for u in $(systemctl list-units --all --plain --no-legend 'psplash*' 2>/dev/null | awk '{print $1}'); do
        systemctl stop "$u" 2>/dev/null || true
    done
fi
killall psplash-drm psplash 2>/dev/null || true
for pid in $(pidof desk_panel 2>/dev/null); do
    kill "$pid" 2>/dev/null || true
done
# Lascia a Weston il tempo di rilasciare il display DRM prima di aprirlo noi
sleep 1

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
echo "[MP157] Avvio Desk Panel (DRM/KMS, TCP/UDP :7777)..."
exec ./desk_panel "$@"
