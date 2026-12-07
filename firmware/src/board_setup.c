#ifndef _WIN32
    #ifndef _DEFAULT_SOURCE
        #define _DEFAULT_SOURCE
    #endif
    #ifndef _GNU_SOURCE
        #define _GNU_SOURCE /* accept4(), pipe2() con CLOEXEC */
    #endif
    #ifndef _POSIX_C_SOURCE
        #define _POSIX_C_SOURCE 200809L
    #endif
#endif

#include "board_setup.h"
#include "net_rx.h"
#include "protocol.h"

#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef _WIN32
    #include <arpa/inet.h>
    #include <errno.h>
    #include <fcntl.h>
    #include <ifaddrs.h>
    #include <netinet/in.h>
    #include <pthread.h>
    #include <spawn.h>
    #include <sys/stat.h>
    #include <sys/types.h>
    #include <sys/wait.h>
    #include <time.h>
    #include <unistd.h>
    extern char **environ;
#endif

/* ==================== Azzeramento sicuro memoria temporanea ==================== */

static void secure_zero(void *ptr, size_t len)
{
    volatile uint8_t *p = (volatile uint8_t *)ptr;
    while (len--) {
        *p++ = 0;
    }
}

/* ==================== Validazione UTF-8, SSID e Password ==================== */

bool dp_utf8_is_valid(const char *s, size_t len)
{
    if (!s) return false;
    const unsigned char *u = (const unsigned char *)s;
    size_t i = 0;
    while (i < len) {
        unsigned char b0 = u[i];
        if (b0 <= 0x7Fu) {
            i += 1;
        } else if (b0 >= 0xC2u && b0 <= 0xDFu) {
            if (i + 1 >= len) return false;
            if ((u[i + 1] & 0xC0u) != 0x80u) return false;
            i += 2;
        } else if (b0 == 0xE0u) {
            if (i + 2 >= len) return false;
            if (u[i + 1] < 0xA0u || u[i + 1] > 0xBFu) return false;
            if ((u[i + 2] & 0xC0u) != 0x80u) return false;
            i += 3;
        } else if ((b0 >= 0xE1u && b0 <= 0xECu) || (b0 >= 0xEEu && b0 <= 0xEFu)) {
            if (i + 2 >= len) return false;
            if ((u[i + 1] & 0xC0u) != 0x80u || (u[i + 2] & 0xC0u) != 0x80u) return false;
            i += 3;
        } else if (b0 == 0xEDu) {
            /* U+D800..U+DFFF (surrogati UTF-16) non validi in UTF-8 */
            if (i + 2 >= len) return false;
            if (u[i + 1] < 0x80u || u[i + 1] > 0x9Fu) return false;
            if ((u[i + 2] & 0xC0u) != 0x80u) return false;
            i += 3;
        } else if (b0 == 0xF0u) {
            if (i + 3 >= len) return false;
            if (u[i + 1] < 0x90u || u[i + 1] > 0xBFu) return false;
            if ((u[i + 2] & 0xC0u) != 0x80u || (u[i + 3] & 0xC0u) != 0x80u) return false;
            i += 4;
        } else if (b0 >= 0xF1u && b0 <= 0xF3u) {
            if (i + 3 >= len) return false;
            if ((u[i + 1] & 0xC0u) != 0x80u || (u[i + 2] & 0xC0u) != 0x80u ||
                (u[i + 3] & 0xC0u) != 0x80u) {
                return false;
            }
            i += 4;
        } else if (b0 == 0xF4u) {
            if (i + 3 >= len) return false;
            if (u[i + 1] < 0x80u || u[i + 1] > 0x8Fu) return false;
            if ((u[i + 2] & 0xC0u) != 0x80u || (u[i + 3] & 0xC0u) != 0x80u) return false;
            i += 4;
        } else {
            return false;
        }
    }
    return true;
}

bool dp_validate_wifi_ssid(const char *ssid)
{
    if (!ssid) return false;
    size_t len = strlen(ssid);
    if (len < 1 || len > 32) return false;
    if (!dp_utf8_is_valid(ssid, len)) return false;

    const unsigned char *u = (const unsigned char *)ssid;
    for (size_t i = 0; i < len; i++) {
        if (u[i] < 0x20u || u[i] == 0x7Fu || u[i] == '"') {
            return false;
        }
        /* Caratteri di controllo Unicode C1 (U+0080..U+009F = 0xC2 0x80..0x9F) */
        if (u[i] == 0xC2u && (i + 1) < len && u[i + 1] >= 0x80u && u[i + 1] <= 0x9Fu) {
            return false;
        }
    }
    return true;
}

bool dp_validate_wifi_psk(const char *psk)
{
    if (!psk) return false;
    size_t len = strlen(psk);
    if (len < 8 || len > 63) return false;
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)psk[i];
        if (c < 0x20u || c > 0x7Eu) {
            return false;
        }
    }
    return true;
}

bool dp_validate_ssh_password(const char *password)
{
    if (!password) return false;
    size_t len = strlen(password);
    if (len < 8 || len > 64) return false;
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)password[i];
        if (c < 0x20u || c > 0x7Eu || c == ':') {
            return false;
        }
    }
    return true;
}

bool dp_setup_is_authorized(bool via_usb, const char *req_token, const char *cmd_token)
{
    if (via_usb) {
        return true;
    }
    if (req_token && req_token[0] != '\0' && cmd_token && strcmp(cmd_token, req_token) == 0) {
        return true;
    }
    return false;
}

/* ==================== FIPS 180-4 SHA-1 + HMAC-SHA1 + PBKDF2-SHA1 ==================== */

typedef struct {
    uint32_t state[5];
    uint64_t bitlen;
    uint8_t  data[64];
    size_t   datalen;
} sha1_ctx_t;

#define ROL32(a, b) (((a) << (b)) | ((a) >> (32 - (b))))

static void sha1_transform(sha1_ctx_t *ctx, const uint8_t data[64])
{
    uint32_t w[80];
    for (int i = 0, j = 0; i < 16; i++, j += 4) {
        w[i] = ((uint32_t)data[j] << 24) | ((uint32_t)data[j + 1] << 16) |
               ((uint32_t)data[j + 2] << 8) | ((uint32_t)data[j + 3]);
    }
    for (int i = 16; i < 80; i++) {
        uint32_t x = w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16];
        w[i] = ROL32(x, 1);
    }

    uint32_t a = ctx->state[0];
    uint32_t b = ctx->state[1];
    uint32_t c = ctx->state[2];
    uint32_t d = ctx->state[3];
    uint32_t e = ctx->state[4];

    for (int i = 0; i < 80; i++) {
        uint32_t f, k;
        if (i < 20) {
            f = (b & c) | ((~b) & d);
            k = 0x5A827999u;
        } else if (i < 40) {
            f = b ^ c ^ d;
            k = 0x6ED9EBA1u;
        } else if (i < 60) {
            f = (b & c) | (b & d) | (c & d);
            k = 0x8F1BBCDCu;
        } else {
            f = b ^ c ^ d;
            k = 0xCA62C1D6u;
        }
        uint32_t temp = ROL32(a, 5) + f + e + k + w[i];
        e = d;
        d = c;
        c = ROL32(b, 30);
        b = a;
        a = temp;
    }

    ctx->state[0] += a;
    ctx->state[1] += b;
    ctx->state[2] += c;
    ctx->state[3] += d;
    ctx->state[4] += e;
    secure_zero(w, sizeof(w));
}

