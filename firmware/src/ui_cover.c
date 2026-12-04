#include "ui_cover.h"
#include "src/libs/tjpgd/tjpgd.h"

#include <math.h>
#include <string.h>

#ifdef _WIN32
    #ifndef WIN32_LEAN_AND_MEAN
        #define WIN32_LEAN_AND_MEAN
    #endif
    #include <windows.h>
    static CRITICAL_SECTION s_cov_lock;
    static bool s_lock_inited = false;
    static void cov_lock_init(void) { if (!s_lock_inited) { InitializeCriticalSection(&s_cov_lock); s_lock_inited = true; } }
    static void cov_lock(void) { if (s_lock_inited) EnterCriticalSection(&s_cov_lock); }
    static void cov_unlock(void) { if (s_lock_inited) LeaveCriticalSection(&s_cov_lock); }
#else
    #include <pthread.h>
    static pthread_mutex_t s_cov_lock = PTHREAD_MUTEX_INITIALIZER;
    static void cov_lock_init(void) {}
    static void cov_lock(void) { pthread_mutex_lock(&s_cov_lock); }
    static void cov_unlock(void) { pthread_mutex_unlock(&s_cov_lock); }
#endif

#define MAX_COVER_JPG_BYTES 32768
#define MAX_SRC_DIM         320
#define DEMO_ART_ID         (-999)

static uint8_t s_pending_jpg[MAX_COVER_JPG_BYTES];
static size_t  s_pending_len = 0;
static int     s_pending_id  = 0;

static uint8_t s_local_jpg[MAX_COVER_JPG_BYTES];
static uint32_t s_src_px[MAX_SRC_DIM * MAX_SRC_DIM];
static int      s_src_w = 0;
static int      s_src_h = 0;

static uint32_t       s_big_px[DP_COVER_BIG_SZ * DP_COVER_BIG_SZ];
static uint32_t       s_mini_px[DP_COVER_MINI_SZ * DP_COVER_MINI_SZ];
static lv_image_dsc_t s_big_dsc;
static lv_image_dsc_t s_mini_dsc;
static int            s_decoded_id = 0;

typedef struct {
    const uint8_t *data;
    size_t         size;
    size_t         pos;
} jpg_mem_t;

static int b64_val(unsigned char c)
{
    if (c >= 'A' && c <= 'Z') return c - 'A';
    if (c >= 'a' && c <= 'z') return c - 'a' + 26;
    if (c >= '0' && c <= '9') return c - '0' + 52;
    if (c == '+') return 62;
    if (c == '/') return 63;
    return -1;
}

static size_t base64_decode(const char *src, size_t src_len, uint8_t *dst, size_t dst_cap)
{
    size_t out = 0;
    uint32_t acc = 0;
    int bits = 0;

    for (size_t i = 0; i < src_len; i++) {
        unsigned char c = (unsigned char)src[i];
        if (c == '=') break;
        int v = b64_val(c);
        if (v < 0) continue;
        acc = (acc << 6) | (uint32_t)v;
        bits += 6;
        if (bits >= 8) {
            bits -= 8;
            if (out >= dst_cap) return 0;
            dst[out++] = (uint8_t)((acc >> bits) & 0xFFu);
        }
    }
    return out;
}

static uint8_t rounded_alpha_aa(int x, int y, int size, float radius, bool *is_border_out)
{
    float fx = (float)x + 0.5f;
    float fy = (float)y + 0.5f;
    float cx = fx;
    float cy = fy;

    if (fx < radius) cx = radius;
    else if (fx > (float)size - radius) cx = (float)size - radius;

    if (fy < radius) cy = radius;
    else if (fy > (float)size - radius) cy = (float)size - radius;

    float dx = fx - cx;
    float dy = fy - cy;
    float dist = sqrtf(dx * dx + dy * dy);

    /* Bordo interno vetroso di 1 px lungo tutto il perimetro arrotondato */
    float edge_dist;
    if (dx == 0.0f && dy == 0.0f) {
        float m1 = fx < ((float)size - fx) ? fx : ((float)size - fx);
        float m2 = fy < ((float)size - fy) ? fy : ((float)size - fy);
        float m = m1 < m2 ? m1 : m2;
        edge_dist = radius - m;
    } else {
        edge_dist = dist;
    }

    if (is_border_out) {
        *is_border_out = (edge_dist >= (radius - 1.25f) && edge_dist <= radius + 0.5f);
    }

    if (dist <= radius - 0.6f) return 255;
    if (dist >= radius + 0.6f) return 0;
    float a = (radius + 0.6f - dist) / 1.2f;
    int ia = (int)(a * 255.0f + 0.5f);
    if (ia < 0) ia = 0;
    if (ia > 255) ia = 255;
    return (uint8_t)ia;
}

