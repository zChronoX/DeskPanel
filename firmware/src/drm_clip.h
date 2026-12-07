#ifndef DP_DRM_CLIP_H
#define DP_DRM_CLIP_H

#include <stdbool.h>
#include <stdint.h>

#define DP_DRM_MAX_CLIPS 16u

/**
 * Rettangolo sporco in coordinate fisiche del pannello DRM
 * (x1, y1 inclusivi; x2, y2 esclusivi come struct drm_clip_rect).
 */
typedef struct {
    uint16_t x1;
    uint16_t y1;
    uint16_t x2;
    uint16_t y2;
} dp_clip_rect_t;

typedef struct {
    dp_clip_rect_t rects[DP_DRM_MAX_CLIPS];
    uint32_t       count;
    bool           overflow;
    dp_clip_rect_t bbox;
} dp_clip_accum_t;

static inline void dp_clip_reset(dp_clip_accum_t *a)
{
    if (!a) {
        return;
    }
    a->count    = 0;
    a->overflow = false;
    a->bbox.x1  = 0;
    a->bbox.y1  = 0;
    a->bbox.x2  = 0;
    a->bbox.y2  = 0;
}

static inline void dp_clip_add(dp_clip_accum_t *a,
                               int32_t cx1, int32_t cy1,
                               int32_t cx2, int32_t cy2,
                               uint32_t disp_w, uint32_t disp_h)
{
    if (!a || disp_w == 0 || disp_h == 0) {
        return;
    }
    if (cx2 < cx1 || cy2 < cy1) {
        return;
    }
    if (cx2 < 0 || cy2 < 0 || cx1 >= (int32_t)disp_w || cy1 >= (int32_t)disp_h) {
        return;
    }

    if (cx1 < 0) cx1 = 0;
    if (cy1 < 0) cy1 = 0;
    if (cx2 >= (int32_t)disp_w) cx2 = (int32_t)disp_w - 1;
    if (cy2 >= (int32_t)disp_h) cy2 = (int32_t)disp_h - 1;

    dp_clip_rect_t r;
    r.x1 = (uint16_t)cx1;
    r.y1 = (uint16_t)cy1;
    r.x2 = (uint16_t)(cx2 + 1);
    r.y2 = (uint16_t)(cy2 + 1);

    if (a->count == 0 && !a->overflow) {
        a->bbox     = r;
        a->rects[0] = r;
        a->count    = 1;
        return;
    }

    if (r.x1 < a->bbox.x1) a->bbox.x1 = r.x1;
    if (r.y1 < a->bbox.y1) a->bbox.y1 = r.y1;
    if (r.x2 > a->bbox.x2) a->bbox.x2 = r.x2;
    if (r.y2 > a->bbox.y2) a->bbox.y2 = r.y2;

    if (a->overflow) {
        return;
    }

    for (uint32_t i = 0; i < a->count; i++) {
        const dp_clip_rect_t *e = &a->rects[i];
        if (r.x1 >= e->x1 && r.y1 >= e->y1 && r.x2 <= e->x2 && r.y2 <= e->y2) {
            return; /* Gia' interamente coperto da un rettangolo esistente */
        }
    }

    if (a->count < DP_DRM_MAX_CLIPS) {
        a->rects[a->count++] = r;
    } else {
        a->overflow = true;
        a->rects[0] = a->bbox;
        a->count    = 1;
    }
}

static inline uint32_t dp_clip_get(const dp_clip_accum_t *a, const dp_clip_rect_t **out_rects)
{
    if (!a || !out_rects) {
        return 0;
    }
    if (a->overflow) {
        if (a->bbox.x2 > a->bbox.x1 && a->bbox.y2 > a->bbox.y1) {
            *out_rects = &a->bbox;
            return 1;
        }
        return 0;
    }
    *out_rects = a->rects;
    return a->count;
}

#endif
