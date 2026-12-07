#ifndef _WIN32
    #ifndef _DEFAULT_SOURCE
        #define _DEFAULT_SOURCE /* getifaddrs() */
    #endif
    #ifndef _GNU_SOURCE
        #define _GNU_SOURCE /* accept4(), pipe2() con CLOEXEC */
    #endif
#endif

#ifdef _WIN32
    #ifndef WIN32_LEAN_AND_MEAN
        #define WIN32_LEAN_AND_MEAN
    #endif
    #include <winsock2.h>
    #include <ws2tcpip.h>
    #include <process.h>
    typedef SOCKET sock_t;
    #define INVALID_SOCK INVALID_SOCKET
    #define close_sock(s) closesocket(s)
    #define shutdown_wr(s) shutdown((s), SD_SEND)
    #define DP_SEND_FLAGS 0
    #define DP_SOCK_STREAM_CLOEXEC SOCK_STREAM
    #define DP_SOCK_DGRAM_CLOEXEC  SOCK_DGRAM
#else
    #include <arpa/inet.h>
    #include <errno.h>
    #include <ifaddrs.h>
    #include <netinet/in.h>
    #include <pthread.h>
    #include <sys/select.h>
    #include <sys/socket.h>
    #include <time.h>
    #include <unistd.h>
    typedef int sock_t;
    #define INVALID_SOCK (-1)
    #define close_sock(s) close(s)
    #define shutdown_wr(s) shutdown((s), SHUT_WR)
    /* Socket non ereditati dai processi lanciati con posix_spawn (S41wifi, Dropbear...) */
    #define DP_SOCK_STREAM_CLOEXEC (SOCK_STREAM | SOCK_CLOEXEC)
    #define DP_SOCK_DGRAM_CLOEXEC  (SOCK_DGRAM | SOCK_CLOEXEC)
    /* Niente SIGPIPE se l'agent ha appena chiuso la connessione */
    #define DP_SEND_FLAGS MSG_NOSIGNAL
#endif

/*
 * Se un agent non manda nulla per questo tempo la connessione e' considerata morta
 * (PC in sospensione, Wi-Fi caduto, cavo staccato: casi in cui non arriva nessuna chiusura TCP).
 * Anche in standby l'agent manda almeno un pacchetto ogni 2 s.
 */
#define DP_RX_STALE_MS 8000u

/*
 * Una connessione deve dimostrare di conoscere il codice di sicurezza (token LAN) entro questo
 * tempo, altrimenti viene chiusa. Finche' non lo dimostra non riceve nulla dalla board
 * (board_state, board_diag e comandi contengono il token) e non conta per la scelta del PC attivo.
 */
#define DP_RX_AUTH_MS 8000u /* >= intervallo massimo dell'agent (5 s), anche dopo un cambio codice */

#include "net_rx.h"
#include "board_setup.h"
#include "fw_ota.h"
#include "lvgl.h"
#include "settings.h"

#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>

typedef struct {
    sock_t       sock;
    bool         connected;
    bool         has_metrics;
    bool         has_new_metrics;
    bool         just_connected;
    bool         peer_is_usb0;
    bool         authed;        /* cavo USB, nessun token impostato, o token corretto ricevuto */
    uint32_t     accept_ms;
    uint32_t     last_rx_ms;
    char         host[48];
    char         local_ip[40];
    char         local_iface[16];
    dp_metrics_t latest;
    size_t       line_len;
} net_slot_t;

/* Letto dal thread di rete e scritto da start/stop: atomico per evitare data race */
static atomic_bool        g_running = false;
static uint16_t           g_port = 7777;
static sock_t             g_listen_sock = INVALID_SOCK;
static sock_t             g_udp_sock    = INVALID_SOCK;

static net_slot_t         g_slots[DP_MAX_AGENTS];
static char               g_line_bufs[DP_MAX_AGENTS][65536];
static dp_pc_arb_state_t  g_arb;
static bool               g_active_changed = false;
static bool               g_poll_just_connected = false;

static dp_board_cfg_cmd_t g_cfg_cmd;
static bool               g_has_cfg_cmd = false;
static char               g_req_token[24] = "";
static char               g_primary_pc[48] = "";

