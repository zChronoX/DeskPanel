#ifndef DP_BOARD_SETUP_H
#define DP_BOARD_SETUP_H

#include <stdbool.h>
#include <stddef.h>

#define DP_WIFI_SCAN_MAX 20

typedef struct {
    char ssid[33];
    int  dbm;
    bool secure;
} dp_wifi_net_t;

typedef bool (*dp_setup_send_fn_t)(const char *json_cmd);

/**
 * Verifica che una sequenza di byte sia UTF-8 valido secondo RFC 3629
 * (rifiuta sequenze sovralunghe, surrogati UTF-16 e codepoint > U+10FFFF).
 */
bool dp_utf8_is_valid(const char *s, size_t len);

/**
 * Valida un SSID Wi-Fi: 1..32 byte UTF-8 validi, senza caratteri di controllo
 * (ASCII < 0x20, 0x7F, C1 U+0080..U+009F) e senza virgolette '"'.
 */
bool dp_validate_wifi_ssid(const char *ssid);

/**
 * Valida una password Wi-Fi WPA/WPA2-PSK: 8..63 caratteri ASCII stampabili (0x20..0x7E).
 */
bool dp_validate_wifi_psk(const char *psk);

/**
 * Valida una password SSH di root: 8..64 caratteri ASCII stampabili (0x20..0x7E), senza ':'.
 */
bool dp_validate_ssh_password(const char *password);

/**
 * Calcola la chiave PSK WPA2 (PBKDF2-HMAC-SHA1, 4096 iterazioni, 32 byte = 64 cifre esadecimali).
 */
void dp_pbkdf2_sha1_wpa(const char *psk, const char *ssid, char out_hex[65]);

/**
 * Genera il contenuto di wpa_supplicant-wlan0.conf usando solo la chiave PSK derivata.
 * Restituisce il numero di byte scritti (> 0) oppure -1 in caso di errore.
 */
int dp_format_wpa_conf(const char *ssid, const char psk_hex[65], char *out, size_t cap);

/**
 * Estrae, unisce i duplicati (tenendo il segnale migliore) e ordina per potenza decrescente
 * fino a max_nets reti a 2,4 GHz dall'output testuale di `iw dev wlan0 scan`.
 */
int dp_parse_iw_scan_output(const char *text, dp_wifi_net_t *out, int max_nets);

/**
 * Regola di autorizzazione per wifi_scan, set_wifi e set_ssh:
 * consentito solo via cavo fisico USB (usb0) oppure con codice di sicurezza impostato e corretto.
 */
bool dp_setup_is_authorized(bool via_usb, const char *req_token, const char *cmd_token);

/**
 * Hook opzionali per i test su host (cattura delle risposte JSON e simulazione OS:
 * force_os_mode: 0 = reale, 1 = Buildroot simulato, 2 = OpenSTLinux simulato).
 */
void dp_board_setup_set_test_hooks(dp_setup_send_fn_t send_fn, int force_os_mode);

/**
 * Gestisce i comandi PC -> board `wifi_scan`, `set_wifi`, `set_ssh`.
 * Restituisce true se la riga era uno dei tre comandi (gia' gestita).
 */
bool dp_board_setup_handle_line(const char *line, const char *req_token, bool via_usb);

#endif /* DP_BOARD_SETUP_H */
