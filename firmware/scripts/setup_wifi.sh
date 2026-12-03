#!/bin/sh
# Configura il Wi-Fi 2.4 GHz sulla STM32MP157F-DK2 (OpenSTLinux / systemd-networkd + wpa_supplicant)
# Uso: ./setup_wifi.sh "NOME_RETE_WIFI" "PASSWORD_WIFI"

set -e

if [ "$#" -lt 2 ]; then
    echo "Uso: $0 \"SSID_WIFI_2.4GHZ\" \"PASSWORD_WIFI\""
    exit 1
fi

SSID="$1"
PSK="$2"

mkdir -p /etc/wpa_supplicant /etc/systemd/network

wpa_passphrase "$SSID" "$PSK" > /etc/wpa_supplicant/wpa_supplicant-wlan0.conf
chmod 600 /etc/wpa_supplicant/wpa_supplicant-wlan0.conf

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

echo "[wifi] Attesa indirizzo IP su wlan0..."
sleep 4
ip -4 addr show wlan0 || true
echo "[wifi] Configurazione completata! L'agent Rust su PC trovera' la board automaticamente via UDP :7777."