static uint32_t rx_now_ms(void)
{
#ifdef _WIN32
    return (uint32_t)GetTickCount();
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint32_t)((uint64_t)ts.tv_sec * 1000u + (uint64_t)ts.tv_nsec / 1000000u);
#endif
}

#ifdef _WIN32
static CRITICAL_SECTION g_lock;
static HANDLE g_thread = NULL;
static void lock_init(void) { InitializeCriticalSection(&g_lock); }
static void lock_enter(void) { EnterCriticalSection(&g_lock); }
static void lock_leave(void) { LeaveCriticalSection(&g_lock); }
#else
static pthread_mutex_t g_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_t g_thread;
static void lock_init(void) {}
static void lock_enter(void) { pthread_mutex_lock(&g_lock); }
static void lock_leave(void) { pthread_mutex_unlock(&g_lock); }
#endif

static void slot_reset_locked(int idx)
{
    if (idx < 0 || idx >= DP_MAX_AGENTS) {
        return;
    }
    if (g_slots[idx].sock != INVALID_SOCK) {
        close_sock(g_slots[idx].sock);
    }
    memset(&g_slots[idx], 0, sizeof(g_slots[idx]));
    g_slots[idx].sock = INVALID_SOCK;
    snprintf(g_slots[idx].local_ip, sizeof(g_slots[idx].local_ip), "0.0.0.0");
}

static void build_slot_info_locked(dp_pc_slot_info_t info[DP_MAX_AGENTS])
{
    memset(info, 0, sizeof(dp_pc_slot_info_t) * DP_MAX_AGENTS);
    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        info[i].connected = g_slots[i].connected && g_slots[i].authed;
        snprintf(info[i].host, sizeof(info[i].host), "%s", g_slots[i].host);
        if (g_slots[i].has_metrics) {
            info[i].gaming_active = g_slots[i].latest.gaming.valid && g_slots[i].latest.gaming.active;
            info[i].has_idle_s    = g_slots[i].latest.has_idle_s;
            info[i].idle_s        = g_slots[i].latest.idle_s;
        }
    }
}

/* Una connessione e' autorizzata a priori se arriva dal cavo USB o se la board non ha un token */
static bool slot_trusted_without_token_locked(int idx)
{
    return g_slots[idx].peer_is_usb0 || g_req_token[0] == '\0';
}

static void recompute_active_locked(uint32_t now_ms);

static void slot_mark_authed_locked(int idx)
{
    if (idx < 0 || idx >= DP_MAX_AGENTS || !g_slots[idx].connected || g_slots[idx].authed) {
        return;
    }
    g_slots[idx].authed         = true;
    g_slots[idx].just_connected = true; /* la UI manda subito board_state allo slot appena autorizzato */
    g_poll_just_connected       = true;
    recompute_active_locked(rx_now_ms());
}

static void recompute_active_locked(uint32_t now_ms)
{
    dp_pc_slot_info_t info[DP_MAX_AGENTS];
    build_slot_info_locked(info);
    int prev = g_arb.active_slot;
    int next = dp_pc_arb_select(&g_arb, info, g_primary_pc, now_ms);
    if (next != prev) {
        g_active_changed = true;
        if (next >= 0 && next < DP_MAX_AGENTS && g_slots[next].has_metrics) {
            g_slots[next].has_new_metrics = true;
        }
    }
}

static bool send_raw_sock(sock_t s, const char *buf, int len)
{
    if (s == INVALID_SOCK || !buf || len <= 0) {
        return false;
    }
    int off = 0;
    while (off < len) {
        int sent = send(s, buf + off, len - off, DP_SEND_FLAGS);
        if (sent <= 0) {
            return false;
        }
        off += sent;
    }
    return true;
}

static void set_send_timeout_300ms(sock_t s)
{
#ifdef _WIN32
    DWORD snd_to = 300;
    setsockopt(s, SOL_SOCKET, SO_SNDTIMEO, (const char *)&snd_to, sizeof(snd_to));
#else
    struct timeval snd_to = {0, 300 * 1000};
    setsockopt(s, SOL_SOCKET, SO_SNDTIMEO, &snd_to, sizeof(snd_to));
#endif
}

/* Nome dell'interfaccia (wlan0, eth0, usb0...) che ha l'indirizzo locale della connessione
 * e verifica che il peer appartenga davvero alla sottorete di usb0 (evita weak-host spoofing). */
