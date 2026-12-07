#ifndef _WIN32
#define _POSIX_C_SOURCE 200809L
#include <time.h>
#else
#include <windows.h>
#endif

#include "perf_diag.h"
#include "ui_shell.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    bool     enabled;
    uint32_t frames;
    uint32_t flushes;
    uint64_t pixels;
    uint64_t render_total_us;
    uint64_t render_draw_us;
    uint64_t flush_us;
    uint32_t dirtyfb_calls;
    uint64_t dirtyfb_us;
    uint64_t dirtyfb_clips;

    uint64_t render_t0_us;
    uint64_t flush_t0_us;
    uint64_t frame_flush_us;
} dp_perf_state_t;

static dp_perf_state_t g_perf;

uint64_t dp_perf_now_us(void)
{
#ifdef _WIN32
    static LARGE_INTEGER s_freq;
    if (s_freq.QuadPart == 0) {
        QueryPerformanceFrequency(&s_freq);
    }
    LARGE_INTEGER cnt;
    QueryPerformanceCounter(&cnt);
    if (s_freq.QuadPart <= 0) {
        return 0;
    }
    uint64_t q = (uint64_t)cnt.QuadPart;
    uint64_t f = (uint64_t)s_freq.QuadPart;
    return (q / f) * 1000000ULL + ((q % f) * 1000000ULL) / f;
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000ULL + (uint64_t)ts.tv_nsec / 1000ULL;
#endif
}

static const char *perf_screen_name(dp_screen_id_t scr)
{
    switch (scr) {
    case DP_SCREEN_HOME:      return "home";
    case DP_SCREEN_MUSIC:     return "music";
    case DP_SCREEN_WEATHER:   return "weather";
    case DP_SCREEN_SHORTCUTS: return "shortcuts";
    case DP_SCREEN_AUDIO:     return "audio";
    case DP_SCREEN_AMBIENT:   return "ambient";
    case DP_SCREEN_SETTINGS:  return "settings";
    case DP_SCREEN_DETAIL:    return "detail";
    case DP_SCREEN_GAMING:    return "gaming";
    default:                  return "unknown";
    }
}

static void perf_disp_event_cb(lv_event_t *e)
{
    lv_event_code_t code = lv_event_get_code(e);
    if (code == LV_EVENT_RENDER_START) {
        g_perf.render_t0_us   = dp_perf_now_us();
        g_perf.frame_flush_us = 0;
    } else if (code == LV_EVENT_FLUSH_START) {
        const lv_area_t *area = (const lv_area_t *)lv_event_get_param(e);
        if (area) {
            int32_t w = lv_area_get_width(area);
            int32_t h = lv_area_get_height(area);
            if (w > 0 && h > 0) {
                g_perf.pixels += (uint64_t)w * (uint64_t)h;
            }
        }
        g_perf.flushes++;
        g_perf.flush_t0_us = dp_perf_now_us();
    } else if (code == LV_EVENT_FLUSH_FINISH) {
        uint64_t dt = dp_perf_now_us() - g_perf.flush_t0_us;
        g_perf.flush_us += dt;
        g_perf.frame_flush_us += dt;
    } else if (code == LV_EVENT_RENDER_READY) {
        uint64_t tot = dp_perf_now_us() - g_perf.render_t0_us;
        g_perf.frames++;
        g_perf.render_total_us += tot;
        g_perf.render_draw_us += (tot > g_perf.frame_flush_us) ? (tot - g_perf.frame_flush_us) : 0;
    }
}

static void perf_report_timer_cb(lv_timer_t *tmr)
{
    (void)tmr;
    uint32_t fr = g_perf.frames;
    uint32_t fl = g_perf.flushes;
    uint32_t dc = g_perf.dirtyfb_calls;

    unsigned long long avg_px = fr ? (unsigned long long)(g_perf.pixels / fr) : 0ULL;
    double render_avg_ms  = fr ? ((double)g_perf.render_total_us / ((double)fr * 1000.0)) : 0.0;
    double draw_avg_ms    = fr ? ((double)g_perf.render_draw_us / ((double)fr * 1000.0)) : 0.0;
    double flush_avg_ms   = fl ? ((double)g_perf.flush_us / ((double)fl * 1000.0)) : 0.0;
    double dirty_avg_ms   = dc ? ((double)g_perf.dirtyfb_us / ((double)dc * 1000.0)) : 0.0;
    double dirty_clips_av = dc ? ((double)g_perf.dirtyfb_clips / (double)dc) : 0.0;

    fprintf(stderr,
            "[perf] screen=%s frames=%u flushes=%u pixels=%llu avg_px=%llu "
            "render_avg_ms=%.2f draw_avg_ms=%.2f flush_avg_ms=%.2f "
            "dirtyfb_calls=%u dirtyfb_avg_ms=%.2f dirtyfb_clips_avg=%.1f\n",
            perf_screen_name(dp_ui_shell_current_screen()),
            fr, fl, (unsigned long long)g_perf.pixels, avg_px,
            render_avg_ms, draw_avg_ms, flush_avg_ms,
            dc, dirty_avg_ms, dirty_clips_av);
    fflush(stderr);

    g_perf.frames          = 0;
    g_perf.flushes         = 0;
    g_perf.pixels          = 0;
    g_perf.render_total_us = 0;
    g_perf.render_draw_us  = 0;
    g_perf.flush_us        = 0;
    g_perf.dirtyfb_calls   = 0;
    g_perf.dirtyfb_us      = 0;
    g_perf.dirtyfb_clips   = 0;
}

void dp_perf_init(lv_display_t *disp)
{
    memset(&g_perf, 0, sizeof(g_perf));
    const char *env = getenv("DESK_PANEL_PERF");
    if (!env || strcmp(env, "1") != 0 || !disp) {
        return;
    }

    g_perf.enabled = true;
    lv_display_add_event_cb(disp, perf_disp_event_cb, LV_EVENT_RENDER_START, NULL);
    lv_display_add_event_cb(disp, perf_disp_event_cb, LV_EVENT_FLUSH_START, NULL);
    lv_display_add_event_cb(disp, perf_disp_event_cb, LV_EVENT_FLUSH_FINISH, NULL);
    lv_display_add_event_cb(disp, perf_disp_event_cb, LV_EVENT_RENDER_READY, NULL);
    lv_timer_create(perf_report_timer_cb, 5000, NULL);

    fprintf(stderr, "[perf] diagnostica attiva (intervallo 5 s)\n");
    fflush(stderr);
}

bool dp_perf_is_enabled(void)
{
    return g_perf.enabled;
}

void dp_perf_record_dirtyfb(uint64_t dur_us, uint32_t clips)
{
    if (!g_perf.enabled) {
        return;
    }
    g_perf.dirtyfb_calls++;
    g_perf.dirtyfb_us += dur_us;
    g_perf.dirtyfb_clips += clips;
}
