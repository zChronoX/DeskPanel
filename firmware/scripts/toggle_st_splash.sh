#!/bin/sh
# Rimozione/ripristino reversibile di splash e logo ST su OpenSTLinux (STM32MP157F-DK2).
# Ogni passo e' separato e salvato con copia .bak per tornare indietro in qualsiasi momento.

set -eu

STATE_DIR="/home/root/desk_panel/splash_backup"
mkdir -p "$STATE_DIR"

usage() {
    cat <<'EOF'
Uso: toggle_st_splash.sh <opzione>
  --status         Mostra unita' splash systemd, immagini U-Boot in /boot ed extlinux.conf
  --hide           Esegue in sequenza step1, step2, step3 e mostra lo stato (reversibile)
  --step1-psplash  Disabilita le unita' psplash di systemd (salva elenco per --restore)
  --step2-uboot    Rinomina /boot/splash*.bmp in .bmp.bak
  --step3-kernel   Aggiunge logo.nologo vt.global_cursor_default=0 a /boot/*/extlinux.conf (crea .bak)
  --restore        Ripristina psplash, U-Boot splash e extlinux.conf originali
EOF
}

find_extlinux() {
    find /boot -maxdepth 3 -name 'extlinux.conf' -type f 2>/dev/null
}

case "${1:-}" in
    status|--status)
        echo "=== Unita' splash systemd ==="
        systemctl list-unit-files '*splash*' --no-pager 2>/dev/null || true
        echo "=== File splash in /boot ==="
        ls -la /boot/splash* 2>/dev/null || echo "(nessun file /boot/splash*)"
        echo "=== extlinux.conf ==="
        for f in $(find_extlinux); do
            echo "--- $f ---"
            grep -n 'APPEND' "$f" || true
        done
        ;;
    --step1-psplash)
        units="$(systemctl list-unit-files '*splash*' --state=enabled --plain --no-legend 2>/dev/null | awk '{print $1}')"
        if [ -n "$units" ]; then
            printf '%s\n' "$units" > "$STATE_DIR/psplash_units.txt"
            for u in $units; do
                echo "Disabilito $u..."
                systemctl disable --now "$u" || true
            done
        else
            echo "Nessuna unita' *splash* abilitata trovata."
        fi
        ;;
    --step2-uboot)
        found=0
        for f in /boot/splash*.bmp; do
            [ -e "$f" ] || continue
            found=1
            if [ ! -e "${f}.bak" ]; then
                mv "$f" "${f}.bak"
                echo "Rinominato: $f -> ${f}.bak"
            else
                echo "Backup gia' presente per $f"
            fi
        done
        if [ "$found" -eq 0 ]; then
            echo "Nessun /boot/splash*.bmp trovato."
        fi
        ;;
    --step3-kernel)
        for f in $(find_extlinux); do
            bname="$(basename "$f")"
            bkp="$STATE_DIR/${bname}.bak"
            if [ ! -e "$bkp" ]; then
                cp "$f" "$bkp"
                echo "$f" > "$STATE_DIR/extlinux_path.txt"
                echo "Backup salvato in $bkp"
            fi
            if grep -q 'logo\.nologo' "$f"; then
                echo "logo.nologo gia' presente in $f"
            else
                sed -i '/^[[:space:]]*APPEND / s/$/ logo.nologo vt.global_cursor_default=0/' "$f"
                echo "Aggiornata riga APPEND in $f:"
                grep -n 'APPEND' "$f" || true
            fi
        done
        ;;
    hide|--hide)
        "$0" --step1-psplash
        "$0" --step2-uboot
        "$0" --step3-kernel
        "$0" --status
        ;;
    restore|--restore)
        if [ -f "$STATE_DIR/extlinux_path.txt" ]; then
            orig="$(cat "$STATE_DIR/extlinux_path.txt")"
            bkp="$STATE_DIR/$(basename "$orig").bak"
            if [ -f "$bkp" ] && [ -f "$orig" ]; then
                cp "$bkp" "$orig"
                echo "Ripristinato $orig"
            fi
        fi
        for f in /boot/splash*.bmp.bak; do
            [ -e "$f" ] || continue
            mv "$f" "${f%.bak}"
            echo "Ripristinato ${f%.bak}"
        done
        if [ -f "$STATE_DIR/psplash_units.txt" ]; then
            while IFS= read -r u; do
                [ -n "$u" ] || continue
                systemctl enable "$u" || true
                echo "Riabilitato $u"
            done < "$STATE_DIR/psplash_units.txt"
        fi
        ;;
    *)
        usage
        exit 1
        ;;
esac