static void lookup_iface_for_ip(uint32_t local_be, uint32_t peer_be,
                                char *out, size_t cap, bool *is_usb0_out)
{
    if (out && cap > 0) out[0] = '\0';
    if (is_usb0_out) *is_usb0_out = false;
#ifndef _WIN32
    struct ifaddrs *list = NULL;
    if (getifaddrs(&list) != 0) return;
    for (struct ifaddrs *it = list; it; it = it->ifa_next) {
        if (!it->ifa_addr || it->ifa_addr->sa_family != AF_INET || !it->ifa_name) continue;
        const struct sockaddr_in *sin = (const struct sockaddr_in *)(const void *)it->ifa_addr;
        if (sin->sin_addr.s_addr == local_be) {
            if (out && cap > 0) {
                snprintf(out, cap, "%s", it->ifa_name);
            }
            if (is_usb0_out && strcmp(it->ifa_name, "usb0") == 0 &&
                it->ifa_netmask && it->ifa_netmask->sa_family == AF_INET) {
                const struct sockaddr_in *msk = (const struct sockaddr_in *)(const void *)it->ifa_netmask;
                uint32_t mask_be = msk->sin_addr.s_addr;
                if (mask_be != 0 && (local_be & mask_be) == (peer_be & mask_be)) {
                    *is_usb0_out = true;
                }
            }
            break;
        }
    }
    freeifaddrs(list);
#else
    (void)local_be;
    (void)peer_be;
    const char *sim_usb = getenv("DESK_PANEL_SIM_USB");
    if (sim_usb && strcmp(sim_usb, "1") == 0) {
        if (out && cap > 0) snprintf(out, cap, "usb0");
        if (is_usb0_out) *is_usb0_out = true;
    }
#endif
}

static void handle_line(int slot_idx, const char *line)
{
    char req_tok[sizeof(g_req_token)];
    bool via_usb = false;
    lock_enter();
    memcpy(req_tok, g_req_token, sizeof(req_tok));
    if (slot_idx >= 0 && slot_idx < DP_MAX_AGENTS) {
        via_usb = g_slots[slot_idx].peer_is_usb0;
    }
    lock_leave();

    if (dp_fw_ota_handle_line(line, req_tok)) {
        return;
    }

    if (dp_board_setup_handle_line(line, req_tok, via_usb)) {
        return;
    }

    dp_board_cfg_cmd_t ccmd;
    if (dp_parse_board_cfg_cmd(line, &ccmd)) {
        if (!via_usb && req_tok[0] != '\0') {
            bool auth_ok = (strcmp(ccmd.token, req_tok) == 0) ||
                           (ccmd.has_lan_token && strcmp(ccmd.prev_token, req_tok) == 0);
            if (!auth_ok) {
                fprintf(stderr, "[net_rx] comando ignorato: token LAN non valido\n");
                return;
            }
        }
        lock_enter();
        slot_mark_authed_locked(slot_idx);
        g_cfg_cmd     = ccmd;
        g_has_cfg_cmd = true;
        lock_leave();
        return;
    }

    dp_metrics_t parsed;
    if (dp_parse_metrics_json(line, &parsed)) {
        if (req_tok[0] != '\0' && strcmp(parsed.token, req_tok) != 0) {
            return;
        }
        lock_enter();
        slot_mark_authed_locked(slot_idx);
        if (slot_idx >= 0 && slot_idx < DP_MAX_AGENTS && g_slots[slot_idx].connected) {
            /* Se lo stesso host si ricollega rapidamente prima del timeout 8 s, sostituisce il vecchio slot */
            if (parsed.host[0] != '\0') {
                int other = 1 - slot_idx;
                if (g_slots[other].connected && g_slots[other].host[0] != '\0' &&
                    strcmp(g_slots[other].host, parsed.host) == 0) {
                    slot_reset_locked(other);
                    if (g_arb.manual_slot == other) {
                        g_arb.manual_slot = slot_idx;
                    }
                    if (g_arb.active_slot == other) {
                        g_arb.active_slot = slot_idx;
                    }
                }
                snprintf(g_slots[slot_idx].host, sizeof(g_slots[slot_idx].host), "%s", parsed.host);
            }
            g_slots[slot_idx].latest          = parsed;
            g_slots[slot_idx].has_metrics     = true;
            g_slots[slot_idx].has_new_metrics = true;
            recompute_active_locked(rx_now_ms());
        }
        lock_leave();
    }
}

