/*
 * Backend display DRM/KMS minimale per LVGL 9 (solo Linux).
 *
 * Flusso: trova un connettore collegato e la sua modalita' preferita, crea un dumb buffer
 * XRGB8888 grande quanto il pannello, lo mappa in memoria e lo mostra con SETCRTC.
 * LVGL disegna in modalita' PARTIAL; nel flush le aree vengono ruotate (se serve) e copiate
 * nel buffer mostrato. Dopo ogni frame si chiama DIRTYFB per i driver che lo richiedono.
 */
#ifndef _WIN32

#include "drm_disp.h"
#include "drm_clip.h"
#include "perf_diag.h"

#include <drm/drm.h>
#include <drm/drm_mode.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

#define DP_DRM_BUF_LINES 80 /* righe (in coordinate ruotate) per ciascuno dei 2 buffer di disegno */

typedef struct {
    int      fd;
    uint32_t crtc_id;
    uint32_t conn_id;
    uint32_t fb_id;
    uint32_t handle;
    uint32_t pitch;
    uint64_t size;
    uint8_t *map;
    uint32_t width;
    uint32_t height;
    struct drm_mode_modeinfo mode;

    uint8_t *rot_buf;
    size_t   rot_buf_size;
    bool     frame_dirty;
    bool     skip_dirtyfb;
    dp_clip_accum_t clips;
} dp_drm_t;

static dp_drm_t g_drm = {.fd = -1};

static int drm_ioctl(int fd, unsigned long req, void *arg)
{
    int ret;
    do {
        ret = ioctl(fd, req, arg);
    } while (ret == -1 && (errno == EINTR || errno == EAGAIN));
    return ret;
}

static uint32_t drm_tick_cb(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint32_t)((uint64_t)ts.tv_sec * 1000u + (uint64_t)ts.tv_nsec / 1000000u);
}