static void build_scaled_rounded(const uint32_t *src, int sw, int sh,
                                 uint32_t *dst, int dsize, float radius, bool inner_glass_edge)
{
    for (int y = 0; y < dsize; y++) {
        int sy0 = (y * sh) / dsize;
        int sy1 = ((y + 1) * sh) / dsize;
        if (sy1 <= sy0) sy1 = sy0 + 1;
        if (sy1 > sh) sy1 = sh;

        for (int x = 0; x < dsize; x++) {
            bool on_edge = false;
            uint8_t alpha = rounded_alpha_aa(x, y, dsize, radius, &on_edge);
            if (alpha == 0) {
                dst[y * dsize + x] = 0;
                continue;
            }

            int sx0 = (x * sw) / dsize;
            int sx1 = ((x + 1) * sw) / dsize;
            if (sx1 <= sx0) sx1 = sx0 + 1;
            if (sx1 > sw) sx1 = sw;

            uint32_t sr = 0, sg = 0, sb = 0, cnt = 0;
            for (int sy = sy0; sy < sy1; sy++) {
                const uint32_t *row = src + sy * sw;
                for (int sx = sx0; sx < sx1; sx++) {
                    uint32_t p = row[sx];
                    sr += (p >> 16) & 0xFFu;
                    sg += (p >> 8) & 0xFFu;
                    sb += p & 0xFFu;
                    cnt++;
                }
            }
            uint32_t r = sr / cnt;
            uint32_t g = sg / cnt;
            uint32_t b = sb / cnt;

            if (inner_glass_edge && on_edge) {
                /* Riflesso speculare Liquid Glass sul bordo della copertina */
                r = (r * 205u + 255u * 50u) / 255u;
                g = (g * 205u + 255u * 50u) / 255u;
                b = (b * 205u + 255u * 50u) / 255u;
            }

            dst[y * dsize + x] = ((uint32_t)alpha << 24) | (r << 16) | (g << 8) | b;
        }
    }
}

static size_t jpg_mem_infunc(JDEC *jd, uint8_t *buff, size_t ndata)
{
    jpg_mem_t *m = (jpg_mem_t *)jd->device;
    if (!m || m->pos >= m->size) {
        return 0;
    }
    size_t rem = m->size - m->pos;
    if (ndata > rem) {
        ndata = rem;
    }
    if (buff) {
        memcpy(buff, m->data + m->pos, ndata);
    }
    m->pos += ndata;
    return ndata;
}

static int jpg_mem_outfunc(JDEC *jd, void *bitmap, JRECT *rect)
{
    (void)jd;
    const uint8_t *src = (const uint8_t *)bitmap;
    int rw = (int)rect->right - (int)rect->left + 1;
    int rh = (int)rect->bottom - (int)rect->top + 1;

    for (int j = 0; j < rh; j++) {
        int dy = (int)rect->top + j;
        if (dy < 0 || dy >= s_src_h) continue;
        uint32_t *drow = s_src_px + dy * s_src_w;
        for (int i = 0; i < rw; i++) {
            int dx = (int)rect->left + i;
            const uint8_t *p = src + (j * rw + i) * 3;
            if (dx >= 0 && dx < s_src_w) {
                /* Nota: tjpgd di LVGL v9 emette BGR (p[0]=B, p[1]=G, p[2]=R) */
                drow[dx] = 0xFF000000u | ((uint32_t)p[2] << 16) | ((uint32_t)p[1] << 8) | (uint32_t)p[0];
            }
        }
    }
    return 1;
}