static void handle_udp_discovery(void)
{
    if (g_udp_sock == INVALID_SOCK) {
        return;
    }
    char ubuf[256];
    struct sockaddr_in uaddr;
    socklen_t ulen = (socklen_t)sizeof(uaddr);
    int n = recvfrom(g_udp_sock, ubuf, (int)sizeof(ubuf) - 1, 0, (struct sockaddr *)&uaddr, &ulen);
    if (n <= 0) {
        return;
    }
    ubuf[n] = '\0';
    if (strncmp(ubuf, "DESKPANEL_DISCOVER", 18) == 0) {
        char hname[64] = "stm32mp157";
        if (gethostname(hname, sizeof(hname) - 1) != 0) {
            snprintf(hname, sizeof(hname), "stm32mp157");
        }
        hname[sizeof(hname) - 1] = '\0';
        for (size_t i = 0; hname[i]; i++) {
            if (hname[i] == '"' || hname[i] == '\\') hname[i] = '_';
        }
        char reply[192];
        int rlen = snprintf(reply, sizeof(reply),
                            "{\"discover\":\"desk_panel_mp157\",\"host\":\"%s\",\"port\":%u,\"v\":1}\n",
                            hname, (unsigned)g_port);
        if (rlen > 0 && (size_t)rlen < sizeof(reply)) {
            sendto(g_udp_sock, reply, rlen, 0, (struct sockaddr *)&uaddr, ulen);
        }
    }
}

