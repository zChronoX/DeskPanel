#ifndef _WIN32
    #ifndef _DEFAULT_SOURCE
        #define _DEFAULT_SOURCE /* getifaddrs() */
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
    #define DP_SEND_FLAGS 0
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
    /* Niente SIGPIPE se l'agent ha appena chiuso la connessione */
    #define DP_SEND_FLAGS MSG_NOSIGNAL
#endif

/*
 * Se l'agent non manda nulla per questo tempo la connessione e' considerata morta
 * (PC in sospensione, Wi-Fi caduto, cavo staccato: casi in cui non arriva nessuna chiusura TCP).
 * L'agent manda almeno un pacchetto ogni 2 s anche con l'intervallo piu' lento.
 */
#define DP_RX_STALE_MS 8000u

#include "net_rx.h"
#include "fw_ota.h"
#include "lvgl.h"
#include "settings.h"

#include <stdatomic.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>

/* Letto dal thread di rete e scritto da start/stop: atomico per evitare una data race */
static atomic_bool g_running = false;
static uint16_t g_port = 7777;
static sock_t g_listen_sock = INVALID_SOCK;
static sock_t g_udp_sock    = INVALID_SOCK;
static sock_t g_client_sock = INVALID_SOCK;

static dp_metrics_t       g_latest;
static bool               g_has_new = false;
static dp_board_cfg_cmd_t g_cfg_cmd;
static bool               g_has_cfg_cmd = false;
static bool               g_client_connected = false;
static bool               g_just_connected = false;
static uint32_t           g_last_rx_ms = 0;
/* Copia del token LAN usata dal thread di rete: il thread UI la aggiorna con dp_net_rx_set_token() */
static char               g_req_token[24] = "";
static char               g_local_ip[40] = "0.0.0.0";
static char               g_local_iface[16] = "";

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

/* Nome dell'interfaccia (wlan0, eth0, usb0...) che ha l'indirizzo locale della connessione. */
static void lookup_iface_for_ip(uint32_t addr_be, char *out, size_t cap)
{
    if (!out || cap == 0) return;
    out[0] = '\0';
#ifndef _WIN32
    struct ifaddrs *list = NULL;
    if (getifaddrs(&list) != 0) return;
    for (struct ifaddrs *it = list; it; it = it->ifa_next) {
        if (!it->ifa_addr || it->ifa_addr->sa_family != AF_INET || !it->ifa_name) continue;
        const struct sockaddr_in *sin = (const struct sockaddr_in *)(const void *)it->ifa_addr;
        if (sin->sin_addr.s_addr == addr_be) {
            snprintf(out, cap, "%s", it->ifa_name);
            break;
        }
    }
    freeifaddrs(list);
#else
    (void)addr_be;
#endif
}

