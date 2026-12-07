#ifndef _WIN32
#define _POSIX_C_SOURCE 200809L
#endif

#include "fw_ota.h"
#include "net_rx.h"

#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef _WIN32
#include <sys/stat.h>
#include <unistd.h>
#endif

/* ==================== FIPS 180-4 SHA-256 ==================== */

typedef struct {
    uint32_t state[8];
    uint64_t bitlen;
    uint8_t  data[64];
    size_t   datalen;
} sha256_ctx_t;

#define ROTR32(a, b) (((a) >> (b)) | ((a) << (32 - (b))))

static const uint32_t k_sha256[64] = {
    0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u, 0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u,
    0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u, 0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u,
    0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu, 0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau,
    0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u, 0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u,
    0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u, 0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u,
    0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u, 0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u,
    0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u, 0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
    0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u, 0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u
};

static void sha256_transform(sha256_ctx_t *ctx, const uint8_t data[64])
{
    uint32_t m[64];
    for (int i = 0, j = 0; i < 16; i++, j += 4) {
        m[i] = ((uint32_t)data[j] << 24) | ((uint32_t)data[j + 1] << 16) |
               ((uint32_t)data[j + 2] << 8) | ((uint32_t)data[j + 3]);
    }
    for (int i = 16; i < 64; i++) {
        uint32_t s0 = ROTR32(m[i - 15], 7) ^ ROTR32(m[i - 15], 18) ^ (m[i - 15] >> 3);
        uint32_t s1 = ROTR32(m[i - 2], 17) ^ ROTR32(m[i - 2], 19) ^ (m[i - 2] >> 10);
        m[i] = m[i - 16] + s0 + m[i - 7] + s1;
    }

    uint32_t a = ctx->state[0], b = ctx->state[1], c = ctx->state[2], d = ctx->state[3];
    uint32_t e = ctx->state[4], f = ctx->state[5], g = ctx->state[6], h = ctx->state[7];
    for (int i = 0; i < 64; i++) {
        uint32_t S1 = ROTR32(e, 6) ^ ROTR32(e, 11) ^ ROTR32(e, 25);
        uint32_t ch = (e & f) ^ ((~e) & g);
        uint32_t temp1 = h + S1 + ch + k_sha256[i] + m[i];
        uint32_t S0 = ROTR32(a, 2) ^ ROTR32(a, 13) ^ ROTR32(a, 22);
        uint32_t maj = (a & b) ^ (a & c) ^ (b & c);
        uint32_t temp2 = S0 + maj;

        h = g; g = f; f = e; e = d + temp1;
        d = c; c = b; b = a; a = temp1 + temp2;
    }
    ctx->state[0] += a; ctx->state[1] += b; ctx->state[2] += c; ctx->state[3] += d;
    ctx->state[4] += e; ctx->state[5] += f; ctx->state[6] += g; ctx->state[7] += h;
}

static void sha256_init(sha256_ctx_t *ctx)
{
    ctx->datalen = 0;
    ctx->bitlen  = 0;
    ctx->state[0] = 0x6a09e667u; ctx->state[1] = 0xbb67ae85u;
    ctx->state[2] = 0x3c6ef372u; ctx->state[3] = 0xa54ff53au;
    ctx->state[4] = 0x510e527fu; ctx->state[5] = 0x9b05688cu;
    ctx->state[6] = 0x1f83d9abu; ctx->state[7] = 0x5be0cd19u;
}

static void sha256_update(sha256_ctx_t *ctx, const uint8_t *data, size_t len)
{
    for (size_t i = 0; i < len; i++) {
        ctx->data[ctx->datalen++] = data[i];
        if (ctx->datalen == 64) {
            sha256_transform(ctx, ctx->data);
            ctx->bitlen += 512;
            ctx->datalen = 0;
        }
    }
}

static void sha256_final_hex(sha256_ctx_t *ctx, char out_hex[65])
{
    size_t i = ctx->datalen;
    if (ctx->datalen < 56) {
        ctx->data[i++] = 0x80;
        while (i < 56) ctx->data[i++] = 0;
    } else {
        ctx->data[i++] = 0x80;
        while (i < 64) ctx->data[i++] = 0;
        sha256_transform(ctx, ctx->data);
        memset(ctx->data, 0, 56);
    }
    ctx->bitlen += (uint64_t)ctx->datalen * 8ULL;
    for (int k = 0; k < 8; k++) {
        ctx->data[63 - k] = (uint8_t)(ctx->bitlen >> (k * 8));
    }
    sha256_transform(ctx, ctx->data);

    static const char hx[] = "0123456789abcdef";
    for (int w = 0; w < 8; w++) {
        uint32_t v = ctx->state[w];
        for (int b = 0; b < 4; b++) {
            uint8_t byte = (uint8_t)((v >> ((3 - b) * 8)) & 0xFFu);
            out_hex[(w * 4 + b) * 2 + 0] = hx[byte >> 4];
            out_hex[(w * 4 + b) * 2 + 1] = hx[byte & 0x0Fu];
        }
    }
    out_hex[64] = '\0';
}