static void rx_loop(void)
{
    while (g_running) {
        fd_set rfds;
        FD_ZERO(&rfds);
        FD_SET(g_listen_sock, &rfds);
        sock_t max_fd = g_listen_sock;

        if (g_udp_sock != INVALID_SOCK) {
            FD_SET(g_udp_sock, &rfds);
            if (g_udp_sock > max_fd) {
                max_fd = g_udp_sock;
            }
        }

        sock_t active_socks[DP_MAX_AGENTS];
        lock_enter();
        for (int i = 0; i < DP_MAX_AGENTS; i++) {
            active_socks[i] = g_slots[i].sock;
        }
        lock_leave();

        for (int i = 0; i < DP_MAX_AGENTS; i++) {
            if (active_socks[i] != INVALID_SOCK) {
                FD_SET(active_socks[i], &rfds);
                if (active_socks[i] > max_fd) {
                    max_fd = active_socks[i];
                }
            }
        }

        struct timeval tv;
        tv.tv_sec = 0;
        tv.tv_usec = 100 * 1000;

        int ready = select((int)(max_fd + 1), &rfds, NULL, NULL, &tv);

        /* Controllo inattivita' indipendente (8 s) per ciascun agent */
        uint32_t now_ms = rx_now_ms();
        bool any_stale = false;
        lock_enter();
        for (int i = 0; i < DP_MAX_AGENTS; i++) {
            if (g_slots[i].sock != INVALID_SOCK && !g_slots[i].authed &&
                (uint32_t)(now_ms - g_slots[i].accept_ms) > DP_RX_AUTH_MS) {
                fprintf(stderr, "[net_rx] slot %d: nessun codice di sicurezza valido entro %u s, connessione chiusa\n",
                        i, (unsigned)(DP_RX_AUTH_MS / 1000u));
                slot_reset_locked(i);
                active_socks[i] = INVALID_SOCK;
                any_stale = true;
                continue;
            }
            if (g_slots[i].sock != INVALID_SOCK &&
                (uint32_t)(now_ms - g_slots[i].last_rx_ms) > DP_RX_STALE_MS) {
                fprintf(stderr, "[net_rx] slot %d (%s): nessun dato da %u s, connessione chiusa\n",
                        i, g_slots[i].host[0] ? g_slots[i].host : "?",
                        (unsigned)(DP_RX_STALE_MS / 1000u));
                slot_reset_locked(i);
                active_socks[i] = INVALID_SOCK;
                any_stale = true;
            }
        }
        if (any_stale) {
            recompute_active_locked(now_ms);
        }
        lock_leave();

        if (ready <= 0) {
            continue;
        }

        if (g_udp_sock != INVALID_SOCK && FD_ISSET(g_udp_sock, &rfds)) {
            handle_udp_discovery();
        }

        if (FD_ISSET(g_listen_sock, &rfds)) {
            struct sockaddr_in caddr;
            socklen_t clen = (socklen_t)sizeof(caddr);
#ifdef _WIN32
            sock_t incoming = accept(g_listen_sock, (struct sockaddr *)&caddr, &clen);
#else
            sock_t incoming = accept4(g_listen_sock, (struct sockaddr *)&caddr, &clen, SOCK_CLOEXEC);
#endif
            if (incoming != INVALID_SOCK) {
                set_send_timeout_300ms(incoming);

                int free_idx = -1;
                lock_enter();
                for (int i = 0; i < DP_MAX_AGENTS; i++) {
                    if (g_slots[i].sock == INVALID_SOCK) {
                        free_idx = i;
                        break;
                    }
                }
                if (free_idx >= 0) {
                    net_slot_t *sl = &g_slots[free_idx];
                    memset(sl, 0, sizeof(*sl));
                    sl->sock           = incoming;
                    sl->connected      = true;
                    sl->last_rx_ms     = rx_now_ms();
                    sl->accept_ms      = sl->last_rx_ms;
                    snprintf(sl->local_ip, sizeof(sl->local_ip), "0.0.0.0");
                    struct sockaddr_in laddr;
                    socklen_t llen = (socklen_t)sizeof(laddr);
                    if (getsockname(incoming, (struct sockaddr *)&laddr, &llen) == 0) {
                        snprintf(sl->local_ip, sizeof(sl->local_ip), "%s", inet_ntoa(laddr.sin_addr));
                        lookup_iface_for_ip(laddr.sin_addr.s_addr, caddr.sin_addr.s_addr,
                                            sl->local_iface, sizeof(sl->local_iface), &sl->peer_is_usb0);
                    }
                    sl->authed         = slot_trusted_without_token_locked(free_idx);
                    sl->just_connected = sl->authed;
                    if (sl->authed) {
                        g_poll_just_connected = true; /* altrimenti scatta quando presenta il codice */
                    }
                    recompute_active_locked(sl->last_rx_ms);
                    lock_leave();
                    fprintf(stderr, "[net_rx] agent connesso su slot %d da %s\n",
                            free_idx, inet_ntoa(caddr.sin_addr));
                } else {
                    lock_leave();
                    static const char k_reject[] =
                        "{\"cmd\":\"error\",\"code\":\"max_agents\","
                        "\"msg\":\"Board already connected to 2 PCs (maximum reached)\"}\n";
                    send_raw_sock(incoming, k_reject, (int)(sizeof(k_reject) - 1));
                    shutdown_wr(incoming);
                    close_sock(incoming);
                    fprintf(stderr, "[net_rx] terzo agent rifiutato da %s (massimo 2 PC collegati)\n",
                            inet_ntoa(caddr.sin_addr));
                }
            }
        }

        for (int i = 0; i < DP_MAX_AGENTS; i++) {
            sock_t cs = active_socks[i];
            if (cs == INVALID_SOCK || !FD_ISSET(cs, &rfds)) {
                continue;
            }
            lock_enter();
            bool still_valid = (g_slots[i].sock == cs);
            lock_leave();
            if (!still_valid) {
                continue;
            }

            char tmp[4096];
            int n = recv(cs, tmp, (int)sizeof(tmp), 0);
            if (n <= 0) {
                lock_enter();
                if (g_slots[i].sock == cs) {
                    fprintf(stderr, "[net_rx] agent su slot %d (%s) disconnesso\n",
                            i, g_slots[i].host[0] ? g_slots[i].host : "?");
                    slot_reset_locked(i);
                    recompute_active_locked(rx_now_ms());
                }
                lock_leave();
                continue;
            }

            uint32_t rx_ms = rx_now_ms();
            lock_enter();
            if (g_slots[i].sock == cs) {
                g_slots[i].last_rx_ms = rx_ms;
            }
            lock_leave();

            char *lbuf = g_line_bufs[i];
            size_t llen = g_slots[i].line_len;
            for (int k = 0; k < n; k++) {
                char c = tmp[k];
                if (c == '\n') {
                    lbuf[llen] = '\0';
                    if (llen > 0) {
                        handle_line(i, lbuf);
                    }
                    llen = 0;
                } else if (c != '\r') {
                    if (llen + 1 < sizeof(g_line_bufs[i])) {
                        lbuf[llen++] = c;
                    } else {
                        llen = 0;
                    }
                }
            }
            if (g_slots[i].sock == cs) {
                g_slots[i].line_len = llen;
            }
        }
    }

    lock_enter();
    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        slot_reset_locked(i);
    }
    dp_pc_arb_init(&g_arb);
    lock_leave();
}

