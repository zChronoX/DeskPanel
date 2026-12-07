#include "board_setup.h"
#include "protocol.h"
#include "ui_cover.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Stub minimi per collegare protocol.c e board_setup.c senza l'intero display LVGL */
void dp_cover_store_jpeg_b64(int art_id, const char *b64, size_t b64_len)
{
    (void)art_id;
    (void)b64;
    (void)b64_len;
}

bool dp_net_send_cmd(const char *json_cmd)
{
    (void)json_cmd;
    return true;
}

bool dp_net_send_cmd_all(const char *json_cmd)
{
    (void)json_cmd;
    return true;
}

static char g_last_reply[4096];
static int  g_reply_count = 0;

static bool capture_reply(const char *json_cmd)
{
    snprintf(g_last_reply, sizeof(g_last_reply), "%s", json_cmd ? json_cmd : "");
    g_reply_count++;
    return true;
}

static void reset_capture(int os_mode)
{
    g_last_reply[0] = '\0';
    g_reply_count   = 0;
    dp_board_setup_set_test_hooks(capture_reply, os_mode);
}

#define CHECK(cond, msg)                                                        \
    do {                                                                        \
        if (!(cond)) {                                                          \
            fprintf(stderr, "FALLITO [%s:%d]: %s\n", __FILE__, __LINE__, msg);  \
            return 1;                                                           \
        }                                                                       \
    } while (0)

static int test_validation(void)
{
    /* SSID validi */
    CHECK(dp_validate_wifi_ssid("A"), "SSID 1 byte valido");
    CHECK(dp_validate_wifi_ssid("Powerline 1"), "SSID con spazio valido");
    CHECK(dp_validate_wifi_ssid("12345678901234567890123456789012"), "SSID 32 byte esatti valido");
    CHECK(dp_validate_wifi_ssid("Rete-Caffè-2.4G"), "SSID UTF-8 accentato valido");

    /* SSID non validi */
    CHECK(!dp_validate_wifi_ssid(NULL), "SSID NULL rifiutato");
    CHECK(!dp_validate_wifi_ssid(""), "SSID vuoto rifiutato");
    CHECK(!dp_validate_wifi_ssid("123456789012345678901234567890123"), "SSID 33 byte rifiutato");
    CHECK(!dp_validate_wifi_ssid("Rete\"Virgolette"), "SSID con virgolette rifiutato");
    CHECK(!dp_validate_wifi_ssid("Rete\nNuovaRiga"), "SSID con \\n rifiutato");
    CHECK(!dp_validate_wifi_ssid("Rete\rCarriage"), "SSID con \\r rifiutato");
    CHECK(!dp_validate_wifi_ssid("Rete\tTab"), "SSID con \\t rifiutato");
    CHECK(!dp_validate_wifi_ssid("Rete\x7F" "Del"), "SSID con DEL rifiutato");
    CHECK(!dp_validate_wifi_ssid("Rete\xC2\x85" "CtrlC1"), "SSID con controllo C1 rifiutato");
    CHECK(!dp_validate_wifi_ssid("Invalid\xFF" "UTF8"), "SSID UTF-8 0xFF rifiutato");
    CHECK(!dp_validate_wifi_ssid("\xC0\xAF"), "SSID UTF-8 overlong rifiutato");
    CHECK(!dp_validate_wifi_ssid("\xED\xA0\x80"), "SSID UTF-16 surrogate rifiutato");
    CHECK(!dp_validate_wifi_ssid("Troncato\xE2\x82"), "SSID UTF-8 troncato rifiutato");

    /* Password Wi-Fi */
    CHECK(!dp_validate_wifi_psk(NULL), "PSK NULL rifiutata");
    CHECK(!dp_validate_wifi_psk("1234567"), "PSK 7 caratteri rifiutata");
    CHECK(dp_validate_wifi_psk("12345678"), "PSK 8 caratteri valida");
    CHECK(dp_validate_wifi_psk("AbCd!@#$%^&*()_+-=[]{}|;':\",./<>?`~\\ 123"), "PSK simboli ASCII valida");
    char psk63[64];
    memset(psk63, 'x', 63);
    psk63[63] = '\0';
    CHECK(dp_validate_wifi_psk(psk63), "PSK 63 caratteri valida");
    char psk64[65];
    memset(psk64, 'x', 64);
    psk64[64] = '\0';
    CHECK(!dp_validate_wifi_psk(psk64), "PSK 64 caratteri rifiutata");
    CHECK(!dp_validate_wifi_psk("pass\nword123"), "PSK con \\n rifiutata");
    CHECK(!dp_validate_wifi_psk("passwörd123"), "PSK non-ASCII rifiutata");

    /* Password SSH */
    CHECK(!dp_validate_ssh_password(NULL), "SSH NULL rifiutata");
    CHECK(!dp_validate_ssh_password("1234567"), "SSH 7 caratteri rifiutata");
    CHECK(dp_validate_ssh_password("12345678"), "SSH 8 caratteri valida");
    CHECK(dp_validate_ssh_password(psk64), "SSH 64 caratteri valida");
    char ssh65[66];
    memset(ssh65, 'z', 65);
    ssh65[65] = '\0';
    CHECK(!dp_validate_ssh_password(ssh65), "SSH 65 caratteri rifiutata");
    CHECK(!dp_validate_ssh_password("root:colon123"), "SSH con ':' rifiutata");
    CHECK(!dp_validate_ssh_password("ssh\rpass123"), "SSH con \\r rifiutata");
    CHECK(!dp_validate_ssh_password("ssh€pass123"), "SSH non-ASCII rifiutata");

    return 0;
}