static void sha1_init(sha1_ctx_t *ctx)
{
    ctx->datalen  = 0;
    ctx->bitlen   = 0;
    ctx->state[0] = 0x67452301u;
    ctx->state[1] = 0xEFCDAB89u;
    ctx->state[2] = 0x98BADCFEu;
    ctx->state[3] = 0x10325476u;
    ctx->state[4] = 0xC3D2E1F0u;
}

static void sha1_update(sha1_ctx_t *ctx, const uint8_t *data, size_t len)
{
    for (size_t i = 0; i < len; i++) {
        ctx->data[ctx->datalen++] = data[i];
        if (ctx->datalen == 64) {
            sha1_transform(ctx, ctx->data);
            ctx->bitlen += 512;
            ctx->datalen = 0;
        }
    }
}

static void sha1_final(sha1_ctx_t *ctx, uint8_t digest[20])
{
    size_t i = ctx->datalen;
    uint64_t total_bits = ctx->bitlen + (uint64_t)ctx->datalen * 8ULL;

    if (ctx->datalen < 56) {
        ctx->data[i++] = 0x80u;
        while (i < 56) ctx->data[i++] = 0;
    } else {
        ctx->data[i++] = 0x80u;
        while (i < 64) ctx->data[i++] = 0;
        sha1_transform(ctx, ctx->data);
        memset(ctx->data, 0, 56);
    }
    for (int k = 0; k < 8; k++) {
        ctx->data[63 - k] = (uint8_t)(total_bits >> (k * 8));
    }
    sha1_transform(ctx, ctx->data);

    for (int w = 0; w < 5; w++) {
        digest[w * 4 + 0] = (uint8_t)((ctx->state[w] >> 24) & 0xFFu);
        digest[w * 4 + 1] = (uint8_t)((ctx->state[w] >> 16) & 0xFFu);
        digest[w * 4 + 2] = (uint8_t)((ctx->state[w] >> 8) & 0xFFu);
        digest[w * 4 + 3] = (uint8_t)(ctx->state[w] & 0xFFu);
    }
}

static void hmac_sha1_prekeyed(const sha1_ctx_t *ipad_ctx,
                               const sha1_ctx_t *opad_ctx,
                               const uint8_t *msg,
                               size_t msg_len,
                               uint8_t out[20])
{
    sha1_ctx_t inner = *ipad_ctx;
    uint8_t inner_hash[20];
    sha1_update(&inner, msg, msg_len);
    sha1_final(&inner, inner_hash);

    sha1_ctx_t outer = *opad_ctx;
    sha1_update(&outer, inner_hash, sizeof(inner_hash));
    sha1_final(&outer, out);

    secure_zero(&inner, sizeof(inner));
    secure_zero(&outer, sizeof(outer));
    secure_zero(inner_hash, sizeof(inner_hash));
}

void dp_pbkdf2_sha1_wpa(const char *psk, const char *ssid, char out_hex[65])
{
    if (!out_hex) return;
    out_hex[0] = '\0';
    if (!psk || !ssid) return;

    size_t psk_len  = strlen(psk);
    size_t ssid_len = strlen(ssid);

    uint8_t key_block[64];
    memset(key_block, 0, sizeof(key_block));
    if (psk_len > 64) {
        sha1_ctx_t kc;
        sha1_init(&kc);
        sha1_update(&kc, (const uint8_t *)psk, psk_len);
        sha1_final(&kc, key_block);
        secure_zero(&kc, sizeof(kc));
    } else {
        memcpy(key_block, psk, psk_len);
    }

    uint8_t ipad[64], opad[64];
    for (int i = 0; i < 64; i++) {
        ipad[i] = (uint8_t)(key_block[i] ^ 0x36u);
        opad[i] = (uint8_t)(key_block[i] ^ 0x5Cu);
    }

    sha1_ctx_t ipad_ctx, opad_ctx;
    sha1_init(&ipad_ctx);
    sha1_update(&ipad_ctx, ipad, sizeof(ipad));
    sha1_init(&opad_ctx);
    sha1_update(&opad_ctx, opad, sizeof(opad));

    uint8_t derived[32];
    uint8_t salt_blk[36];
    uint8_t u[20], acc[20];

    if (ssid_len > 32) ssid_len = 32;
    memcpy(salt_blk, ssid, ssid_len);

    for (uint32_t blk = 1; blk <= 2; blk++) {
        salt_blk[ssid_len + 0] = 0;
        salt_blk[ssid_len + 1] = 0;
        salt_blk[ssid_len + 2] = 0;
        salt_blk[ssid_len + 3] = (uint8_t)blk;

        hmac_sha1_prekeyed(&ipad_ctx, &opad_ctx, salt_blk, ssid_len + 4, u);
        memcpy(acc, u, 20);
        for (int iter = 1; iter < 4096; iter++) {
            hmac_sha1_prekeyed(&ipad_ctx, &opad_ctx, u, 20, u);
            for (int k = 0; k < 20; k++) {
                acc[k] ^= u[k];
            }
        }
        size_t copy_off = (blk - 1) * 20u;
        size_t copy_len = (blk == 1) ? 20u : 12u;
        memcpy(derived + copy_off, acc, copy_len);
    }

    static const char hx[] = "0123456789abcdef";
    for (int i = 0; i < 32; i++) {
        out_hex[i * 2 + 0] = hx[derived[i] >> 4];
        out_hex[i * 2 + 1] = hx[derived[i] & 0x0Fu];
    }
    out_hex[64] = '\0';

    secure_zero(key_block, sizeof(key_block));
    secure_zero(ipad, sizeof(ipad));
    secure_zero(opad, sizeof(opad));
    secure_zero(&ipad_ctx, sizeof(ipad_ctx));
    secure_zero(&opad_ctx, sizeof(opad_ctx));
    secure_zero(derived, sizeof(derived));
    secure_zero(salt_blk, sizeof(salt_blk));
    secure_zero(u, sizeof(u));
    secure_zero(acc, sizeof(acc));
}