#ifdef _WIN32
static unsigned int __stdcall rx_thread_entry(void *arg)
{
    (void)arg;
    rx_loop();
    return 0;
}
#else
static void *rx_thread_entry(void *arg)
{
    (void)arg;
    rx_loop();
    return NULL;
}
#endif

bool dp_net_rx_start(uint16_t port)
{
    if (g_running) {
        return true;
    }

#ifdef _WIN32
    WSADATA wsa;
    if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0) {
        return false;
    }
#endif

    lock_init();
    g_port = port;
    lock_enter();
    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        memset(&g_slots[i], 0, sizeof(g_slots[i]));
        g_slots[i].sock = INVALID_SOCK;
        snprintf(g_slots[i].local_ip, sizeof(g_slots[i].local_ip), "0.0.0.0");
    }
    dp_pc_arb_init(&g_arb);
    g_active_changed      = false;
    g_poll_just_connected = false;
    g_has_cfg_cmd         = false;
    lock_leave();

    dp_net_rx_set_token(dp_settings_get()->lan_token);
    dp_net_rx_set_primary_pc(dp_settings_get()->primary_pc);

    g_listen_sock = socket(AF_INET, DP_SOCK_STREAM_CLOEXEC, IPPROTO_TCP);
    if (g_listen_sock == INVALID_SOCK) {
        return false;
    }

    int opt = 1;
    setsockopt(g_listen_sock, SOL_SOCKET, SO_REUSEADDR, (const char *)&opt, sizeof(opt));

    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_ANY);
    addr.sin_port = htons(port);

    if (bind(g_listen_sock, (struct sockaddr *)&addr, sizeof(addr)) != 0 ||
        listen(g_listen_sock, 4) != 0) {
        fprintf(stderr, "[net_rx] impossibile aprire la porta TCP %u\n", (unsigned)port);
        close_sock(g_listen_sock);
        g_listen_sock = INVALID_SOCK;
        return false;
    }

    /* Socket UDP sulla stessa porta per Auto-Discovery sulla rete LAN / Wi-Fi */
    g_udp_sock = socket(AF_INET, DP_SOCK_DGRAM_CLOEXEC, IPPROTO_UDP);
    if (g_udp_sock != INVALID_SOCK) {
        setsockopt(g_udp_sock, SOL_SOCKET, SO_REUSEADDR, (const char *)&opt, sizeof(opt));
        if (bind(g_udp_sock, (struct sockaddr *)&addr, sizeof(addr)) != 0) {
            close_sock(g_udp_sock);
            g_udp_sock = INVALID_SOCK;
        }
    }

    g_running = true;
#ifdef _WIN32
    g_thread = (HANDLE)_beginthreadex(NULL, 0, rx_thread_entry, NULL, 0, NULL);
    if (!g_thread) {
        g_running = false;
        close_sock(g_listen_sock);
        g_listen_sock = INVALID_SOCK;
        return false;
    }
#else
    if (pthread_create(&g_thread, NULL, rx_thread_entry, NULL) != 0) {
        g_running = false;
        close_sock(g_listen_sock);
        g_listen_sock = INVALID_SOCK;
        return false;
    }
#endif

    fprintf(stderr, "[net_rx] in ascolto su TCP 0.0.0.0:%u (fino a %d PC)\n",
            (unsigned)port, DP_MAX_AGENTS);
    return true;
}