/* Cerca connettore collegato, modalita' e CRTC. Restituisce false se non trova nulla. */
static bool drm_pick_output(dp_drm_t *d)
{
    struct drm_mode_card_res res;
    memset(&res, 0, sizeof(res));
    if (drm_ioctl(d->fd, DRM_IOCTL_MODE_GETRESOURCES, &res) != 0) {
        fprintf(stderr, "[drm] GETRESOURCES fallito: %s\n", strerror(errno));
        return false;
    }
    if (res.count_connectors == 0 || res.count_crtcs == 0) {
        fprintf(stderr, "[drm] nessun connettore o CRTC\n");
        return false;
    }

    uint32_t *conn_ids = calloc(res.count_connectors, sizeof(uint32_t));
    uint32_t *crtc_ids = calloc(res.count_crtcs, sizeof(uint32_t));
    uint32_t *enc_ids  = calloc(res.count_encoders ? res.count_encoders : 1, sizeof(uint32_t));
    uint32_t *fb_ids   = calloc(res.count_fbs ? res.count_fbs : 1, sizeof(uint32_t));
    if (!conn_ids || !crtc_ids || !enc_ids || !fb_ids) {
        free(conn_ids); free(crtc_ids); free(enc_ids); free(fb_ids);
        return false;
    }
    res.connector_id_ptr = (uint64_t)(uintptr_t)conn_ids;
    res.crtc_id_ptr      = (uint64_t)(uintptr_t)crtc_ids;
    res.encoder_id_ptr   = (uint64_t)(uintptr_t)enc_ids;
    res.fb_id_ptr        = (uint64_t)(uintptr_t)fb_ids;
    uint32_t n_conn = res.count_connectors, n_crtc = res.count_crtcs, n_enc = res.count_encoders;
    res.count_fbs = 0;
    res.fb_id_ptr = 0;
    if (drm_ioctl(d->fd, DRM_IOCTL_MODE_GETRESOURCES, &res) != 0) {
        free(conn_ids); free(crtc_ids); free(enc_ids); free(fb_ids);
        return false;
    }
    if (res.count_connectors < n_conn) n_conn = res.count_connectors;
    if (res.count_crtcs < n_crtc) n_crtc = res.count_crtcs;
    if (res.count_encoders < n_enc) n_enc = res.count_encoders;

    bool found = false;
    for (uint32_t i = 0; i < n_conn && !found; i++) {
        struct drm_mode_get_connector conn;
        memset(&conn, 0, sizeof(conn));
        conn.connector_id = conn_ids[i];
        if (drm_ioctl(d->fd, DRM_IOCTL_MODE_GETCONNECTOR, &conn) != 0) {
            continue;
        }
        if (conn.connection != 1 /* DRM_MODE_CONNECTED */ || conn.count_modes == 0) {
            continue;
        }

        uint32_t n_modes = conn.count_modes;
        uint32_t n_cenc  = conn.count_encoders;
        struct drm_mode_modeinfo *modes = calloc(n_modes, sizeof(*modes));
        uint32_t *cenc = calloc(n_cenc ? n_cenc : 1, sizeof(uint32_t));
        if (!modes || !cenc) {
            free(modes); free(cenc);
            continue;
        }
        uint32_t conn_id = conn.connector_id;
        memset(&conn, 0, sizeof(conn));
        conn.connector_id  = conn_id;
        conn.count_modes   = n_modes;
        conn.modes_ptr     = (uint64_t)(uintptr_t)modes;
        conn.count_encoders = n_cenc;
        conn.encoders_ptr  = (uint64_t)(uintptr_t)cenc;
        if (drm_ioctl(d->fd, DRM_IOCTL_MODE_GETCONNECTOR, &conn) != 0 || conn.count_modes == 0) {
            free(modes); free(cenc);
            continue;
        }
        if (conn.count_modes < n_modes) n_modes = conn.count_modes;
        if (conn.count_encoders < n_cenc) n_cenc = conn.count_encoders;

        /* Modalita' preferita, altrimenti la prima */
        struct drm_mode_modeinfo *pick = &modes[0];
        for (uint32_t m = 0; m < n_modes; m++) {
            if (modes[m].type & DRM_MODE_TYPE_PREFERRED) {
                pick = &modes[m];
                break;
            }
        }

        /* CRTC: quello dell'encoder attuale, altrimenti il primo compatibile */
        uint32_t crtc = 0;
        uint32_t enc_list[16];
        uint32_t enc_cnt = 0;
        if (conn.encoder_id) enc_list[enc_cnt++] = conn.encoder_id;
        for (uint32_t e = 0; e < n_cenc && enc_cnt < 16; e++) enc_list[enc_cnt++] = cenc[e];

        for (uint32_t e = 0; e < enc_cnt && !crtc; e++) {
            struct drm_mode_get_encoder enc;
            memset(&enc, 0, sizeof(enc));
            enc.encoder_id = enc_list[e];
            if (drm_ioctl(d->fd, DRM_IOCTL_MODE_GETENCODER, &enc) != 0) {
                continue;
            }
            if (enc.crtc_id) {
                crtc = enc.crtc_id;
                break;
            }
            for (uint32_t c = 0; c < n_crtc && c < 32; c++) {
                if (enc.possible_crtcs & (1u << c)) {
                    crtc = crtc_ids[c];
                    break;
                }
            }
        }
        (void)n_enc;

        if (crtc) {
            d->conn_id = conn_id;
            d->crtc_id = crtc;
            d->mode    = *pick;
            d->width   = pick->hdisplay;
            d->height  = pick->vdisplay;
            found = true;
            fprintf(stderr, "[drm] connettore %u, CRTC %u, modalita' %ux%u@%u\n",
                    conn_id, crtc, d->width, d->height, pick->vrefresh);
        }
        free(modes);
        free(cenc);
    }

    free(conn_ids); free(crtc_ids); free(enc_ids); free(fb_ids);
    if (!found) {
        fprintf(stderr, "[drm] nessun pannello collegato trovato\n");
    }
    return found;
}

