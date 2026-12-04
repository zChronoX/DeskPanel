#!/bin/sh
# Configura il Wi-Fi 2.4 GHz sulla STM32MP157F-DK2 (OpenSTLinux systemd oppure Buildroot BusyBox init)
# Uso: ./setup_wifi.sh "NOME_RETE_WIFI" "PASSWORD_WIFI"

set -e

if [ "$#" -lt 2 ]; then
    echo "Uso: $0 \"SSID_WIFI_2.4GHZ\" \"PASSWORD_WIFI\""
    exit 1
fi

SSID="$1"
PSK="$2"

mkdir -p /etc/wpa_supplicant

{
    echo "ctrl_interface=/var/run/wpa_supplicant"
    echo "update_config=1"
    wpa_passphrase "$SSID" "$PSK" | grep -v '^[[:space:]]*#psk='
} > /etc/wpa_supplicant/wpa_supplicant-wlan0.conf
chmod 600 /etc/wpa_supplicant/wpa_supplicant-wlan0.conf

if command -v systemctl >/dev/null 2>&1; then
    mkdir -p /etc/systemd/network
    cat > /etc/systemd/network/25-wlan0.network << 'EOF'
[Match]
Name=wlan0

[Network]
DHCP=ipv4

[DHCPv4]
RouteMetric=20
EOF

    # Chiude un eventuale wpa_supplicant avviato a mano (es. durante il primo setup da console)
    killall wpa_supplicant 2>/dev/null || true
    sleep 1

    systemctl enable wpa_supplicant@wlan0.service
    systemctl restart wpa_supplicant@wlan0.service
    systemctl restart systemd-networkd
else
    if [ -x /etc/init.d/S41wifi ]; then
        /etc/init.d/S41wifi restart
    else
        killall wpa_supplicant 2>/dev/null || true
        killall udhcpc 2>/dev/null || true
        rfkill unblock all 2>/dev/null || true
        ip link set wlan0 up 2>/dev/null || ifconfig wlan0 up 2>/dev/null || true
        wpa_supplicant -B -i wlan0 -c /etc/wpa_supplicant/wpa_supplicant-wlan0.conf
        udhcpc -b -R -i wlan0 -x hostname:"$(hostname)" -p /run/udhcpc.wlan0.pid
    fi
fi

echo "[wifi] Attesa indirizzo IP su wlan0..."
sleep 4
ip -4 addr show wlan0 2>/dev/null || ifconfig wlan0 2>/dev/null || true
echo "[wifi] Configurazione completata! L'agent Rust su PC trovera' la board automaticamente via UDP :7777."