void dp_net_rx_stop(void)
{
    if (!g_running) {
        return;
    }
    g_running = false;
#ifdef _WIN32
    if (g_thread) {
        WaitForSingleObject(g_thread, 1000);
        CloseHandle(g_thread);
        g_thread = NULL;
    }
#else
    pthread_join(g_thread, NULL);
#endif
    if (g_listen_sock != INVALID_SOCK) {
        close_sock(g_listen_sock);
        g_listen_sock = INVALID_SOCK;
    }
    if (g_udp_sock != INVALID_SOCK) {
        close_sock(g_udp_sock);
        g_udp_sock = INVALID_SOCK;
    }
#ifdef _WIN32
    DeleteCriticalSection(&g_lock);
    WSACleanup();
#endif
}

bool dp_net_rx_poll(dp_metrics_t *out, bool *connected_out, bool *just_connected_out)
{
    bool got = false;
    lock_enter();
    int act = g_arb.active_slot;
    bool conn = (act >= 0 && act < DP_MAX_AGENTS && g_slots[act].connected);
    if (connected_out) {
        *connected_out = conn;
    }
    if (just_connected_out) {
        *just_connected_out = g_poll_just_connected;
        g_poll_just_connected = false;
    }
    if (conn && g_slots[act].has_new_metrics && out) {
        *out = g_slots[act].latest;
        out->rx_tick_ms = lv_tick_get();
        g_slots[act].has_new_metrics = false;
        got = true;
    }
    lock_leave();
    return got;
}

void dp_net_rx_poll_multi(dp_net_multi_state_t *out)
{
    if (!out) {
        return;
    }
    memset(out, 0, sizeof(*out));
    out->active_slot = -1;

    lock_enter();
    int cnt = 0;
    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        out->slot_connected[i]      = g_slots[i].connected && g_slots[i].authed;
        out->slot_just_connected[i] = g_slots[i].just_connected;
        g_slots[i].just_connected   = false;
        out->slot_gaming[i]         = g_slots[i].connected && g_slots[i].authed && g_slots[i].has_metrics &&
                                      g_slots[i].latest.gaming.valid && g_slots[i].latest.gaming.active;
        snprintf(out->slot_hosts[i], sizeof(out->slot_hosts[i]), "%s", g_slots[i].host);
        if (g_slots[i].connected && g_slots[i].authed) {
            cnt++;
        }
    }
    out->connected_count = cnt;
    out->active_slot     = g_arb.active_slot;
    out->manual_override = (g_arb.manual_slot >= 0 && g_arb.manual_slot == g_arb.active_slot);
    out->active_changed  = g_active_changed;
    g_active_changed     = false;

    if (out->active_slot >= 0 && out->active_slot < DP_MAX_AGENTS &&
        g_slots[out->active_slot].connected) {
        snprintf(out->active_host, sizeof(out->active_host), "%s", g_slots[out->active_slot].host);
        int other = 1 - out->active_slot;
        if (g_slots[other].connected) {
            out->other_connected = true;
            out->other_gaming    = out->slot_gaming[other];
            snprintf(out->other_host, sizeof(out->other_host), "%s", g_slots[other].host);
        }
    }
    lock_leave();
}

bool dp_net_rx_poll_cfg_cmd(dp_board_cfg_cmd_t *out)
{
    bool got = false;
    lock_enter();
    if (g_has_cfg_cmd && out) {
        *out = g_cfg_cmd;
        g_has_cfg_cmd = false;
        got = true;
    }
    lock_leave();
    return got;
}

void dp_net_rx_set_token(const char *token)
{
    lock_enter();
    bool changed = (strcmp(g_req_token, token ? token : "") != 0);
    snprintf(g_req_token, sizeof(g_req_token), "%s", token ? token : "");
    if (changed) {
        /* Con un codice nuovo, le connessioni via rete devono dimostrare di conoscerlo */
        uint32_t now_ms = rx_now_ms();
        for (int i = 0; i < DP_MAX_AGENTS; i++) {
            if (g_slots[i].sock != INVALID_SOCK) {
                g_slots[i].authed    = slot_trusted_without_token_locked(i);
                g_slots[i].accept_ms = now_ms;
            }
        }
        recompute_active_locked(now_ms);
    }
    lock_leave();
}

void dp_net_rx_set_primary_pc(const char *host)
{
    lock_enter();
    snprintf(g_primary_pc, sizeof(g_primary_pc), "%s", host ? host : "");
    recompute_active_locked(rx_now_ms());
    lock_leave();
}

