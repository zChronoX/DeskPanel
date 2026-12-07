#ifndef _WIN32
    #ifndef _DEFAULT_SOURCE
        #define _DEFAULT_SOURCE
    #endif
#else
    #ifndef WIN32_LEAN_AND_MEAN
        #define WIN32_LEAN_AND_MEAN
    #endif
    #include <winsock2.h>
    #include <ws2tcpip.h>
    typedef SOCKET test_sock_t;
    #define TEST_INVALID INVALID_SOCKET
    #define test_close(s) closesocket(s)
    #define test_sleep_ms(ms) Sleep(ms)
#endif

#include "net_rx.h"
#include "protocol.h"
#include "settings.h"
#include "ui_cover.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef _WIN32
    #include <arpa/inet.h>
    #include <netinet/in.h>
    #include <sys/select.h>
    #include <sys/socket.h>
    #include <unistd.h>
    typedef int test_sock_t;
    #define TEST_INVALID (-1)
    #define test_close(s) close(s)
    #define test_sleep_ms(ms) usleep((useconds_t)(ms) * 1000u)
#endif

static int g_failures = 0;

#define TEST_ASSERT(cond)                                                              \
    do {                                                                               \
        if (!(cond)) {                                                                 \
            fprintf(stderr, "[FAIL] %s:%d: assertion failed: %s\n", __FILE__, __LINE__, #cond); \
            g_failures++;                                                              \
        }                                                                              \
    } while (0)

/* Stub minimi per collegare protocol.c e net_rx.c senza LVGL */
void dp_cover_store_jpeg_b64(int art_id, const char *b64, size_t b64_len)
{
    (void)art_id;
    (void)b64;
    (void)b64_len;
}

uint32_t lv_tick_get(void)
{
    return 1000u;
}

static test_sock_t connect_loopback(uint16_t port)
{
    test_sock_t s = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (s == TEST_INVALID) {
        return TEST_INVALID;
    }
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family      = AF_INET;
    addr.sin_port        = htons(port);
    addr.sin_addr.s_addr = inet_addr("127.0.0.1");
    if (connect(s, (struct sockaddr *)&addr, sizeof(addr)) != 0) {
        test_close(s);
        return TEST_INVALID;
    }
    return s;
}

static bool send_str(test_sock_t s, const char *txt)
{
    int len = (int)strlen(txt);
    int off = 0;
    while (off < len) {
        int n = send(s, txt + off, len - off, 0);
        if (n <= 0) {
            return false;
        }
        off += n;
    }
    return true;
}

static int recv_with_timeout(test_sock_t s, char *buf, size_t cap, int timeout_ms)
{
    fd_set rfds;
    FD_ZERO(&rfds);
    FD_SET(s, &rfds);
    struct timeval tv;
    tv.tv_sec  = timeout_ms / 1000;
    tv.tv_usec = (timeout_ms % 1000) * 1000;
    int r = select((int)(s + 1), &rfds, NULL, NULL, &tv);
    if (r <= 0) {
        return 0;
    }
    int n = recv(s, buf, (int)cap - 1, 0);
    if (n > 0) {
        buf[n] = '\0';
        return n;
    }
    return n; /* -1 error or 0 EOF */
}

/* true se la board chiude la connessione entro timeout_ms (recv() == 0) */
static bool wait_closed_by_board(test_sock_t s, int timeout_ms)
{
    char tmp[256];
    for (int waited = 0; waited < timeout_ms; waited += 100) {
        fd_set rfds;
        FD_ZERO(&rfds);
        FD_SET(s, &rfds);
        struct timeval tv = {0, 100000};
        int r = select((int)(s + 1), &rfds, NULL, NULL, &tv);
        if (r > 0) {
            int n = recv(s, tmp, (int)sizeof(tmp), 0);
            if (n <= 0) {
                return true;
            }
        }
    }
    return false;
}

static bool wait_for_multi(int expected_cnt, const char *expected_active, dp_net_multi_state_t *out)
{
    for (int i = 0; i < 60; i++) {
        dp_net_rx_poll_multi(out);
        if (out->connected_count == expected_cnt &&
            (!expected_active || strcmp(out->active_host, expected_active) == 0)) {
            return true;
        }
        test_sleep_ms(25);
    }
    return false;
}

int main(void)
{
    dp_settings_init();
    uint16_t port = 17791;
    TEST_ASSERT(dp_net_rx_start(port));

    /* 1. Connessione primo agent: DESKTOP-PRO */
    test_sock_t a = connect_loopback(port);
    TEST_ASSERT(a != TEST_INVALID);
    TEST_ASSERT(send_str(a, "{\"v\":1,\"host\":\"DESKTOP-PRO\",\"idle_s\":120,\"cpu\":{\"load\":15.0},\"ram\":{\"used_pct\":40.0,\"used_gb\":12.0,\"total_gb\":32.0},\"net\":{\"up_kbps\":10.0,\"down_kbps\":50.0,\"ping_loss\":false},\"disk\":{}}\n"));

    dp_net_multi_state_t ms;
    TEST_ASSERT(wait_for_multi(1, "DESKTOP-PRO", &ms));

    dp_metrics_t m;
    bool conn = false;
    bool just_conn = false;
    TEST_ASSERT(dp_net_rx_poll(&m, &conn, &just_conn));
    TEST_ASSERT(conn);
    TEST_ASSERT(strcmp(m.host, "DESKTOP-PRO") == 0);

    /* 2. Connessione secondo agent: LAPTOP-WORK con idle_s inferiore -> diventa attivo */
    test_sock_t b = connect_loopback(port);
    TEST_ASSERT(b != TEST_INVALID);
    TEST_ASSERT(send_str(b, "{\"v\":1,\"host\":\"LAPTOP-WORK\",\"idle_s\":4,\"cpu\":{\"load\":35.0},\"ram\":{\"used_pct\":50.0,\"used_gb\":8.0,\"total_gb\":16.0},\"net\":{\"up_kbps\":20.0,\"down_kbps\":80.0,\"ping_loss\":false},\"disk\":{}}\n"));
    TEST_ASSERT(wait_for_multi(2, "LAPTOP-WORK", &ms));
    TEST_ASSERT(strcmp(ms.other_host, "DESKTOP-PRO") == 0);
    TEST_ASSERT(ms.other_connected);

    /* 3. Comando board -> solo al PC attivo (LAPTOP-WORK) */
    TEST_ASSERT(dp_net_send_cmd("{\"cmd\":\"media\",\"action\":\"play_pause\"}"));
    char rbuf[512];
    TEST_ASSERT(recv_with_timeout(b, rbuf, sizeof(rbuf), 500) > 0);
    TEST_ASSERT(strstr(rbuf, "play_pause") != NULL);
    TEST_ASSERT(recv_with_timeout(a, rbuf, sizeof(rbuf), 120) == 0);

    /* 4. set_board_cfg accettato anche dallo standby (DESKTOP-PRO) */
    TEST_ASSERT(send_str(a, "{\"cmd\":\"set_board_cfg\",\"primary_pc\":\"DESKTOP-PRO\"}\n"));
    dp_board_cfg_cmd_t ccmd;
    bool got_cfg = false;
    for (int i = 0; i < 40; i++) {
        if (dp_net_rx_poll_cfg_cmd(&ccmd)) {
            got_cfg = true;
            break;
        }
        test_sleep_ms(20);
    }
    TEST_ASSERT(got_cfg && ccmd.has_primary_pc && strcmp(ccmd.primary_pc, "DESKTOP-PRO") == 0);

    /* 5. Cambio manuale -> torna a DESKTOP-PRO, i comandi vanno solo ad A */
    TEST_ASSERT(dp_net_rx_switch_active_pc());
    TEST_ASSERT(wait_for_multi(2, "DESKTOP-PRO", &ms));
    TEST_ASSERT(ms.manual_override);
    TEST_ASSERT(dp_net_send_cmd("{\"cmd\":\"shortcut\",\"id\":\"sc_1\"}"));
    TEST_ASSERT(recv_with_timeout(a, rbuf, sizeof(rbuf), 500) > 0);
    TEST_ASSERT(strstr(rbuf, "sc_1") != NULL);
    TEST_ASSERT(recv_with_timeout(b, rbuf, sizeof(rbuf), 120) == 0);

    /* 6. Terzo agent rifiutato con errore JSON max_agents */
    test_sock_t c = connect_loopback(port);
    TEST_ASSERT(c != TEST_INVALID);
    int rn = recv_with_timeout(c, rbuf, sizeof(rbuf), 800);
    TEST_ASSERT(rn > 0);
    TEST_ASSERT(strstr(rbuf, "max_agents") != NULL);
    test_close(c);

    dp_net_rx_poll_multi(&ms);
    TEST_ASSERT(ms.connected_count == 2);

    /* 7. Disconnessione di A -> fallback immediato su B */
    test_close(a);
    TEST_ASSERT(wait_for_multi(1, "LAPTOP-WORK", &ms));
    TEST_ASSERT(!ms.other_connected);

    test_close(b);
    TEST_ASSERT(wait_for_multi(0, NULL, &ms));

    /* 8. Board con codice di sicurezza: un client che non lo presenta non riceve nulla */
    static const char *TOK1 = "TOK-ABCDEF-123456";
    static const char *TOK2 = "TOK-NUOVO-654321";
    dp_net_rx_set_token(TOK1);
    test_sock_t x = connect_loopback(port);
    TEST_ASSERT(x != TEST_INVALID);
    test_sleep_ms(200);
    (void)dp_net_send_cmd_all("{\"cmd\":\"board_state\",\"token\":\"TOK-ABCDEF-123456\"}");
    (void)dp_net_send_cmd("{\"cmd\":\"media\",\"action\":\"next\",\"token\":\"TOK-ABCDEF-123456\"}");
    TEST_ASSERT(recv_with_timeout(x, rbuf, sizeof(rbuf), 300) == 0);
    dp_net_rx_poll_multi(&ms);
    TEST_ASSERT(ms.connected_count == 0);

    /* 9. ...e viene chiuso dalla board dopo ~8 s senza codice valido */
    TEST_ASSERT(wait_closed_by_board(x, 10000));
    test_close(x);

    /* 10. Metriche con codice sbagliato: ignorate; con codice giusto: PC autorizzato */
    test_sock_t y = connect_loopback(port);
    TEST_ASSERT(y != TEST_INVALID);
    TEST_ASSERT(send_str(y, "{\"v\":1,\"host\":\"INTRUSO\",\"token\":\"SBAGLIATO\",\"idle_s\":1,\"cpu\":{\"load\":1.0},\"ram\":{},\"net\":{},\"disk\":{}}\n"));
    test_sleep_ms(200);
    dp_net_rx_poll_multi(&ms);
    TEST_ASSERT(ms.connected_count == 0);
    TEST_ASSERT(!dp_net_send_cmd_all("{\"cmd\":\"board_diag\"}"));
    TEST_ASSERT(recv_with_timeout(y, rbuf, sizeof(rbuf), 200) == 0);
    TEST_ASSERT(send_str(y, "{\"v\":1,\"host\":\"DESKTOP-PRO\",\"token\":\"TOK-ABCDEF-123456\",\"idle_s\":1,\"cpu\":{\"load\":1.0},\"ram\":{},\"net\":{},\"disk\":{}}\n"));
    TEST_ASSERT(wait_for_multi(1, "DESKTOP-PRO", &ms));
    TEST_ASSERT(dp_net_send_cmd_all("{\"cmd\":\"board_diag\"}"));
    TEST_ASSERT(recv_with_timeout(y, rbuf, sizeof(rbuf), 500) > 0);
    TEST_ASSERT(strstr(rbuf, "board_diag") != NULL);

    /* 11. Cambio codice: il PC via rete deve ripresentare quello nuovo */
    dp_net_rx_set_token(TOK2);
    TEST_ASSERT(wait_for_multi(0, NULL, &ms));
    TEST_ASSERT(send_str(y, "{\"v\":1,\"host\":\"DESKTOP-PRO\",\"token\":\"TOK-NUOVO-654321\",\"idle_s\":1,\"cpu\":{\"load\":1.0},\"ram\":{},\"net\":{},\"disk\":{}}\n"));
    TEST_ASSERT(wait_for_multi(1, "DESKTOP-PRO", &ms));

    (void)TOK1;
    (void)TOK2;
    test_close(y);
    TEST_ASSERT(wait_for_multi(0, NULL, &ms));

    dp_net_rx_stop();
    if (g_failures != 0) {
        fprintf(stderr, "[FAIL] test_net_multi_pc: %d failure(s)\n", g_failures);
        return 1;
    }
    printf("[OK] test_net_multi_pc: 11/11 passed\n");
    return 0;
}