int dp_format_wpa_conf(const char *ssid, const char psk_hex[65], char *out, size_t cap)
{
    if (!ssid || !psk_hex || !out || cap < 128) return -1;
    if (!dp_validate_wifi_ssid(ssid) || strlen(psk_hex) != 64) return -1;
    for (int i = 0; i < 64; i++) {
        char c = psk_hex[i];
        bool ok = (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f');
        if (!ok) return -1;
    }

    size_t len = strlen(ssid);
    bool plain_ascii = true;
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)ssid[i];
        if (c < 0x20u || c > 0x7Eu || c == '"' || c == '\\') {
            plain_ascii = false;
            break;
        }
    }

    char ssid_line[80];
    if (plain_ascii) {
        snprintf(ssid_line, sizeof(ssid_line), "ssid=\"%s\"", ssid);
    } else {
        static const char hx[] = "0123456789abcdef";
        size_t o = 5;
        memcpy(ssid_line, "ssid=", 5);
        for (size_t i = 0; i < len && o + 2 < sizeof(ssid_line); i++) {
            unsigned char b = (unsigned char)ssid[i];
            ssid_line[o++] = hx[b >> 4];
            ssid_line[o++] = hx[b & 0x0Fu];
        }
        ssid_line[o] = '\0';
    }

    int n = snprintf(out, cap,
                     "ctrl_interface=/var/run/wpa_supplicant\n"
                     "update_config=1\n"
                     "network={\n"
                     "\t%s\n"
                     "\tpsk=%s\n"
                     "}\n",
                     ssid_line, psk_hex);
    if (n <= 0 || (size_t)n >= cap) {
        return -1;
    }
    return n;
}

/* ==================== Parser output `iw dev wlan0 scan` ==================== */

static int hex_val(char c)
{
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return 10 + (c - 'a');
    if (c >= 'A' && c <= 'F') return 10 + (c - 'A');
    return -1;
}

static void unescape_iw_ssid(const char *raw, size_t raw_len, char *out, size_t cap)
{
    size_t o = 0;
    for (size_t i = 0; i < raw_len && o + 1 < cap; i++) {
        if (raw[i] == '\\' && i + 1 < raw_len) {
            if (raw[i + 1] == 'x' && i + 3 < raw_len) {
                int h1 = hex_val(raw[i + 2]);
                int h2 = hex_val(raw[i + 3]);
                if (h1 >= 0 && h2 >= 0) {
                    out[o++] = (char)((h1 << 4) | h2);
                    i += 3;
                    continue;
                }
            } else if (raw[i + 1] == '\\') {
                out[o++] = '\\';
                i += 1;
                continue;
            }
        }
        out[o++] = raw[i];
    }
    out[o] = '\0';
}

static bool line_has_word(const char *line, const char *word)
{
    size_t wlen = strlen(word);
    const char *p = line;
    while ((p = strstr(p, word)) != NULL) {
        bool left_ok = (p == line) || (p[-1] == ' ' || p[-1] == '\t' || p[-1] == ':');
        char r = p[wlen];
        bool right_ok = (r == '\0' || r == ' ' || r == '\t' || r == '\r' || r == '\n');
        if (left_ok && right_ok) return true;
        p += wlen;
    }
    return false;
}

static void commit_bss_entry(dp_wifi_net_t *list, int *cnt, int max_cap,
                             bool has_bss, const char *ssid, int dbm, int freq, bool secure)
{
    if (!has_bss || !ssid[0]) return;
    if (freq > 0 && (freq < 2400 || freq > 2500)) return;
    if (!dp_validate_wifi_ssid(ssid)) return;
    if (dbm == 0) dbm = -90;

    for (int i = 0; i < *cnt; i++) {
        if (strcmp(list[i].ssid, ssid) == 0) {
            if (dbm > list[i].dbm) {
                list[i].dbm = dbm;
            }
            if (secure) {
                list[i].secure = true;
            }
            return;
        }
    }

    if (*cnt < max_cap) {
        snprintf(list[*cnt].ssid, sizeof(list[*cnt].ssid), "%s", ssid);
        list[*cnt].dbm    = dbm;
        list[*cnt].secure = secure;
        (*cnt)++;
    } else {
        /* Sostituisce la rete piu' debole se la nuova ha segnale migliore */
        int worst = 0;
        for (int i = 1; i < *cnt; i++) {
            if (list[i].dbm < list[worst].dbm) worst = i;
        }
        if (dbm > list[worst].dbm) {
            snprintf(list[worst].ssid, sizeof(list[worst].ssid), "%s", ssid);
            list[worst].dbm    = dbm;
            list[worst].secure = secure;
        }
    }
}

int dp_parse_iw_scan_output(const char *text, dp_wifi_net_t *out, int max_nets)
{
    if (!text || !out || max_nets <= 0) return 0;
    if (max_nets > DP_WIFI_SCAN_MAX) max_nets = DP_WIFI_SCAN_MAX;

    dp_wifi_net_t pool[64];
    int pool_cnt = 0;

    bool has_bss   = false;
    char cur_ssid[40] = "";
    int  cur_dbm   = -90;
    int  cur_freq  = 0;
    bool cur_sec   = false;

    const char *p = text;
    while (*p) {
        const char *eol = strchr(p, '\n');
        size_t llen = eol ? (size_t)(eol - p) : strlen(p);
        while (llen > 0 && p[llen - 1] == '\r') llen--;

        if (llen >= 4 && memcmp(p, "BSS ", 4) == 0) {
            commit_bss_entry(pool, &pool_cnt, 64, has_bss, cur_ssid, cur_dbm, cur_freq, cur_sec);
            has_bss     = true;
            cur_ssid[0] = '\0';
            cur_dbm     = -90;
            cur_freq    = 0;
            cur_sec     = false;
        } else if (has_bss && llen > 0) {
            const char *t = p;
            size_t tlen = llen;
            while (tlen > 0 && (*t == ' ' || *t == '\t')) {
                t++;
                tlen--;
            }
            if (tlen >= 6 && memcmp(t, "SSID: ", 6) == 0) {
                unescape_iw_ssid(t + 6, tlen - 6, cur_ssid, sizeof(cur_ssid));
            } else if (tlen >= 8 && memcmp(t, "signal: ", 8) == 0) {
                double sig = strtod(t + 8, NULL);
                if (sig < -1.0 && sig > -120.0) {
                    cur_dbm = (int)(sig - 0.5);
                }
            } else if (tlen >= 6 && memcmp(t, "freq: ", 6) == 0) {
                cur_freq = atoi(t + 6);
            } else if ((tlen >= 4 && memcmp(t, "RSN:", 4) == 0) ||
                       (tlen >= 4 && memcmp(t, "WPA:", 4) == 0)) {
                cur_sec = true;
            } else if (tlen >= 11 && memcmp(t, "capability:", 11) == 0) {
                char cap_line[160];
                size_t cl = (tlen < sizeof(cap_line) - 1) ? tlen : (sizeof(cap_line) - 1);
                memcpy(cap_line, t, cl);
                cap_line[cl] = '\0';
                if (line_has_word(cap_line, "Privacy")) {
                    cur_sec = true;
                }
            }
        }

        if (!eol) break;
        p = eol + 1;
    }
    commit_bss_entry(pool, &pool_cnt, 64, has_bss, cur_ssid, cur_dbm, cur_freq, cur_sec);

    /* Ordina per potenza segnale decrescente (a parita', ordine alfabetico SSID) */
    for (int i = 0; i < pool_cnt; i++) {
        for (int j = i + 1; j < pool_cnt; j++) {
            if (pool[j].dbm > pool[i].dbm ||
                (pool[j].dbm == pool[i].dbm && strcmp(pool[j].ssid, pool[i].ssid) < 0)) {
                dp_wifi_net_t tmp = pool[i];
                pool[i] = pool[j];
                pool[j] = tmp;
            }
        }
    }

    int final_cnt = (pool_cnt < max_nets) ? pool_cnt : max_nets;
    memcpy(out, pool, (size_t)final_cnt * sizeof(dp_wifi_net_t));
    return final_cnt;
}