static int test_pbkdf2_ieee_80211i(void)
{
    char hex[65];

    /* Vettori di test ufficiali IEEE Std 802.11i-2004 Annex H.4.3 */
    dp_pbkdf2_sha1_wpa("password", "IEEE", hex);
    CHECK(strcmp(hex, "f42c6fc52df0ebef9ebb4b90b38a5f902e83fe1b135a70e23aed762e9710a12e") == 0,
          "Vettore IEEE 802.11i #1 (password / IEEE)");

    dp_pbkdf2_sha1_wpa("ThisIsAPassword", "ThisIsASSID", hex);
    CHECK(strcmp(hex, "0dc0d6eb90555ed6419756b9a15ec3e3209b63df707dd508d14581f8982721af") == 0,
          "Vettore IEEE 802.11i #2 (ThisIsAPassword / ThisIsASSID)");

    dp_pbkdf2_sha1_wpa("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                       "ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ", hex);
    CHECK(strcmp(hex, "becb93866bb8c3832cb777c2f559807c8c59afcb6eae734885001300a981cc62") == 0,
          "Vettore IEEE 802.11i #3 (32x 'a' / 32x 'Z')");

    char conf[256];
    int n = dp_format_wpa_conf("IEEE", hex, conf, sizeof(conf));
    CHECK(n > 0, "Formato wpa_supplicant ASCII riuscito");
    CHECK(strstr(conf, "ssid=\"IEEE\"") != NULL, "SSID ASCII quotato in wpa_supplicant.conf");
    CHECK(strstr(conf, "psk=becb93866bb8c3832cb777c2f559807c8c59afcb6eae734885001300a981cc62") != NULL,
          "Chiave PSK esadecimale presente");
    CHECK(strstr(conf, "\"password\"") == NULL, "Nessuna password in chiaro nel file");

    int n2 = dp_format_wpa_conf("Caffè", hex, conf, sizeof(conf));
    CHECK(n2 > 0, "Formato wpa_supplicant UTF-8 riuscito");
    CHECK(strstr(conf, "ssid=43616666c3a8") != NULL, "SSID UTF-8 codificato in esadecimale");

    return 0;
}

static int test_authorization_and_commands(void)
{
    /* 1. Rifiuto dei tre comandi via Wi-Fi senza codice di sicurezza impostato */
    reset_capture(1);
    CHECK(dp_board_setup_handle_line("{\"cmd\":\"wifi_scan\"}", "", false),
          "wifi_scan riconosciuto");
    CHECK(g_reply_count == 1 && strstr(g_last_reply, "\"cmd\":\"wifi_scan_result\"") != NULL &&
          strstr(g_last_reply, "\"state\":\"error\"") != NULL,
          "wifi_scan via Wi-Fi senza codice rifiutato con state:error");

    reset_capture(1);
    CHECK(dp_board_setup_handle_line("{\"cmd\":\"set_wifi\",\"ssid\":\"Home\",\"psk\":\"12345678\"}", "", false),
          "set_wifi riconosciuto");
    CHECK(g_reply_count == 1 && strstr(g_last_reply, "\"cmd\":\"wifi_status\"") != NULL &&
          strstr(g_last_reply, "\"state\":\"error\"") != NULL,
          "set_wifi via Wi-Fi senza codice rifiutato con state:error");

    reset_capture(1);
    CHECK(dp_board_setup_handle_line("{\"cmd\":\"set_ssh\",\"enabled\":true,\"password\":\"StrongPass99\"}", "", false),
          "set_ssh riconosciuto");
    CHECK(g_reply_count == 1 && strstr(g_last_reply, "\"cmd\":\"ssh_status\"") != NULL &&
          strstr(g_last_reply, "\"state\":\"error\"") != NULL,
          "set_ssh via Wi-Fi senza codice rifiutato con state:error");

    /* 2. Rifiuto via Wi-Fi quando il codice e' impostato ma errato o mancante */
    reset_capture(1);
    dp_board_setup_handle_line("{\"cmd\":\"set_ssh\",\"token\":\"WRONG\",\"enabled\":false}", "DP-GOODTOKEN123", false);
    CHECK(strstr(g_last_reply, "\"state\":\"error\"") != NULL,
          "set_ssh con token errato rifiutato");

    /* 3. Accettazione via Wi-Fi quando il codice di sicurezza e' impostato e corretto */
    reset_capture(1);
    dp_board_setup_handle_line("{\"cmd\":\"wifi_scan\",\"token\":\"DP-GOODTOKEN123\"}", "DP-GOODTOKEN123", false);
    CHECK(strstr(g_last_reply, "\"state\":\"ok\"") != NULL,
          "wifi_scan con token valido accettato");

    reset_capture(1);
    dp_board_setup_handle_line("{\"cmd\":\"set_ssh\",\"token\":\"DP-GOODTOKEN123\",\"enabled\":false}",
                               "DP-GOODTOKEN123", false);
    CHECK(strstr(g_last_reply, "\"state\":\"ok\"") != NULL && strstr(g_last_reply, "\"enabled\":false") != NULL,
          "set_ssh con token valido accettato");

    /* 4. Accettazione via cavo USB (usb0) anche senza codice di sicurezza */
    reset_capture(1);
    dp_board_setup_handle_line("{\"cmd\":\"wifi_scan\"}", "", true);
    CHECK(strstr(g_last_reply, "\"state\":\"ok\"") != NULL,
          "wifi_scan via usb0 senza codice accettato");

    reset_capture(1);
    dp_board_setup_handle_line("{\"cmd\":\"set_wifi\",\"ssid\":\"Home\",\"psk\":\"ValidPass123\"}", "", true);
    CHECK(strstr(g_last_reply, "\"state\":\"connecting\"") != NULL,
          "set_wifi via usb0 senza codice accettato");

    /* 5. Tentativo di injection JSON con \\n dentro SSID anche via usb0 -> rifiutato */
    reset_capture(1);
    dp_board_setup_handle_line("{\"cmd\":\"set_wifi\",\"ssid\":\"Evil\\nLine\",\"psk\":\"ValidPass123\"}", "", true);
    CHECK(strstr(g_last_reply, "\"state\":\"error\"") != NULL &&
          strstr(g_last_reply, "\"reason\":\"invalid_ssid\"") != NULL,
          "SSID con newline JSON escapato rifiutato");

    /* 6. Su OpenSTLinux tutti e tre rispondono state:unsupported */
    reset_capture(2);
    dp_board_setup_handle_line("{\"cmd\":\"wifi_scan\"}", "", true);
    CHECK(strstr(g_last_reply, "\"state\":\"unsupported\"") != NULL,
          "wifi_scan su OpenSTLinux risponde unsupported");

    reset_capture(2);
    dp_board_setup_handle_line("{\"cmd\":\"set_wifi\",\"ssid\":\"Home\",\"psk\":\"ValidPass123\"}", "", true);
    CHECK(strstr(g_last_reply, "\"state\":\"unsupported\"") != NULL,
          "set_wifi su OpenSTLinux risponde unsupported");

    reset_capture(2);
    dp_board_setup_handle_line("{\"cmd\":\"set_ssh\",\"enabled\":true,\"password\":\"ValidPass123\"}", "", true);
    CHECK(strstr(g_last_reply, "\"state\":\"unsupported\"") != NULL,
          "set_ssh su OpenSTLinux risponde unsupported");

    dp_board_setup_set_test_hooks(NULL, 0);
    return 0;
}

static int test_iw_scan_parser(void)
{
    const char *sample =
        "BSS 11:22:33:44:55:01(on wlan0)\n"
        "\tfreq: 2412\n"
        "\tsignal: -72.00 dBm\n"
        "\tcapability: ESS Privacy ShortSlotTime\n"
        "\tSSID: MeshCasa\n"
        "\tRSN:\t * Version: 1\n"
        "BSS 11:22:33:44:55:02(on wlan0)\n"
        "\tfreq: 2462\n"
        "\tsignal: -47.50 dBm\n"
        "\tcapability: ESS Privacy\n"
        "\tSSID: MeshCasa\n"
        "\tRSN:\t * Version: 1\n"
        "BSS 11:22:33:44:55:03(on wlan0)\n"
        "\tfreq: 5180\n"
        "\tsignal: -35.00 dBm\n"
        "\tSSID: Rete5GHzIgnorata\n"
        "BSS 11:22:33:44:55:04(on wlan0)\n"
        "\tfreq: 2437\n"
        "\tsignal: -61.00 dBm\n"
        "\tcapability: ESS ShortPreamble\n"
        "\tSSID: Bar\\xc3\\xa8\n"
        "BSS 11:22:33:44:55:05(on wlan0)\n"
        "\tfreq: 2412\n"
        "\tsignal: -40.00 dBm\n"
        "\tSSID: \n";

    dp_wifi_net_t nets[DP_WIFI_SCAN_MAX];
    int n = dp_parse_iw_scan_output(sample, nets, DP_WIFI_SCAN_MAX);
    CHECK(n == 2, "2 reti valide 2,4 GHz estratte (duplicati uniti, 5 GHz e nascoste escluse)");
    CHECK(strcmp(nets[0].ssid, "MeshCasa") == 0 && nets[0].dbm == -48 && nets[0].secure,
          "MeshCasa ordinata per prima col segnale migliore (-48 dBm, protetta)");
    CHECK(strcmp(nets[1].ssid, "Barè") == 0 && nets[1].dbm == -61 && !nets[1].secure,
          "SSID UTF-8 escapato da iw decodificato e rete aperta rilevata");

    return 0;
}

int main(void)
{
    if (test_validation() != 0) return 1;
    if (test_pbkdf2_ieee_80211i() != 0) return 1;
    if (test_authorization_and_commands() != 0) return 1;
    if (test_iw_scan_parser() != 0) return 1;
    printf("[OK] test_board_setup: tutti i test superati.\n");
    return 0;
}