static bool decode_jpeg_to_covers(const uint8_t *jpg, size_t jpg_len)
{
    uint8_t work_pool[8192];
    JDEC jd;
    jpg_mem_t mctx = {.data = jpg, .size = jpg_len, .pos = 0};

    if (jd_prepare(&jd, jpg_mem_infunc, work_pool, sizeof(work_pool), &mctx) != JDR_OK) {
        return false;
    }
    if (jd.width < 16 || jd.height < 16 || jd.width > MAX_SRC_DIM || jd.height > MAX_SRC_DIM) {
        return false;
    }

    s_src_w = (int)jd.width;
    s_src_h = (int)jd.height;
    if (jd_decomp(&jd, jpg_mem_outfunc, 0) != JDR_OK) {
        return false;
    }

    build_scaled_rounded(s_src_px, s_src_w, s_src_h, s_big_px, DP_COVER_BIG_SZ, 18.0f, true);
    build_scaled_rounded(s_src_px, s_src_w, s_src_h, s_mini_px, DP_COVER_MINI_SZ, 12.0f, false);

    lv_image_cache_drop(&s_big_dsc);
    lv_image_cache_drop(&s_mini_dsc);
    return true;
}

static void generate_demo_cover(void)
{
    const int sz = 160;
    for (int y = 0; y < sz; y++) {
        float fy = (float)y / (float)(sz - 1);
        for (int x = 0; x < sz; x++) {
            float fx = (float)x / (float)(sz - 1);
            float dx = fx - 0.5f;
            float dy = fy - 0.5f;
            float r_dist = sqrtf(dx * dx + dy * dy);
            float wave = 0.5f + 0.5f * sinf(r_dist * 34.0f - fx * 3.0f);

            float r = 34.0f + 168.0f * (1.0f - fy) + 28.0f * wave;
            float g = 26.0f + 82.0f * fx + 18.0f * wave;
            float b = 92.0f + 138.0f * fy;
            if (r_dist < 0.14f) {
                r = 238.0f; g = 232.0f; b = 248.0f;
            }
            if (r > 255.0f) r = 255.0f;
            if (g > 255.0f) g = 255.0f;
            if (b > 255.0f) b = 255.0f;
            s_src_px[y * sz + x] = 0xFF000000u | ((uint32_t)r << 16) | ((uint32_t)g << 8) | (uint32_t)b;
        }
    }
    build_scaled_rounded(s_src_px, sz, sz, s_big_px, DP_COVER_BIG_SZ, 18.0f, true);
    build_scaled_rounded(s_src_px, sz, sz, s_mini_px, DP_COVER_MINI_SZ, 12.0f, false);
    lv_image_cache_drop(&s_big_dsc);
    lv_image_cache_drop(&s_mini_dsc);
}

void dp_cover_init(void)
{
    cov_lock_init();

    memset(&s_big_dsc, 0, sizeof(s_big_dsc));
    s_big_dsc.header.magic  = LV_IMAGE_HEADER_MAGIC;
    s_big_dsc.header.cf     = LV_COLOR_FORMAT_ARGB8888;
    s_big_dsc.header.w      = DP_COVER_BIG_SZ;
    s_big_dsc.header.h      = DP_COVER_BIG_SZ;
    s_big_dsc.header.stride = DP_COVER_BIG_SZ * 4;
    s_big_dsc.data_size     = sizeof(s_big_px);
    s_big_dsc.data          = (const uint8_t *)s_big_px;

    memset(&s_mini_dsc, 0, sizeof(s_mini_dsc));
    s_mini_dsc.header.magic  = LV_IMAGE_HEADER_MAGIC;
    s_mini_dsc.header.cf     = LV_COLOR_FORMAT_ARGB8888;
    s_mini_dsc.header.w      = DP_COVER_MINI_SZ;
    s_mini_dsc.header.h      = DP_COVER_MINI_SZ;
    s_mini_dsc.header.stride = DP_COVER_MINI_SZ * 4;
    s_mini_dsc.data_size     = sizeof(s_mini_px);
    s_mini_dsc.data          = (const uint8_t *)s_mini_px;
}

void dp_cover_store_jpeg_b64(int art_id, const char *b64_ptr, size_t b64_len)
{
    if (art_id <= 0 || !b64_ptr || b64_len < 32) {
        return;
    }
    cov_lock();
    if (s_pending_id == art_id && s_pending_len > 0) {
        cov_unlock();
        return;
    }
    size_t dec_len = base64_decode(b64_ptr, b64_len, s_pending_jpg, sizeof(s_pending_jpg));
    if (dec_len >= 64 && s_pending_jpg[0] == 0xFF && s_pending_jpg[1] == 0xD8) {
        s_pending_len = dec_len;
        s_pending_id  = art_id;
    }
    cov_unlock();
}