/* ==================== Parser JSON rigoroso per comandi setup ==================== */

static const char *skip_json_ws(const char *p, const char *end)
{
    while (p < end && (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n')) p++;
    return p;
}

static const char *find_top_json_val(const char *start, const char *end, const char *key)
{
    size_t klen = strlen(key);
    int depth = 0;
    bool in_str = false;
    for (const char *p = start; p < end; p++) {
        char c = *p;
        if (in_str) {
            if (c == '\\' && (p + 1) < end) p++;
            else if (c == '"') in_str = false;
            continue;
        }
        if (c == '"') {
            if (depth == 1 && (size_t)(end - (p + 1)) > klen &&
                memcmp(p + 1, key, klen) == 0 && p[1 + klen] == '"') {
                const char *after = skip_json_ws(p + 2 + klen, end);
                if (after < end && *after == ':') {
                    return skip_json_ws(after + 1, end);
                }
            }
            in_str = true;
        } else if (c == '{' || c == '[') {
            depth++;
        } else if (c == '}' || c == ']') {
            depth--;
        }
    }
    return NULL;
}

static bool extract_exact_json_str(const char *line, const char *key, char *out, size_t cap)
{
    if (!line || !out || cap == 0) return false;
    out[0] = '\0';
    size_t len = strlen(line);
    const char *start = skip_json_ws(line, line + len);
    const char *end = line + len;
    if (start >= end || *start != '{') return false;

    const char *v = find_top_json_val(start, end, key);
    if (!v || v >= end || *v != '"') return false;
    v++;

    size_t o = 0;
    while (v < end && *v != '"') {
        unsigned char c = (unsigned char)*v;
        if (c < 0x20u) {
            /* Caratteri di controllo non escapati non ammessi in JSON RFC 8259 */
            out[0] = '\0';
            return false;
        }
        if (c == '\\') {
            v++;
            if (v >= end) { out[0] = '\0'; return false; }
            char esc = *v;
            if (esc == 'u') {
                if (v + 4 >= end) { out[0] = '\0'; return false; }
                int h0 = hex_val(v[1]), h1 = hex_val(v[2]), h2 = hex_val(v[3]), h3 = hex_val(v[4]);
                if (h0 < 0 || h1 < 0 || h2 < 0 || h3 < 0) { out[0] = '\0'; return false; }
                uint32_t cp = (uint32_t)((h0 << 12) | (h1 << 8) | (h2 << 4) | h3);
                if (cp < 0x80u) {
                    if (o + 1 >= cap) { out[0] = '\0'; return false; }
                    out[o++] = (char)cp;
                } else if (cp < 0x800u) {
                    if (o + 2 >= cap) { out[0] = '\0'; return false; }
                    out[o++] = (char)(0xC0u | (cp >> 6));
                    out[o++] = (char)(0x80u | (cp & 0x3Fu));
                } else {
                    if (o + 3 >= cap) { out[0] = '\0'; return false; }
                    out[o++] = (char)(0xE0u | (cp >> 12));
                    out[o++] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
                    out[o++] = (char)(0x80u | (cp & 0x3Fu));
                }
                v += 5;
                continue;
            }
            char decoded;
            switch (esc) {
                case '"':  decoded = '"';  break;
                case '\\': decoded = '\\'; break;
                case '/':  decoded = '/';  break;
                case 'b':  decoded = '\b'; break;
                case 'f':  decoded = '\f'; break;
                case 'n':  decoded = '\n'; break;
                case 'r':  decoded = '\r'; break;
                case 't':  decoded = '\t'; break;
                default:   out[0] = '\0'; return false;
            }
            if (o + 1 >= cap) { out[0] = '\0'; return false; }
            out[o++] = decoded;
            v++;
            continue;
        }
        if (o + 1 >= cap) {
            /* Stringa piu' lunga del limite previsto: rifiuta invece di troncare silenziosamente */
            out[0] = '\0';
            return false;
        }
        out[o++] = (char)c;
        v++;
    }
    if (v >= end || *v != '"') {
        out[0] = '\0';
        return false;
    }
    out[o] = '\0';
    return true;
}

static bool extract_exact_json_bool(const char *line, const char *key, bool *out)
{
    if (!line || !out) return false;
    size_t len = strlen(line);
    const char *start = skip_json_ws(line, line + len);
    const char *end = line + len;
    if (start >= end || *start != '{') return false;
    const char *v = find_top_json_val(start, end, key);
    if (!v || v >= end) return false;
    if ((end - v) >= 4 && memcmp(v, "true", 4) == 0) {
        *out = true;
        return true;
    }
    if ((end - v) >= 5 && memcmp(v, "false", 5) == 0) {
        *out = false;
        return true;
    }
    return false;
}

/* ==================== Invio risposte e rilevamento OS ==================== */

static dp_setup_send_fn_t g_test_send_fn = NULL;
static int                g_force_os_mode = 0; /* 0 = reale, 1 = Buildroot, 2 = OpenSTLinux */
#ifndef _WIN32
static atomic_bool        g_wifi_busy = false;
#endif

void dp_board_setup_set_test_hooks(dp_setup_send_fn_t send_fn, int force_os_mode)
{
    g_test_send_fn  = send_fn;
    g_force_os_mode = force_os_mode;
}

static bool send_setup_reply(const char *json_cmd)
{
    if (g_test_send_fn) {
        return g_test_send_fn(json_cmd);
    }
    return dp_net_send_cmd_all(json_cmd);
}

static int detect_os_mode(void)
{
    if (g_force_os_mode != 0) {
        return g_force_os_mode;
    }
#ifndef _WIN32
    FILE *fp = fopen("/etc/os-release", "r");
    if (fp) {
        char line[128];
        bool is_br = false;
        while (fgets(line, (int)sizeof(line), fp)) {
            if (strstr(line, "Buildroot") || strstr(line, "buildroot")) {
                is_br = true;
                break;
            }
        }
        fclose(fp);
        return is_br ? 1 : 2;
    }
    return 2;
#else
    return 1; /* Simulatore Win32 */
#endif
}

static void send_wifi_status(const char *tok, const char *state, const char *ssid,
                             const char *ip, const char *reason, const char *msg)
{
    char etok[64], essid[96], eip[64], ereason[48], emsg[192];
    dp_json_escape(etok, sizeof(etok), tok ? tok : "");
    dp_json_escape(essid, sizeof(essid), ssid ? ssid : "");
    dp_json_escape(eip, sizeof(eip), ip ? ip : "");
    dp_json_escape(ereason, sizeof(ereason), reason ? reason : "");
    dp_json_escape(emsg, sizeof(emsg), msg ? msg : "");

    char cmd[768];
    snprintf(cmd, sizeof(cmd),
             "{\"cmd\":\"wifi_status\",\"token\":\"%s\",\"state\":\"%s\","
             "\"ssid\":\"%s\",\"ip\":\"%s\",\"reason\":\"%s\",\"msg\":\"%s\"}",
             etok, state, essid, eip, ereason, emsg);
    send_setup_reply(cmd);
}

static void send_ssh_status(const char *tok, const char *state, bool has_enabled,
                            bool enabled, const char *msg)
{
    char etok[64], emsg[192];
    dp_json_escape(etok, sizeof(etok), tok ? tok : "");
    dp_json_escape(emsg, sizeof(emsg), msg ? msg : "");

    char cmd[512];
    if (has_enabled) {
        snprintf(cmd, sizeof(cmd),
                 "{\"cmd\":\"ssh_status\",\"token\":\"%s\",\"state\":\"%s\","
                 "\"enabled\":%s,\"msg\":\"%s\"}",
                 etok, state, enabled ? "true" : "false", emsg);
    } else {
        snprintf(cmd, sizeof(cmd),
                 "{\"cmd\":\"ssh_status\",\"token\":\"%s\",\"state\":\"%s\",\"msg\":\"%s\"}",
                 etok, state, emsg);
    }
    send_setup_reply(cmd);
}

static void send_scan_result(const char *tok, const char *state, const char *msg,
                             const dp_wifi_net_t *nets, int net_cnt)
{
    char etok[64], emsg[192];
    dp_json_escape(etok, sizeof(etok), tok ? tok : "");
    dp_json_escape(emsg, sizeof(emsg), msg ? msg : "");

    char buf[3584];
    int pos = snprintf(buf, sizeof(buf),
                       "{\"cmd\":\"wifi_scan_result\",\"token\":\"%s\",\"state\":\"%s\","
                       "\"msg\":\"%s\",\"nets\":[",
                       etok, state, emsg);
    if (pos <= 0 || (size_t)pos >= sizeof(buf)) return;

    for (int i = 0; i < net_cnt; i++) {
        char essid[140];
        dp_json_escape(essid, sizeof(essid), nets[i].ssid);
        int n = snprintf(buf + pos, sizeof(buf) - (size_t)pos,
                         "%s{\"ssid\":\"%s\",\"dbm\":%d,\"secure\":%s}",
                         (i > 0) ? "," : "",
                         essid,
                         nets[i].dbm,
                         nets[i].secure ? "true" : "false");
        if (n <= 0 || (size_t)(pos + n + 4) >= sizeof(buf)) {
            break;
        }
        pos += n;
    }
    snprintf(buf + pos, sizeof(buf) - (size_t)pos, "]}");
    send_setup_reply(buf);
}

/* ==================== Esecuzione sicura processi su Linux (posix_spawn) ==================== */

#ifndef _WIN32
static const char *resolve_fixed_bin(const char *p1, const char *p2)
{
    if (p1 && access(p1, X_OK) == 0) return p1;
    if (p2 && access(p2, X_OK) == 0) return p2;
    return NULL;
}

static void sleep_ms_setup(uint32_t ms)
{
    struct timespec ts;
    ts.tv_sec  = (time_t)(ms / 1000u);
    ts.tv_nsec = (long)(ms % 1000u) * 1000000L;
    while (nanosleep(&ts, &ts) == -1 && errno == EINTR) {
    }
}

/* Esegue un binario fisso senza shell e cattura stdout fino a out_cap - 1 byte */
static int spawn_capture_stdout(const char *bin_path, char *const argv[],
                                char *out, size_t out_cap)
{
    if (out && out_cap > 0) out[0] = '\0';
    if (!bin_path) return -1;

    int pipefd[2] = {-1, -1};
    if (pipe2(pipefd, O_CLOEXEC) != 0) return -1;

    int devnull = open("/dev/null", O_RDWR | O_CLOEXEC);
    posix_spawn_file_actions_t fa;
    posix_spawn_file_actions_init(&fa);
    if (devnull >= 0) {
        posix_spawn_file_actions_adddup2(&fa, devnull, STDIN_FILENO);
        posix_spawn_file_actions_adddup2(&fa, devnull, STDERR_FILENO);
    }
    posix_spawn_file_actions_adddup2(&fa, pipefd[1], STDOUT_FILENO);
    posix_spawn_file_actions_addclose(&fa, pipefd[0]);
    posix_spawn_file_actions_addclose(&fa, pipefd[1]);
    if (devnull >= 0) {
        posix_spawn_file_actions_addclose(&fa, devnull);
    }

    pid_t pid = -1;
    int rc = posix_spawn(&pid, bin_path, &fa, NULL, argv, environ);
    posix_spawn_file_actions_destroy(&fa);
    if (devnull >= 0) close(devnull);
    close(pipefd[1]);

    if (rc != 0) {
        close(pipefd[0]);
        return -1;
    }

    size_t total = 0;
    char tmp[1024];
    for (;;) {
        ssize_t n = read(pipefd[0], tmp, sizeof(tmp));
        if (n < 0) {
            if (errno == EINTR) continue;
            break;
        }
        if (n == 0) break;
        if (out && total + 1 < out_cap) {
            size_t avail = out_cap - 1 - total;
            size_t cp = ((size_t)n < avail) ? (size_t)n : avail;
            memcpy(out + total, tmp, cp);
            total += cp;
        }
    }
    if (out && out_cap > 0) {
        out[total] = '\0';
    }
    close(pipefd[0]);

    int wstatus = 0;
    while (waitpid(pid, &wstatus, 0) < 0 && errno == EINTR) {
    }
    if (WIFEXITED(wstatus)) {
        return WEXITSTATUS(wstatus);
    }
    return -1;
}

/* Esegue un binario fisso passando un buffer su stdin (es. chpasswd) */
static int spawn_with_stdin(const char *bin_path, char *const argv[],
                            const char *stdin_data, size_t stdin_len)
{
    if (!bin_path) return -1;

    int pipefd[2] = {-1, -1};
    if (pipe2(pipefd, O_CLOEXEC) != 0) return -1;

    int devnull = open("/dev/null", O_WRONLY | O_CLOEXEC);
    posix_spawn_file_actions_t fa;
    posix_spawn_file_actions_init(&fa);
    posix_spawn_file_actions_adddup2(&fa, pipefd[0], STDIN_FILENO);
    if (devnull >= 0) {
        posix_spawn_file_actions_adddup2(&fa, devnull, STDOUT_FILENO);
        posix_spawn_file_actions_adddup2(&fa, devnull, STDERR_FILENO);
        posix_spawn_file_actions_addclose(&fa, devnull);
    }
    posix_spawn_file_actions_addclose(&fa, pipefd[0]);
    posix_spawn_file_actions_addclose(&fa, pipefd[1]);

    pid_t pid = -1;
    int rc = posix_spawn(&pid, bin_path, &fa, NULL, argv, environ);
    posix_spawn_file_actions_destroy(&fa);
    if (devnull >= 0) close(devnull);
    close(pipefd[0]);

    if (rc != 0) {
        close(pipefd[1]);
        return -1;
    }

    size_t off = 0;
    while (off < stdin_len) {
        ssize_t w = write(pipefd[1], stdin_data + off, stdin_len - off);
        if (w < 0) {
            if (errno == EINTR) continue;
            break;
        }
        off += (size_t)w;
    }
    close(pipefd[1]);

    int wstatus = 0;
    while (waitpid(pid, &wstatus, 0) < 0 && errno == EINTR) {
    }
    if (WIFEXITED(wstatus)) {
        return WEXITSTATUS(wstatus);
    }
    return -1;
}

static bool read_wlan0_ipv4(char *ip_out, size_t cap)
{
    if (!ip_out || cap == 0) return false;
    ip_out[0] = '\0';

    struct ifaddrs *list = NULL;
    if (getifaddrs(&list) != 0) return false;

    bool found = false;
    for (struct ifaddrs *it = list; it; it = it->ifa_next) {
        if (!it->ifa_name || strcmp(it->ifa_name, "wlan0") != 0) continue;
        if (!it->ifa_addr || it->ifa_addr->sa_family != AF_INET) continue;
        const struct sockaddr_in *sin = (const struct sockaddr_in *)(const void *)it->ifa_addr;
        uint32_t host_ip = ntohl(sin->sin_addr.s_addr);
        /* Ignora indirizzi zero e link-local 169.254.x.x */
        if (host_ip == 0 || (host_ip >> 16) == 0xA9FEu) continue;
        if (inet_ntop(AF_INET, &sin->sin_addr, ip_out, (socklen_t)cap) != NULL) {
            found = true;
            break;
        }
    }
    freeifaddrs(list);
    return found;
}

static void inspect_wpa_log(bool *wrong_key_out, bool *associated_out)
{
    FILE *fp = fopen("/var/log/wpa_supplicant.log", "r");
    if (!fp) return;
    char line[256];
    int handshake_fails = 0;
    while (fgets(line, (int)sizeof(line), fp)) {
        if (strstr(line, "reason=WRONG_KEY") || strstr(line, "REASON=WRONG_KEY")) {
            *wrong_key_out = true;
        }
        if (strstr(line, "pre-shared key may be incorrect")) {
            handshake_fails++;
            if (handshake_fails >= 2) {
                *wrong_key_out = true;
            }
        }
        if (strstr(line, "CTRL-EVENT-CONNECTED")) {
            *associated_out = true;
        }
    }
    fclose(fp);
}

typedef struct {
    char tok[28];
} scan_job_t;

static void *wifi_scan_worker(void *arg)
{
    scan_job_t *job = (scan_job_t *)arg;

    const char *ip_bin = resolve_fixed_bin("/sbin/ip", "/usr/sbin/ip");
    if (ip_bin) {
        char *const up_argv[] = {(char *)"ip", (char *)"link", (char *)"set", (char *)"wlan0", (char *)"up", NULL};
        spawn_capture_stdout(ip_bin, up_argv, NULL, 0);
    }

    const char *iw_bin = resolve_fixed_bin("/usr/sbin/iw", "/sbin/iw");
    if (!iw_bin) {
        send_scan_result(job->tok, "error", "Utilità iw non disponibile sulla board", NULL, 0);
        free(job);
        g_wifi_busy = false;
        return NULL;
    }

    size_t out_cap = 128u * 1024u;
    char *scan_out = (char *)malloc(out_cap);
    if (!scan_out) {
        send_scan_result(job->tok, "error", "Memoria insufficiente per la scansione", NULL, 0);
        free(job);
        g_wifi_busy = false;
        return NULL;
    }

    int rc = -1;
    char *const scan_argv[] = {(char *)"iw", (char *)"dev", (char *)"wlan0", (char *)"scan", NULL};
    for (int attempt = 0; attempt < 3; attempt++) {
        rc = spawn_capture_stdout(iw_bin, scan_argv, scan_out, out_cap);
        if (rc == 0) break;
        sleep_ms_setup(600);
    }

    if (rc != 0) {
        send_scan_result(job->tok, "error", "Scansione Wi-Fi non riuscita (interfaccia occupata o assente)", NULL, 0);
    } else {
        dp_wifi_net_t nets[DP_WIFI_SCAN_MAX];
        int cnt = dp_parse_iw_scan_output(scan_out, nets, DP_WIFI_SCAN_MAX);
        send_scan_result(job->tok, "ok", "", nets, cnt);
    }

    free(scan_out);
    free(job);
    g_wifi_busy = false;
    return NULL;
}

typedef struct {
    char tok[32];
    char ssid[40];
    char psk_hex[65];
} set_wifi_job_t;

static bool write_wpa_conf_atomic(const char *ssid, const char psk_hex[65])
{
    char content[256];
    int clen = dp_format_wpa_conf(ssid, psk_hex, content, sizeof(content));
    if (clen <= 0) {
        secure_zero(content, sizeof(content));
        return false;
    }

    mkdir("/etc/wpa_supplicant", 0755);
    const char *tmp_path   = "/etc/wpa_supplicant/wpa_supplicant-wlan0.conf.tmp";
    const char *final_path = "/etc/wpa_supplicant/wpa_supplicant-wlan0.conf";

    int fd = open(tmp_path, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
    if (fd < 0) {
        secure_zero(content, sizeof(content));
        return false;
    }
    (void)fchmod(fd, 0600);

    size_t off = 0;
    bool write_ok = true;
    while (off < (size_t)clen) {
        ssize_t w = write(fd, content + off, (size_t)clen - off);
        if (w < 0) {
            if (errno == EINTR) continue;
            write_ok = false;
            break;
        }
        off += (size_t)w;
    }
    secure_zero(content, sizeof(content));

    if (!write_ok || fsync(fd) != 0) {
        close(fd);
        unlink(tmp_path);
        return false;
    }
    close(fd);

    if (rename(tmp_path, final_path) != 0) {
        unlink(tmp_path);
        return false;
    }

    int dfd = open("/etc/wpa_supplicant", O_RDONLY | O_CLOEXEC);
    if (dfd >= 0) {
        (void)fsync(dfd);
        close(dfd);
    }
    return true;
}

static void *set_wifi_worker(void *arg)
{
    set_wifi_job_t *job = (set_wifi_job_t *)arg;

    if (!write_wpa_conf_atomic(job->ssid, job->psk_hex)) {
        send_wifi_status(job->tok, "error", job->ssid, "", "write_error",
                         "Impossibile salvare la configurazione Wi-Fi sulla board");
        secure_zero(job, sizeof(*job));
        free(job);
        g_wifi_busy = false;
        return NULL;
    }
    secure_zero(job->psk_hex, sizeof(job->psk_hex));

    send_wifi_status(job->tok, "connecting", job->ssid, "", "", "Connessione alla rete Wi-Fi in corso...");

    const char *s41 = "/etc/init.d/S41wifi";
    if (access(s41, X_OK) != 0) {
        send_wifi_status(job->tok, "error", job->ssid, "", "no_service",
                         "Servizio di rete S41wifi non trovato");
        secure_zero(job, sizeof(*job));
        free(job);
        g_wifi_busy = false;
        return NULL;
    }

    char *const restart_argv[] = {(char *)s41, (char *)"restart", NULL};
    spawn_capture_stdout(s41, restart_argv, NULL, 0);

    const char *wpa_cli_bin = resolve_fixed_bin("/usr/sbin/wpa_cli", "/sbin/wpa_cli");
    bool associated = false;
    bool wrong_key  = false;
    char ip_buf[40] = "";

    /* Attesa fino a 30 secondi (60 cicli da 500 ms) */
    for (int step = 0; step < 60; step++) {
        sleep_ms_setup(500);

        inspect_wpa_log(&wrong_key, &associated);
        if (wpa_cli_bin && !associated) {
            char st_out[512];
            char *const st_argv[] = {(char *)"wpa_cli", (char *)"-i", (char *)"wlan0", (char *)"status", NULL};
            if (spawn_capture_stdout(wpa_cli_bin, st_argv, st_out, sizeof(st_out)) == 0) {
                if (strstr(st_out, "wpa_state=COMPLETED")) {
                    associated = true;
                }
            }
        }

        if (read_wlan0_ipv4(ip_buf, sizeof(ip_buf))) {
            send_wifi_status(job->tok, "connected", job->ssid, ip_buf, "", "Connesso alla rete Wi-Fi");
            secure_zero(job, sizeof(*job));
            free(job);
            g_wifi_busy = false;
            return NULL;
        }

        if (wrong_key && step >= 6) {
            break;
        }
    }

    if (wrong_key) {
        send_wifi_status(job->tok, "failed", job->ssid, "", "wrong_password",
                         "Password Wi-Fi errata");
    } else if (associated) {
        send_wifi_status(job->tok, "failed", job->ssid, "", "no_ip",
                         "Connesso alla rete, ma nessun indirizzo IP ricevuto entro 30 s");
    } else {
        send_wifi_status(job->tok, "failed", job->ssid, "", "not_found",
                         "Rete Wi-Fi non trovata o fuori portata (solo 2,4 GHz)");
    }

    secure_zero(job, sizeof(*job));
    free(job);
    g_wifi_busy = false;
    return NULL;
}
#endif /* !_WIN32 */

/* ==================== Gestione comandi PC -> Board ==================== */

bool dp_board_setup_handle_line(const char *line, const char *req_token, bool via_usb)
{
    if (!line || line[0] != '{') return false;

    char cmd[32];
    if (!extract_exact_json_str(line, "cmd", cmd, sizeof(cmd))) {
        return false;
    }

    bool is_scan = (strcmp(cmd, "wifi_scan") == 0);
    bool is_wifi = (strcmp(cmd, "set_wifi") == 0);
    bool is_ssh  = (strcmp(cmd, "set_ssh") == 0);
    if (!is_scan && !is_wifi && !is_ssh) {
        return false;
    }

    const char *reply_tok = req_token ? req_token : "";

    /* 1. Controllo autorizzazione: cavo fisico USB (usb0) oppure codice di sicurezza valido */
    char cmd_tok[32] = "";
    extract_exact_json_str(line, "token", cmd_tok, sizeof(cmd_tok));
    if (!dp_setup_is_authorized(via_usb, req_token, cmd_tok)) {
        const char *deny_msg = "Autorizzazione negata: collega la board via USB su CN7 o imposta il codice di sicurezza";
        if (is_scan) {
            send_scan_result(reply_tok, "error", deny_msg, NULL, 0);
        } else if (is_wifi) {
            send_wifi_status(reply_tok, "error", "", "", "unauthorized", deny_msg);
        } else {
            send_ssh_status(reply_tok, "error", false, false, deny_msg);
        }
        return true;
    }

    /* 2. Su OpenSTLinux i tre comandi non sono supportati (configurazione da sezione 4) */
    if (detect_os_mode() == 2) {
        const char *unsup_msg = "Funzione supportata solo sull'immagine Buildroot";
        if (is_scan) {
            send_scan_result(reply_tok, "unsupported", unsup_msg, NULL, 0);
        } else if (is_wifi) {
            send_wifi_status(reply_tok, "unsupported", "", "", "unsupported", unsup_msg);
        } else {
            send_ssh_status(reply_tok, "unsupported", false, false, unsup_msg);
        }
        return true;
    }

    /* 3. Comando wifi_scan */
    if (is_scan) {
        if (g_test_send_fn) {
            send_scan_result(reply_tok, "ok", "", NULL, 0);
            return true;
        }
#ifdef _WIN32
        static const dp_wifi_net_t sim_nets[3] = {
            {"Casa-2.4GHz", -48, true},
            {"Studio-WiFi", -63, true},
            {"Ospiti", -76, false},
        };
        send_scan_result(reply_tok, "ok", "", sim_nets, 3);
#else
        bool expected = false;
        if (!atomic_compare_exchange_strong(&g_wifi_busy, &expected, true)) {
            send_scan_result(reply_tok, "error", "Operazione Wi-Fi già in corso", NULL, 0);
            return true;
        }
        scan_job_t *job = (scan_job_t *)calloc(1, sizeof(scan_job_t));
        if (!job) {
            g_wifi_busy = false;
            send_scan_result(reply_tok, "error", "Memoria esaurita", NULL, 0);
            return true;
        }
        snprintf(job->tok, sizeof(job->tok), "%s", reply_tok);
        pthread_t th;
        pthread_attr_t attr;
        pthread_attr_init(&attr);
        pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
        if (pthread_create(&th, &attr, wifi_scan_worker, job) != 0) {
            pthread_attr_destroy(&attr);
            free(job);
            g_wifi_busy = false;
            send_scan_result(reply_tok, "error", "Impossibile avviare la scansione", NULL, 0);
            return true;
        }
        pthread_attr_destroy(&attr);
#endif
        return true;
    }

    /* 4. Comando set_wifi */
    if (is_wifi) {
        char ssid[40] = "";
        char psk[72]  = "";
        bool ok_s = extract_exact_json_str(line, "ssid", ssid, sizeof(ssid));
        bool ok_p = extract_exact_json_str(line, "psk", psk, sizeof(psk));

        if (!ok_s || !dp_validate_wifi_ssid(ssid)) {
            secure_zero(psk, sizeof(psk));
            send_wifi_status(reply_tok, "error", "", "", "invalid_ssid",
                             "SSID non valido (1-32 byte UTF-8, senza caratteri di controllo o virgolette)");
            return true;
        }
        if (!ok_p || !dp_validate_wifi_psk(psk)) {
            secure_zero(psk, sizeof(psk));
            send_wifi_status(reply_tok, "error", ssid, "", "invalid_psk",
                             "La password Wi-Fi deve avere da 8 a 63 caratteri ASCII stampabili");
            return true;
        }

        char psk_hex[65];
        dp_pbkdf2_sha1_wpa(psk, ssid, psk_hex);
        secure_zero(psk, sizeof(psk));

        if (g_test_send_fn) {
            secure_zero(psk_hex, sizeof(psk_hex));
            send_wifi_status(reply_tok, "connecting", ssid, "", "", "Connessione in corso...");
            return true;
        }

#ifdef _WIN32
        secure_zero(psk_hex, sizeof(psk_hex));
        send_wifi_status(reply_tok, "connecting", ssid, "", "", "Connessione in corso...");
        send_wifi_status(reply_tok, "connected", ssid, "192.168.1.135", "", "Connesso (simulatore)");
#else
        bool expected = false;
        if (!atomic_compare_exchange_strong(&g_wifi_busy, &expected, true)) {
            secure_zero(psk_hex, sizeof(psk_hex));
            send_wifi_status(reply_tok, "error", ssid, "", "busy",
                             "Operazione Wi-Fi già in corso, attendi qualche secondo");
            return true;
        }
        set_wifi_job_t *job = (set_wifi_job_t *)calloc(1, sizeof(set_wifi_job_t));
        if (!job) {
            secure_zero(psk_hex, sizeof(psk_hex));
            g_wifi_busy = false;
            send_wifi_status(reply_tok, "error", ssid, "", "oom", "Memoria esaurita");
            return true;
        }
        snprintf(job->tok, sizeof(job->tok), "%s", reply_tok);
        snprintf(job->ssid, sizeof(job->ssid), "%s", ssid);
        memcpy(job->psk_hex, psk_hex, sizeof(job->psk_hex));
        secure_zero(psk_hex, sizeof(psk_hex));

        pthread_t th;
        pthread_attr_t attr;
        pthread_attr_init(&attr);
        pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
        if (pthread_create(&th, &attr, set_wifi_worker, job) != 0) {
            pthread_attr_destroy(&attr);
            secure_zero(job, sizeof(*job));
            free(job);
            g_wifi_busy = false;
            send_wifi_status(reply_tok, "error", ssid, "", "spawn_error",
                             "Impossibile avviare la connessione Wi-Fi");
            return true;
        }
        pthread_attr_destroy(&attr);
#endif
        return true;
    }

    /* 5. Comando set_ssh */
    bool enabled = false;
    if (!extract_exact_json_bool(line, "enabled", &enabled)) {
        send_ssh_status(reply_tok, "error", false, false, "Parametro 'enabled' mancante");
        return true;
    }

    char ssh_pw[72] = "";
    if (enabled) {
        if (!extract_exact_json_str(line, "password", ssh_pw, sizeof(ssh_pw)) ||
            !dp_validate_ssh_password(ssh_pw)) {
            secure_zero(ssh_pw, sizeof(ssh_pw));
            send_ssh_status(reply_tok, "error", false, false,
                            "La password SSH deve avere da 8 a 64 caratteri ASCII stampabili senza ':'");
            return true;
        }
    }

    if (g_test_send_fn) {
        secure_zero(ssh_pw, sizeof(ssh_pw));
        send_ssh_status(reply_tok, "ok", true, enabled,
                        enabled ? "Accesso SSH attivato" : "Accesso SSH disattivato");
        return true;
    }

#ifdef _WIN32
    secure_zero(ssh_pw, sizeof(ssh_pw));
    send_ssh_status(reply_tok, "ok", true, enabled,
                    enabled ? "Accesso SSH attivato (simulatore)" : "Accesso SSH disattivato (simulatore)");
#else
    if (enabled) {
        const char *chpw_bin = resolve_fixed_bin("/usr/sbin/chpasswd", "/sbin/chpasswd");
        char chpw_line[84];
        int clen = snprintf(chpw_line, sizeof(chpw_line), "root:%s\n", ssh_pw);
        secure_zero(ssh_pw, sizeof(ssh_pw));
        if (!chpw_bin || clen <= 5 || (size_t)clen >= sizeof(chpw_line)) {
            secure_zero(chpw_line, sizeof(chpw_line));
            send_ssh_status(reply_tok, "error", false, false, "Utilità chpasswd non trovata sulla board");
            return true;
        }
        char *const chpw_argv[] = {(char *)"chpasswd", NULL};
        int pw_rc = spawn_with_stdin(chpw_bin, chpw_argv, chpw_line, (size_t)clen);
        secure_zero(chpw_line, sizeof(chpw_line));
        if (pw_rc != 0) {
            send_ssh_status(reply_tok, "error", false, false, "Impossibile aggiornare la password di root");
            return true;
        }

        mkdir("/etc/desk_panel", 0755);
        int ffd = open("/etc/desk_panel/ssh_enabled", O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
        if (ffd < 0) {
            send_ssh_status(reply_tok, "error", false, false, "Impossibile abilitare il flag SSH");
            return true;
        }
        (void)fsync(ffd);
        close(ffd);

        const char *s50 = "/etc/init.d/S50dropbear";
        if (access(s50, X_OK) == 0) {
            char *const db_argv[] = {(char *)s50, (char *)"restart", NULL};
            if (spawn_capture_stdout(s50, db_argv, NULL, 0) != 0) {
                send_ssh_status(reply_tok, "error", false, false, "Errore durante l'avvio di Dropbear SSH");
                return true;
            }
        }
        send_ssh_status(reply_tok, "ok", true, true, "Accesso SSH attivato");
    } else {
        secure_zero(ssh_pw, sizeof(ssh_pw));
        unlink("/etc/desk_panel/ssh_enabled");
        const char *s50 = "/etc/init.d/S50dropbear";
        if (access(s50, X_OK) == 0) {
            char *const db_argv[] = {(char *)s50, (char *)"stop", NULL};
            spawn_capture_stdout(s50, db_argv, NULL, 0);
        }
        send_ssh_status(reply_tok, "ok", true, false, "Accesso SSH disattivato");
    }
#endif
    return true;
}