static void handle_line(const char *line)
{
    char req_tok[sizeof(g_req_token)];
    lock_enter();
    memcpy(req_tok, g_req_token, sizeof(req_tok));
    lock_leave();

    if (dp_fw_ota_handle_line(line, req_tok)) {
        return;
    }

    dp_board_cfg_cmd_t ccmd;
    if (dp_parse_board_cfg_cmd(line, &ccmd)) {
        if (req_tok[0] != '\0') {
            bool auth_ok = (strcmp(ccmd.token, req_tok) == 0) ||
                           (ccmd.has_lan_token && strcmp(ccmd.prev_token, req_tok) == 0);
            if (!auth_ok) {
                fprintf(stderr, "[net_rx] comando ignorato: token LAN non valido\n");
                return;
            }
        }
        lock_enter();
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
        g_latest = parsed;
        g_has_new = true;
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
    static char line_buf[65536];
    size_t line_len = 0;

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

        lock_enter();
        sock_t client = g_client_sock;
        lock_leave();

        if (client != INVALID_SOCK) {
            FD_SET(client, &rfds);
            if (client > max_fd) {
                max_fd = client;
            }
        }

        struct timeval tv;
        tv.tv_sec = 0;
        tv.tv_usec = 200 * 1000;

        int ready = select((int)(max_fd + 1), &rfds, NULL, NULL, &tv);

        /* Connessione "fantasma": nessun dato da troppo tempo -> la chiudiamo, l'agent si ricollega */
        if (client != INVALID_SOCK && (uint32_t)(rx_now_ms() - g_last_rx_ms) > DP_RX_STALE_MS) {
            lock_enter();
            if (g_client_sock == client) {
                close_sock(g_client_sock);
                g_client_sock = INVALID_SOCK;
                g_client_connected = false;
            }
            lock_leave();
            client = INVALID_SOCK;
            line_len = 0;
            fprintf(stderr, "[net_rx] nessun dato dall'agent da %u s: connessione chiusa\n",
                    (unsigned)(DP_RX_STALE_MS / 1000u));
            continue;
        }

        if (ready <= 0) {
            continue;
        }

        if (g_udp_sock != INVALID_SOCK && FD_ISSET(g_udp_sock, &rfds)) {
            handle_udp_discovery();
        }

        if (FD_ISSET(g_listen_sock, &rfds)) {
            struct sockaddr_in caddr;
            socklen_t clen = (socklen_t)sizeof(caddr);
            sock_t incoming = accept(g_listen_sock, (struct sockaddr *)&caddr, &clen);
            if (incoming != INVALID_SOCK) {
                /* Una send() verso un PC che non legge piu' non deve bloccare l'interfaccia */
#ifdef _WIN32
                DWORD snd_to = 300;
                setsockopt(incoming, SOL_SOCKET, SO_SNDTIMEO, (const char *)&snd_to, sizeof(snd_to));
#else
                struct timeval snd_to = {0, 300 * 1000};
                setsockopt(incoming, SOL_SOCKET, SO_SNDTIMEO, &snd_to, sizeof(snd_to));
#endif
                lock_enter();
                if (g_client_sock != INVALID_SOCK) {
                    close_sock(g_client_sock);
                }
                g_client_sock = incoming;
                g_client_connected = true;
                g_just_connected = true;
                g_last_rx_ms = rx_now_ms();
                client = incoming;
                struct sockaddr_in laddr;
                socklen_t llen = (socklen_t)sizeof(laddr);
                if (getsockname(incoming, (struct sockaddr *)&laddr, &llen) == 0) {
                    snprintf(g_local_ip, sizeof(g_local_ip), "%s", inet_ntoa(laddr.sin_addr));
                    lookup_iface_for_ip(laddr.sin_addr.s_addr, g_local_iface, sizeof(g_local_iface));
                }
                lock_leave();
                line_len = 0;
                fprintf(stderr, "[net_rx] agent connesso da %s\n", inet_ntoa(caddr.sin_addr));
            }
        }

        if (client != INVALID_SOCK && FD_ISSET(client, &rfds)) {
            char tmp[4096];
            int n = recv(client, tmp, (int)sizeof(tmp), 0);
            if (n <= 0) {
                lock_enter();
                if (g_client_sock == client) {
                    close_sock(g_client_sock);
                    g_client_sock = INVALID_SOCK;
                    g_client_connected = false;
                }
                lock_leave();
                line_len = 0;
                fprintf(stderr, "[net_rx] agent disconnesso\n");
            } else {
                g_last_rx_ms = rx_now_ms();
                for (int i = 0; i < n; i++) {
                    char c = tmp[i];
                    if (c == '\n') {
                        line_buf[line_len] = '\0';
                        if (line_len > 0) {
                            handle_line(line_buf);
                        }
                        line_len = 0;
                    } else if (c != '\r') {
                        if (line_len + 1 < sizeof(line_buf)) {
                            line_buf[line_len++] = c;
                        } else {
                            line_len = 0;
                        }
                    }
                }
            }
        }
    }

    lock_enter();
    if (g_client_sock != INVALID_SOCK) {
        close_sock(g_client_sock);
        g_client_sock = INVALID_SOCK;
    }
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
    dp_net_rx_set_token(dp_settings_get()->lan_token);

    g_listen_sock = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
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
        listen(g_listen_sock, 2) != 0) {
        fprintf(stderr, "[net_rx] impossibile aprire la porta TCP %u\n", (unsigned)port);
        close_sock(g_listen_sock);
        g_listen_sock = INVALID_SOCK;
        return false;
    }

    /* Socket UDP sulla stessa porta per Auto-Discovery sulla rete LAN / Wi-Fi */
    g_udp_sock = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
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

    fprintf(stderr, "[net_rx] in ascolto su TCP 0.0.0.0:%u\n", (unsigned)port);
    return true;
}

void dp_net_rx_stop(void)
{
    if (!g_running) {
        return;
    }
    g_running = false;
    /* Prima si aspetta il thread di rete (esce entro il timeout di select, 200 ms), poi si
     * chiudono i socket: chiuderli mentre il thread li usa portava select() su un fd -1 (abort) */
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
    if (connected_out) {
        *connected_out = g_client_connected;
    }
    if (just_connected_out) {
        *just_connected_out = g_just_connected;
        g_just_connected = false;
    }
    if (g_has_new && out) {
        *out = g_latest;
        out->rx_tick_ms = lv_tick_get();
        g_has_new = false;
        got = true;
    }
    lock_leave();
    return got;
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
    snprintf(g_req_token, sizeof(g_req_token), "%s", token ? token : "");
    lock_leave();
}

bool dp_net_send_cmd(const char *json_cmd)
{
    if (!json_cmd) {
        return false;
    }
    char buf[512];
    int n = snprintf(buf, sizeof(buf), "%s\n", json_cmd);
    if (n <= 0 || (size_t)n >= sizeof(buf)) {
        return false;
    }

    bool ok = false;
    lock_enter();
    if (g_client_sock != INVALID_SOCK && g_client_connected) {
        int sent = send(g_client_sock, buf, n, DP_SEND_FLAGS);
        ok = (sent == n);
    }
    lock_leave();
    return ok;
}

void dp_net_rx_get_local_endpoint(char *ip_out, size_t ip_cap, char *iface_out, size_t iface_cap)
{
    char ip[sizeof(g_local_ip)];
    char iface[sizeof(g_local_iface)];
    lock_enter();
    memcpy(ip, g_local_ip, sizeof(ip));
    memcpy(iface, g_local_iface, sizeof(iface));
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