/* ==================== Stato OTA + Helper JSON minimi ==================== */

static atomic_int g_pending_restart = 0;

typedef struct {
    bool         active;
    FILE        *fp;
    sha256_ctx_t sha;
    size_t       expected_size;
    size_t       received_size;
    int          expected_seq;
    int          last_pct;
    char         expected_sha[65];
    char         target_path[512];
    char         tmp_path[528];
} ota_session_t;

static ota_session_t g_ota;

static void ota_abort(const char *msg)
{
    if (g_ota.fp) {
        fclose(g_ota.fp);
        g_ota.fp = NULL;
    }
    if (g_ota.tmp_path[0]) {
        remove(g_ota.tmp_path);
    }
    g_ota.active = false;
    if (msg) {
        char esc[128], cmd[256];
        dp_json_escape(esc, sizeof(esc), msg);
        snprintf(cmd, sizeof(cmd), "{\"cmd\":\"fw_status\",\"state\":\"error\",\"pct\":0,\"msg\":\"%s\"}", esc);
        dp_net_send_cmd_all(cmd);
    }
}

static const char *find_json_val(const char *line, const char *key)
{
    char pat[48];
    snprintf(pat, sizeof(pat), "\"%s\"", key);
    const char *p = strstr(line, pat);
    if (!p) return NULL;
    p += strlen(pat);
    while (*p == ' ' || *p == '\t') p++;
    if (*p != ':') return NULL;
    p++;
    while (*p == ' ' || *p == '\t') p++;
    return p;
}

static bool extract_str(const char *line, const char *key, char *out, size_t cap)
{
    const char *v = find_json_val(line, key);
    if (!v || *v != '"') return false;
    v++;
    size_t i = 0;
    while (*v && *v != '"') {
        if (*v == '\\' && v[1]) v++;
        if (i + 1 < cap) out[i++] = *v;
        v++;
    }
    out[i] = '\0';
    return (*v == '"');
}

static bool extract_u64(const char *line, const char *key, size_t *out)
{
    const char *v = find_json_val(line, key);
    if (!v) return false;
    char *ep = NULL;
    unsigned long long val = strtoull(v, &ep, 10);
    if (ep == v) return false;
    *out = (size_t)val;
    return true;
}

static int b64_val(unsigned char c)
{
    if (c >= 'A' && c <= 'Z') return c - 'A';
    if (c >= 'a' && c <= 'z') return c - 'a' + 26;
    if (c >= '0' && c <= '9') return c - '0' + 52;
    if (c == '+') return 62;
    if (c == '/') return 63;
    return -1;
}

static size_t decode_b64_span(const char *src, size_t len, uint8_t *dst, size_t cap)
{
    uint32_t acc = 0;
    int bits = 0;
    size_t o = 0;
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)src[i];
        if (c == '=') break;
        int v = b64_val(c);
        if (v < 0) continue;
        acc = (acc << 6) | (uint32_t)v;
        bits += 6;
        if (bits >= 8) {
            bits -= 8;
            if (o < cap) dst[o++] = (uint8_t)((acc >> bits) & 0xFFu);
        }
    }
    return o;
}

