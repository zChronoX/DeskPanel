#!/bin/bash
set -eu

EXT_DP="${BR2_EXTERNAL_DESK_PANEL_MP157_PATH:-$(cd "$(dirname "$0")/../.." && pwd)}"
DP_STAGE_DIR="${DP_STAGE_DIR:-$EXT_DP/staged_payload}"

# 1. extlinux.conf: device tree Desk Panel (pulsanti USER1/USER2 + touch, vedi dts/) e
#    rimozione splash/logo/cursore kernel. Il post-build ST mette in extlinux il device tree
#    del kernel (stm32mp157f-dk2.dtb, che resta in /boot come riserva): va sostituito col nostro.
EXTLINUX_PATH="${TARGET_DIR}/boot/extlinux/extlinux.conf"
DP_DTB="stm32mp157f-dk2-deskpanel.dtb"
if [ ! -f "${TARGET_DIR}/boot/${DP_DTB}" ]; then
    echo "ERRORE: device tree ${DP_DTB} mancante in ${TARGET_DIR}/boot" >&2
    exit 1
fi
if [ -f "$EXTLINUX_PATH" ]; then
    sed -i -e "s|^label .*|label stm32mp157f-dk2-deskpanel-buildroot|" \
           -e "s|^\([[:space:]]*devicetree\).*|\1 /boot/${DP_DTB}|" "$EXTLINUX_PATH"
    if ! grep -q "devicetree /boot/${DP_DTB}" "$EXTLINUX_PATH"; then
        echo "ERRORE: extlinux.conf senza devicetree ${DP_DTB}" >&2
        exit 1
    fi
    if ! grep -q 'logo\.nologo' "$EXTLINUX_PATH"; then
        sed -i '/^[[:space:]]*append / s/$/ quiet logo.nologo vt.global_cursor_default=0/' "$EXTLINUX_PATH"
    fi
fi

# 2. Installazione binario statico Desk Panel e script di gestione in /home/root/desk_panel
DP_DST="${TARGET_DIR}/home/root/desk_panel"
mkdir -p "$DP_DST"
for f in desk_panel run_board.sh setup_wifi.sh; do
    if [ -f "$DP_STAGE_DIR/$f" ]; then
        cp -f "$DP_STAGE_DIR/$f" "$DP_DST/$f"
    elif [ -f "$EXT_DP/../firmware/dist/$f" ]; then
        cp -f "$EXT_DP/../firmware/dist/$f" "$DP_DST/$f"
    elif [ -f "$EXT_DP/../firmware/scripts/$f" ]; then
        cp -f "$EXT_DP/../firmware/scripts/$f" "$DP_DST/$f"
    else
        echo "ERRORE: file payload mancante: $f" >&2
        exit 1
    fi
done
sed -i 's/\r$//' "$DP_DST/run_board.sh" "$DP_DST/setup_wifi.sh"

# Licenza SIL OFL 1.1 del font Google Sans Flex incluso nel binario: va distribuita con il font
mkdir -p "$DP_DST/licenses"
for cand in "$DP_STAGE_DIR/GoogleSansFlex-OFL.txt" "$EXT_DP/../assets/fonts/GoogleSansFlex/OFL.txt"; do
    if [ -f "$cand" ]; then
        cp -f "$cand" "$DP_DST/licenses/GoogleSansFlex-OFL.txt"
        chmod 0644 "$DP_DST/licenses/GoogleSansFlex-OFL.txt"
        break
    fi
done
if [ ! -f "$DP_DST/licenses/GoogleSansFlex-OFL.txt" ]; then
    echo "ERRORE: licenza OFL di Google Sans Flex mancante" >&2
    exit 1
fi
chmod 0755 "$DP_DST/desk_panel" "$DP_DST/run_board.sh" "$DP_DST/setup_wifi.sh"

# Permessi eseguibili init scripts e file di configurazione
chmod 0755 "${TARGET_DIR}/etc/init.d/S20desk-panel" \
           "${TARGET_DIR}/etc/init.d/S30usbgadget" \
           "${TARGET_DIR}/etc/init.d/S41wifi" \
           "${TARGET_DIR}/etc/init.d/S50dropbear"
sed -i 's/\r$//' "${TARGET_DIR}/etc/init.d/S20desk-panel" \
    "${TARGET_DIR}/etc/init.d/S30usbgadget" \
    "${TARGET_DIR}/etc/init.d/S41wifi" \
    "${TARGET_DIR}/etc/init.d/S50dropbear" \
    "${TARGET_DIR}/etc/default/dropbear" \
    "${TARGET_DIR}/etc/udhcpd-usb0.conf" \
    "${TARGET_DIR}/etc/network/interfaces"