bool dp_net_rx_switch_active_pc(void)
{
    bool switched = false;
    lock_enter();
    dp_pc_slot_info_t info[DP_MAX_AGENTS];
    build_slot_info_locked(info);
    if (dp_pc_arb_manual_switch(&g_arb, info, rx_now_ms())) {
        g_active_changed = true;
        if (g_arb.active_slot >= 0 && g_arb.active_slot < DP_MAX_AGENTS &&
            g_slots[g_arb.active_slot].has_metrics) {
            g_slots[g_arb.active_slot].has_new_metrics = true;
        }
        switched = true;
    }
    lock_leave();
    return switched;
}

static bool send_cmd_locked(int slot_idx, const char *buf, int n)
{
    if (slot_idx < 0 || slot_idx >= DP_MAX_AGENTS) {
        return false;
    }
    if (g_slots[slot_idx].sock == INVALID_SOCK || !g_slots[slot_idx].connected ||
        !g_slots[slot_idx].authed) {
        return false; /* mai dati (che contengono il token) a una connessione non autorizzata */
    }
    return send_raw_sock(g_slots[slot_idx].sock, buf, n);
}

bool dp_net_send_cmd(const char *json_cmd)
{
    if (!json_cmd) {
        return false;
    }
    char buf[4096];
    int n = snprintf(buf, sizeof(buf), "%s\n", json_cmd);
    if (n <= 0 || (size_t)n >= sizeof(buf)) {
        return false;
    }

    lock_enter();
    bool ok = send_cmd_locked(g_arb.active_slot, buf, n);
    lock_leave();
    return ok;
}

bool dp_net_send_cmd_slot(int slot_idx, const char *json_cmd)
{
    if (!json_cmd || slot_idx < 0 || slot_idx >= DP_MAX_AGENTS) {
        return false;
    }
    char buf[4096];
    int n = snprintf(buf, sizeof(buf), "%s\n", json_cmd);
    if (n <= 0 || (size_t)n >= sizeof(buf)) {
        return false;
    }

    lock_enter();
    bool ok = send_cmd_locked(slot_idx, buf, n);
    lock_leave();
    return ok;
}

bool dp_net_send_cmd_all(const char *json_cmd)
{
    if (!json_cmd) {
        return false;
    }
    char buf[4096];
    int n = snprintf(buf, sizeof(buf), "%s\n", json_cmd);
    if (n <= 0 || (size_t)n >= sizeof(buf)) {
        return false;
    }

    bool any_ok = false;
    lock_enter();
    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        if (send_cmd_locked(i, buf, n)) {
            any_ok = true;
        }
    }
    lock_leave();
    return any_ok;
}

void dp_net_rx_get_slot_endpoint(int slot_idx, char *ip_out, size_t ip_cap, char *iface_out, size_t iface_cap)
{
    char ip[40] = "0.0.0.0";
    char iface[16] = "";
    lock_enter();
    if (slot_idx >= 0 && slot_idx < DP_MAX_AGENTS && g_slots[slot_idx].connected) {
        snprintf(ip, sizeof(ip), "%s", g_slots[slot_idx].local_ip);
        snprintf(iface, sizeof(iface), "%s", g_slots[slot_idx].local_iface);
    }
    lock_leave();
    if (ip_out && ip_cap > 0) {
        snprintf(ip_out, ip_cap, "%s", ip);
    }
    if (iface_out && iface_cap > 0) {
        if (iface[0] != '\0') {
            snprintf(iface_out, iface_cap, "%s", iface);
        } else if (strncmp(ip, "192.168.7.", 10) == 0) {
            snprintf(iface_out, iface_cap, "usb0");
        } else if (strcmp(ip, "127.0.0.1") == 0) {
            snprintf(iface_out, iface_cap, "loopback");
        } else {
            snprintf(iface_out, iface_cap, "wlan0");
        }
    }
}

void dp_net_rx_get_local_endpoint(char *ip_out, size_t ip_cap, char *iface_out, size_t iface_cap)
{
    lock_enter();
    int act = g_arb.active_slot;
    lock_leave();
    dp_net_rx_get_slot_endpoint(act, ip_out, ip_cap, iface_out, iface_cap);
}