bool dp_fw_ota_handle_line(const char *line, const char *req_token)
{
    if (!line || line[0] != '{') return false;
    char cmd[32];
    if (!extract_str(line, "cmd", cmd, sizeof(cmd))) {
        return false;
    }
    bool is_ota = (strcmp(cmd, "fw_begin") == 0 ||
                   strcmp(cmd, "fw_chunk") == 0 ||
                   strcmp(cmd, "fw_commit") == 0);
    if (!is_ota) {
        return false;
    }

    /* L'OTA sostituisce un binario che gira come root: senza codice di sicurezza (token LAN)
     * chiunque sulla rete potrebbe installare un programma qualsiasi. Senza token si rifiuta. */
    if (!req_token || req_token[0] == '\0') {
        ota_abort("Imposta il codice di sicurezza (Sistema) per aggiornare il firmware");
        return true;
    }
    {
        char tok[32] = "";
        extract_str(line, "token", tok, sizeof(tok));
        if (strcmp(tok, req_token) != 0) {
            ota_abort("Codice di sicurezza non valido per l'aggiornamento");
            return true;
        }
    }

    if (strcmp(cmd, "fw_begin") == 0) {
        ota_abort(NULL);
        size_t sz = 0;
        char sha[65] = "";
        if (!extract_u64(line, "size", &sz) || sz == 0 || sz > 16u * 1024u * 1024u ||
            !extract_str(line, "sha256", sha, sizeof(sha)) || strlen(sha) != 64) {
            ota_abort("Intestazione firmware non valida");
            return true;
        }

#ifdef _WIN32
        snprintf(g_ota.target_path, sizeof(g_ota.target_path), "desk_panel_ota_dryrun.bin");
#else
        ssize_t rlen = readlink("/proc/self/exe", g_ota.target_path, sizeof(g_ota.target_path) - 1);
        if (rlen <= 0) {
            snprintf(g_ota.target_path, sizeof(g_ota.target_path), "/home/root/desk_panel/desk_panel");
        } else {
            g_ota.target_path[rlen] = '\0';
        }
#endif
        snprintf(g_ota.tmp_path, sizeof(g_ota.tmp_path), "%s.new", g_ota.target_path);
#ifdef _WIN32
        g_ota.fp = fopen(g_ota.tmp_path, "wb");
#else
        g_ota.fp = fopen(g_ota.tmp_path, "wbe"); /* "e" = O_CLOEXEC */
#endif
        if (!g_ota.fp) {
            ota_abort("Impossibile aprire il file temporaneo sulla board");
            return true;
        }

        sha256_init(&g_ota.sha);
        g_ota.expected_size = sz;
        g_ota.received_size = 0;
        g_ota.expected_seq  = 0;
        g_ota.last_pct      = 0;
        for (int i = 0; i < 64; i++) {
            char c = sha[i];
            if (c >= 'A' && c <= 'F') c = (char)(c - 'A' + 'a');
            g_ota.expected_sha[i] = c;
        }
        g_ota.expected_sha[64] = '\0';
        g_ota.active = true;

        dp_net_send_cmd_all("{\"cmd\":\"fw_status\",\"state\":\"sending\",\"pct\":0,\"msg\":\"Pronto a ricevere\"}");
        return true;
    }

    if (strcmp(cmd, "fw_chunk") == 0) {
        if (!g_ota.active || !g_ota.fp) {
            ota_abort("Sessione OTA non attiva");
            return true;
        }
        size_t seq = 0;
        if (!extract_u64(line, "seq", &seq) || (int)seq != g_ota.expected_seq) {
            ota_abort("Sequenza chunk errata");
            return true;
        }
        const char *bv = find_json_val(line, "b64");
        if (!bv || *bv != '"') {
            ota_abort("Payload b64 mancante");
            return true;
        }
        bv++;
        const char *be = strchr(bv, '"');
        if (!be || (size_t)(be - bv) > 32768u) {
            ota_abort("Chunk b64 non valido");
            return true;
        }
        static uint8_t raw[20 * 1024];
        size_t raw_len = decode_b64_span(bv, (size_t)(be - bv), raw, sizeof(raw));
        if (raw_len == 0 || g_ota.received_size + raw_len > g_ota.expected_size) {
            ota_abort("Dimensione firmware incoerente");
            return true;
        }
        if (fwrite(raw, 1, raw_len, g_ota.fp) != raw_len) {
            ota_abort("Errore scrittura su microSD");
            return true;
        }
        sha256_update(&g_ota.sha, raw, raw_len);
        g_ota.received_size += raw_len;
        g_ota.expected_seq++;

        int pct = (int)((g_ota.received_size * 100u) / g_ota.expected_size);
        if (pct >= g_ota.last_pct + 5 || pct == 100) {
            g_ota.last_pct = pct;
            char msg[160];
            snprintf(msg, sizeof(msg), "{\"cmd\":\"fw_status\",\"state\":\"sending\",\"pct\":%d,\"msg\":\"Ricevuto %d%%\"}", pct, pct);
            dp_net_send_cmd_all(msg);
        }
        return true;
    }

    /* fw_commit */
    if (!g_ota.active || !g_ota.fp) {
        ota_abort("Nessun file OTA da confermare");
        return true;
    }
    fflush(g_ota.fp);
#ifndef _WIN32
    fsync(fileno(g_ota.fp));
#endif
    fclose(g_ota.fp);
    g_ota.fp = NULL;

    if (g_ota.received_size != g_ota.expected_size) {
        ota_abort("Dimensione finale non corrispondente");
        return true;
    }
    char got_hex[65];
    sha256_final_hex(&g_ota.sha, got_hex);
    if (strcmp(got_hex, g_ota.expected_sha) != 0) {
        ota_abort("Verifica SHA-256 fallita");
        return true;
    }

#ifndef _WIN32
    if (chmod(g_ota.tmp_path, 0755) != 0 || rename(g_ota.tmp_path, g_ota.target_path) != 0) {
        ota_abort("Errore sostituzione binario");
        return true;
    }
    g_ota.active = false;
    dp_net_send_cmd_all("{\"cmd\":\"fw_status\",\"state\":\"done\",\"pct\":100,\"msg\":\"Firmware installato, riavvio in corso...\"}");
    g_pending_restart = 1;
#else
    remove(g_ota.tmp_path);
    g_ota.active = false;
    dp_net_send_cmd_all("{\"cmd\":\"fw_status\",\"state\":\"done\",\"pct\":100,\"msg\":\"Verifica SHA-256 OK (simulatore Win32)\"}");
#endif
    return true;
}

int dp_fw_ota_take_pending_restart(void)
{
    return atomic_exchange(&g_pending_restart, 0);
}