# 3. Configurazione Wi-Fi facoltativa passata solo al build locale (mai committata)
# Buildroot riusa output/target tra una build e l'altra: senza SSID/password il file di una
# build precedente va tolto, altrimenti l'immagine "pubblica" conterrebbe la chiave di casa.
WPA_CONF="${TARGET_DIR}/etc/wpa_supplicant/wpa_supplicant-wlan0.conf"
if [ -z "${DP_WIFI_SSID:-}" ] || [ -z "${DP_WIFI_PSK:-}" ]; then
    rm -f "$WPA_CONF"
fi
if [ -n "${DP_WIFI_SSID:-}" ] && [ -n "${DP_WIFI_PSK:-}" ]; then
    mkdir -p "${TARGET_DIR}/etc/wpa_supplicant"
    # wpa_passphrase esiste solo sulla board, non sul PC di build: la chiave PSK
    # (PBKDF2-SHA1, 4096 iterazioni, come wpa_passphrase) si calcola con python3.
    # Nell'immagine finisce solo la chiave derivata, mai la password in chiaro.
    # Buildroot mette per primo nel PATH il suo python3 ridotto (senza OpenSSL):
    # si preferisce quello di sistema e lo script ha comunque un PBKDF2 di riserva.
    PY3=/usr/bin/python3
    [ -x "$PY3" ] || PY3=python3
    "$PY3" - "$DP_WIFI_SSID" "$DP_WIFI_PSK" > "${TARGET_DIR}/etc/wpa_supplicant/wpa_supplicant-wlan0.conf" <<'PY'
import hashlib, hmac, sys

def pbkdf2_sha1(password, salt, iterations, length):
    if hasattr(hashlib, "pbkdf2_hmac"):
        return hashlib.pbkdf2_hmac("sha1", password, salt, iterations, length)
    out = b""
    block = 1
    while len(out) < length:
        u = hmac.new(password, salt + block.to_bytes(4, "big"), hashlib.sha1).digest()
        acc = bytearray(u)
        for _ in range(iterations - 1):
            u = hmac.new(password, u, hashlib.sha1).digest()
            for i, b in enumerate(u):
                acc[i] ^= b
        out += bytes(acc)
        block += 1
    return out[:length]

ssid, psk = sys.argv[1], sys.argv[2]
if not 8 <= len(psk) <= 63:
    sys.exit("ERRORE: la password Wi-Fi deve avere da 8 a 63 caratteri")
raw = ssid.encode("utf-8")
if not (1 <= len(raw) <= 32):
    sys.exit("ERRORE: SSID Wi-Fi deve avere da 1 a 32 byte UTF-8")
key = pbkdf2_sha1(psk.encode("utf-8"), raw, 4096, 32).hex()
if raw.isascii() and ssid.isprintable() and '"' not in ssid and '\\' not in ssid:
    ssid_line = 'ssid="%s"' % ssid
else:
    ssid_line = "ssid=" + raw.hex()
print("ctrl_interface=/var/run/wpa_supplicant")
print("update_config=1")
print("network={")
print("\t" + ssid_line)
print("\tpsk=" + key)
print("}")
PY
    chmod 0600 "${TARGET_DIR}/etc/wpa_supplicant/wpa_supplicant-wlan0.conf"
fi

# 3b. Accesso SSH: spento di default nell'immagine pubblica, con password di root bloccata (*).
# Buildroot riusa output/target: si cancellano sempre flag e hash ereditati da build precedenti
# prima di applicare un eventuale -SshPassword privato.
SSH_FLAG="${TARGET_DIR}/etc/desk_panel/ssh_enabled"
SHADOW_FILE="${TARGET_DIR}/etc/shadow"
rm -f "$SSH_FLAG"
if [ ! -f "$SHADOW_FILE" ]; then
    echo "ERRORE: ${SHADOW_FILE} mancante" >&2
    exit 1
fi
PY3_SYS=/usr/bin/python3
[ -x "$PY3_SYS" ] || PY3_SYS=python3
"$PY3_SYS" - "$SHADOW_FILE" <<'PY'
import os, subprocess, sys

shadow_path = sys.argv[1]
ssh_pw = os.environ.get("DP_SSH_PASSWD", "")

if ssh_pw:
    if not (8 <= len(ssh_pw) <= 64) or ":" in ssh_pw or not all(0x20 <= ord(c) <= 0x7E for c in ssh_pw):
        sys.exit("ERRORE: la password SSH deve avere da 8 a 64 caratteri ASCII stampabili senza ':'")
    openssl_bin = "/usr/bin/openssl" if os.path.exists("/usr/bin/openssl") else "openssl"
    res = subprocess.run(
        [openssl_bin, "passwd", "-6", "-stdin"],
        input=ssh_pw.encode("ascii"),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    )
    pw_field = res.stdout.decode("ascii").strip()
    if not pw_field.startswith("$6$"):
        sys.exit("ERRORE: hash SHA-512 openssl passwd non valido")
else:
    pw_field = "*"

with open(shadow_path, "r", encoding="utf-8") as f:
    lines = f.readlines()