bool dp_cover_sync_ui(int active_art_id, bool demo_active)
{
    if (demo_active && active_art_id == 0) {
        if (s_decoded_id != DEMO_ART_ID) {
            generate_demo_cover();
            s_decoded_id = DEMO_ART_ID;
            return true;
        }
        return false;
    }

    if (active_art_id <= 0 || s_decoded_id == active_art_id) {
        return false;
    }

    size_t copy_len = 0;
    cov_lock();
    if (s_pending_id == active_art_id && s_pending_len > 0) {
        copy_len = s_pending_len;
        memcpy(s_local_jpg, s_pending_jpg, copy_len);
    }
    cov_unlock();

    if (copy_len > 0 && decode_jpeg_to_covers(s_local_jpg, copy_len)) {
        s_decoded_id = active_art_id;
        return true;
    }
    return false;
}

const lv_image_dsc_t *dp_cover_get_big_dsc(int active_art_id, bool demo_active)
{
    if (demo_active && active_art_id == 0 && s_decoded_id == DEMO_ART_ID) {
        return &s_big_dsc;
    }
    if (active_art_id > 0 && s_decoded_id == active_art_id) {
        return &s_big_dsc;
    }
    return NULL;
}

const lv_image_dsc_t *dp_cover_get_mini_dsc(int active_art_id, bool demo_active)
{
    if (demo_active && active_art_id == 0 && s_decoded_id == DEMO_ART_ID) {
        return &s_mini_dsc;
    }
    if (active_art_id > 0 && s_decoded_id == active_art_id) {
        return &s_mini_dsc;
    }
    return NULL;
}

lv_color_t dp_cover_adaptive_accent(const uint8_t rgb[3], dp_theme_mode_t mode)
{
    float r = (float)rgb[0] / 255.0f;
    float g = (float)rgb[1] / 255.0f;
    float b = (float)rgb[2] / 255.0f;

    float cmax = r > g ? (r > b ? r : b) : (g > b ? g : b);
    float cmin = r < g ? (r < b ? r : b) : (g < b ? g : b);
    float d = cmax - cmin;

    float h = 0.0f;
    if (d > 0.0001f) {
        if (cmax == r) h = fmodf(((g - b) / d) + 6.0f, 6.0f) / 6.0f;
        else if (cmax == g) h = (((b - r) / d) + 2.0f) / 6.0f;
        else h = (((r - g) / d) + 4.0f) / 6.0f;
    }
    float s = (cmax > 0.0001f) ? (d / cmax) : 0.0f;
    float v = cmax;

    /* Calibrazione contrasto Liquid Glass: saturo ma elegante, sempre leggibile su Chiaro e Scuro */
    if (mode == DP_THEME_LIGHT) {
        if (s > 0.12f) {
            if (s < 0.52f) s = 0.52f;
            if (s > 0.84f) s = 0.84f;
        }
        if (v < 0.44f) v = 0.44f;
        if (v > 0.72f) v = 0.72f;
    } else {
        if (s > 0.12f) {
            if (s < 0.44f) s = 0.44f;
            if (s > 0.74f) s = 0.74f;
        }
        if (v < 0.78f) v = 0.78f;
        if (v > 0.96f) v = 0.96f;
    }

    int hi = (int)floorf(h * 6.0f) % 6;
    float f = h * 6.0f - floorf(h * 6.0f);
    float p = v * (1.0f - s);
    float q = v * (1.0f - f * s);
    float t = v * (1.0f - (1.0f - f) * s);

    float ro = v, go = t, bo = p;
    switch (hi) {
        case 0: ro = v; go = t; bo = p; break;
        case 1: ro = q; go = v; bo = p; break;
        case 2: ro = p; go = v; bo = t; break;
        case 3: ro = p; go = q; bo = v; break;
        case 4: ro = t; go = p; bo = v; break;
        default: ro = v; go = p; bo = q; break;
    }

    return lv_color_make((uint8_t)(ro * 255.0f + 0.5f),
                         (uint8_t)(go * 255.0f + 0.5f),
                         (uint8_t)(bo * 255.0f + 0.5f));
}