static bool drm_setup_buffer(dp_drm_t *d)
{
    struct drm_mode_create_dumb creq;
    memset(&creq, 0, sizeof(creq));
    creq.width  = d->width;
    creq.height = d->height;
    creq.bpp    = 32;
    if (drm_ioctl(d->fd, DRM_IOCTL_MODE_CREATE_DUMB, &creq) != 0) {
        fprintf(stderr, "[drm] CREATE_DUMB fallito: %s\n", strerror(errno));
        return false;
    }
    d->handle = creq.handle;
    d->pitch  = creq.pitch;
    d->size   = creq.size;

    struct drm_mode_fb_cmd fbc;
    memset(&fbc, 0, sizeof(fbc));
    fbc.width  = d->width;
    fbc.height = d->height;
    fbc.pitch  = d->pitch;
    fbc.bpp    = 32;
    fbc.depth  = 24; /* XRGB8888 */
    fbc.handle = d->handle;
    if (drm_ioctl(d->fd, DRM_IOCTL_MODE_ADDFB, &fbc) != 0) {
        fprintf(stderr, "[drm] ADDFB fallito: %s\n", strerror(errno));
        return false;
    }
    d->fb_id = fbc.fb_id;

    struct drm_mode_map_dumb mreq;
    memset(&mreq, 0, sizeof(mreq));
    mreq.handle = d->handle;
    if (drm_ioctl(d->fd, DRM_IOCTL_MODE_MAP_DUMB, &mreq) != 0) {
        fprintf(stderr, "[drm] MAP_DUMB fallito: %s\n", strerror(errno));
        return false;
    }
    d->map = mmap(NULL, (size_t)d->size, PROT_READ | PROT_WRITE, MAP_SHARED, d->fd, (off_t)mreq.offset);
    if (d->map == MAP_FAILED) {
        d->map = NULL;
        fprintf(stderr, "[drm] mmap fallito: %s\n", strerror(errno));
        return false;
    }
    memset(d->map, 0, (size_t)d->size);

    struct drm_mode_crtc crtc;
    memset(&crtc, 0, sizeof(crtc));
    crtc.crtc_id            = d->crtc_id;
    crtc.fb_id              = d->fb_id;
    crtc.set_connectors_ptr = (uint64_t)(uintptr_t)&d->conn_id;
    crtc.count_connectors   = 1;
    crtc.mode               = d->mode;
    crtc.mode_valid         = 1;
    if (drm_ioctl(d->fd, DRM_IOCTL_MODE_SETCRTC, &crtc) != 0) {
        fprintf(stderr, "[drm] SETCRTC fallito: %s (Weston e' ancora attivo?)\n", strerror(errno));
        return false;
    }
    return true;
}

static void drm_flush_cb(lv_display_t *disp, const lv_area_t *area, uint8_t *px_map)
{
    dp_drm_t *d = &g_drm;
    if (!d->map) {
        lv_display_flush_ready(disp);
        return;
    }

    lv_color_format_t cf = lv_display_get_color_format(disp);
    uint32_t px_size = lv_color_format_get_size(cf);
    int32_t w = lv_area_get_width(area);
    int32_t h = lv_area_get_height(area);
    lv_display_rotation_t rot = lv_display_get_rotation(disp);
    const uint8_t *src = px_map;
    lv_area_t dst_area = *area;

    if (rot != LV_DISPLAY_ROTATION_0) {
        size_t need = (size_t)w * (size_t)h * px_size;
        if (need > d->rot_buf_size) {
            uint8_t *nb = realloc(d->rot_buf, need);
            if (!nb) {
                lv_display_flush_ready(disp);
                return;
            }
            d->rot_buf = nb;
            d->rot_buf_size = need;
        }
        uint32_t w_stride = lv_draw_buf_width_to_stride(w, cf);
        uint32_t h_stride = lv_draw_buf_width_to_stride(h, cf);
        uint32_t dst_stride = (rot == LV_DISPLAY_ROTATION_180) ? w_stride : h_stride;
        lv_draw_sw_rotate(px_map, d->rot_buf, w, h, w_stride, dst_stride, rot, cf);
        src = d->rot_buf;
        lv_display_rotate_area(disp, &dst_area);
    }

    /* Ritaglia all'area del pannello */
    int32_t x1 = dst_area.x1, y1 = dst_area.y1, x2 = dst_area.x2, y2 = dst_area.y2;
    int32_t dw = x2 - x1 + 1;
    if (x2 >= 0 && y2 >= 0 && x1 < (int32_t)d->width && y1 < (int32_t)d->height) {
        uint32_t src_stride = (uint32_t)dw * px_size;
        int32_t cx1 = x1 < 0 ? 0 : x1;
        int32_t cx2 = x2 >= (int32_t)d->width ? (int32_t)d->width - 1 : x2;
        int32_t cy1 = y1 < 0 ? 0 : y1;
        int32_t cy2 = y2 >= (int32_t)d->height ? (int32_t)d->height - 1 : y2;
        size_t copy_bytes = (size_t)(cx2 - cx1 + 1) * px_size;
        for (int32_t y = cy1; y <= cy2; y++) {
            const uint8_t *s = src + (size_t)(y - y1) * src_stride + (size_t)(cx1 - x1) * px_size;
            uint8_t *dst = d->map + (size_t)y * d->pitch + (size_t)cx1 * px_size;
            memcpy(dst, s, copy_bytes);
        }
        dp_clip_add(&d->clips, cx1, cy1, cx2, cy2, d->width, d->height);
        d->frame_dirty = true;
    }

    if (lv_display_flush_is_last(disp) && d->frame_dirty) {
        /* Alcuni driver (pannelli in command mode) aggiornano lo schermo solo dopo DIRTYFB */
        if (!d->skip_dirtyfb) {
            struct drm_mode_fb_dirty_cmd dirty;
            struct drm_clip_rect kclips[DP_DRM_MAX_CLIPS];
            const dp_clip_rect_t *cr = NULL;
            uint32_t nclips = dp_clip_get(&d->clips, &cr);

            memset(&dirty, 0, sizeof(dirty));
            dirty.fb_id = d->fb_id;
            if (nclips > 0 && cr) {
                if (nclips > DP_DRM_MAX_CLIPS) {
                    nclips = DP_DRM_MAX_CLIPS;
                }
                for (uint32_t i = 0; i < nclips; i++) {
                    kclips[i].x1 = cr[i].x1;
                    kclips[i].y1 = cr[i].y1;
                    kclips[i].x2 = cr[i].x2;
                    kclips[i].y2 = cr[i].y2;
                }
                dirty.num_clips = nclips;
                dirty.clips_ptr = (uint64_t)(uintptr_t)kclips;
            }
            if (dp_perf_is_enabled()) {
                uint64_t t0 = dp_perf_now_us();
                (void)ioctl(d->fd, DRM_IOCTL_MODE_DIRTYFB, &dirty);
                dp_perf_record_dirtyfb(dp_perf_now_us() - t0, dirty.num_clips);
            } else {
                (void)ioctl(d->fd, DRM_IOCTL_MODE_DIRTYFB, &dirty);
            }
        }
        dp_clip_reset(&d->clips);
        d->frame_dirty = false;
    }
    lv_display_flush_ready(disp);
}