found_root = False
new_lines = []
for ln in lines:
    if ln.startswith("root:"):
        parts = ln.rstrip("\r\n").split(":")
        parts[1] = pw_field
        new_lines.append(":".join(parts) + "\n")
        found_root = True
    else:
        new_lines.append(ln)

if not found_root:
    sys.exit("ERRORE: utente root assente in /etc/shadow")

tmp_path = shadow_path + ".tmp"
with open(tmp_path, "w", encoding="utf-8") as f:
    f.writelines(new_lines)
os.chmod(tmp_path, 0o600)
os.replace(tmp_path, shadow_path)
PY

if [ -n "${DP_SSH_PASSWD:-}" ]; then
    mkdir -p "${TARGET_DIR}/etc/desk_panel"
    : > "$SSH_FLAG"
    chmod 0644 "$SSH_FLAG"
else
    if [ -e "$SSH_FLAG" ] || ! grep -q '^root:\*:' "$SHADOW_FILE"; then
        echo "ERRORE: verifica sicurezza SSH immagine pubblica fallita" >&2
        exit 1
    fi
fi

# 4. Firmware Wi-Fi Broadcom / Murata 1DX per STM32MP157F-DK2
BRCM_DIR="${TARGET_DIR}/lib/firmware/brcm"
mkdir -p "$BRCM_DIR"

if [ ! -e "$BRCM_DIR/brcmfmac43430-sdio.bin" ]; then
    for cand in \
        "$BRCM_DIR/brcmfmac43430a1-sdio.bin" \
        "${TARGET_DIR}/lib/firmware/cypress/cyfmac43430-sdio.bin"
    do
        if [ -e "$cand" ]; then
            cp -f "$cand" "$BRCM_DIR/brcmfmac43430-sdio.bin"
            break
        fi
    done
fi

if [ ! -e "$BRCM_DIR/brcmfmac43430-sdio.txt" ]; then
    for cand in \
        "${BR2_EXTERNAL_ST_PATH}/board/stmicroelectronics/stm32mp1/overlay-demo/lib/firmware/brcm/brcmfmac43430-sdio.txt" \
        "${TARGET_DIR}/lib/firmware/cypress/cyfmac43430-sdio.1DX.txt" \
        "$BRCM_DIR/brcmfmac43430-sdio.1DX.txt"
    do
        if [ -e "$cand" ]; then
            cp -f "$cand" "$BRCM_DIR/brcmfmac43430-sdio.txt"
            break
        fi
    done
fi

if [ ! -e "$BRCM_DIR/brcmfmac43430-sdio.clm_blob" ]; then
    for cand in \
        "${TARGET_DIR}/lib/firmware/cypress/cyfmac43430-sdio.1DX.clm_blob" \
        "$BRCM_DIR/brcmfmac43430-sdio.1DX.clm_blob"
    do
        if [ -e "$cand" ]; then
            cp -f "$cand" "$BRCM_DIR/brcmfmac43430-sdio.clm_blob"
            break
        fi
    done
fi

for board in stm32mp157f-dk2 stm32mp157d-dk1; do
    [ -e "$BRCM_DIR/brcmfmac43430-sdio.bin" ] && ln -sf brcmfmac43430-sdio.bin "$BRCM_DIR/brcmfmac43430-sdio.st,${board}.bin"
    [ -e "$BRCM_DIR/brcmfmac43430-sdio.bin" ] && ln -sf brcmfmac43430-sdio.bin "$BRCM_DIR/brcmfmac43430-sdio.st,${board}-mx.bin"
    [ -e "$BRCM_DIR/brcmfmac43430-sdio.txt" ] && ln -sf brcmfmac43430-sdio.txt "$BRCM_DIR/brcmfmac43430-sdio.st,${board}.txt"
    [ -e "$BRCM_DIR/brcmfmac43430-sdio.txt" ] && ln -sf brcmfmac43430-sdio.txt "$BRCM_DIR/brcmfmac43430-sdio.st,${board}-mx.txt"
    [ -e "$BRCM_DIR/brcmfmac43430-sdio.clm_blob" ] && ln -sf brcmfmac43430-sdio.clm_blob "$BRCM_DIR/brcmfmac43430-sdio.st,${board}.clm_blob"
    [ -e "$BRCM_DIR/brcmfmac43430-sdio.clm_blob" ] && ln -sf brcmfmac43430-sdio.clm_blob "$BRCM_DIR/brcmfmac43430-sdio.st,${board}-mx.clm_blob"
done

if [ ! -e "$BRCM_DIR/brcmfmac43430-sdio.bin" ] || [ ! -e "$BRCM_DIR/brcmfmac43430-sdio.st,stm32mp157f-dk2.txt" ]; then
    echo "ERRORE: firmware Wi-Fi BCM43430 / NVRAM mancante in $BRCM_DIR" >&2
    ls -la "$BRCM_DIR" >&2 || true
    exit 1
fi