lv_display_t *dp_drm_display_create(const char *card_path)
{
    dp_drm_t *d = &g_drm;
    if (!card_path || !card_path[0]) {
        card_path = "/dev/dri/card0";
    }
    const char *nd = getenv("DESK_PANEL_NO_DIRTYFB");
    d->skip_dirtyfb = (nd && strcmp(nd, "1") == 0);
    if (d->skip_dirtyfb) {
        fprintf(stderr, "[drm] DIRTYFB disabilitato (DESK_PANEL_NO_DIRTYFB=1)\n");
    }
    dp_clip_reset(&d->clips);

    d->fd = open(card_path, O_RDWR | O_CLOEXEC);
    if (d->fd < 0) {
        fprintf(stderr, "[drm] impossibile aprire %s: %s\n", card_path, strerror(errno));
        return NULL;
    }
    (void)drm_ioctl(d->fd, DRM_IOCTL_SET_MASTER, NULL);

    struct drm_get_cap cap = {.capability = DRM_CAP_DUMB_BUFFER, .value = 0};
    if (drm_ioctl(d->fd, DRM_IOCTL_GET_CAP, &cap) != 0 || !cap.value) {
        fprintf(stderr, "[drm] il driver non supporta i dumb buffer\n");
        close(d->fd);
        d->fd = -1;
        return NULL;
    }

    if (!drm_pick_output(d) || !drm_setup_buffer(d)) {
        if (d->map) munmap(d->map, (size_t)d->size);
        d->map = NULL;
        close(d->fd);
        d->fd = -1;
        return NULL;
    }

    lv_tick_set_cb(drm_tick_cb);

    lv_display_t *disp = lv_display_create((int32_t)d->width, (int32_t)d->height);
    if (!disp) {
        return NULL;
    }
    lv_display_set_color_format(disp, LV_COLOR_FORMAT_XRGB8888);

    /* Buffer di disegno: abbastanza righe per il lato lungo, in qualunque rotazione */
    uint32_t long_side = d->width > d->height ? d->width : d->height;
    uint32_t buf_bytes = long_side * DP_DRM_BUF_LINES * 4u;
    void *b1 = malloc(buf_bytes);
    void *b2 = malloc(buf_bytes);
    if (!b1 || !b2) {
        free(b1);
        free(b2);
        return NULL;
    }
    lv_display_set_buffers(disp, b1, b2, buf_bytes, LV_DISPLAY_RENDER_MODE_PARTIAL);
    lv_display_set_flush_cb(disp, drm_flush_cb);
    return disp;
}

#endif /* !_WIN32 */
