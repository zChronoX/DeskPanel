#ifndef _WIN32
#define _POSIX_C_SOURCE 200809L
#include <unistd.h>
#endif

#include "ui_shell.h"
#include "assets/icons_data.h"
#include "fw_ota.h"
#include "net_rx.h"
#include "notify_queue.h"
#include "pc_select.h"
#include "settings.h"
#include "ui_cover.h"
#include "ui_home.h"
#include "ui_i18n.h"

#include <ctype.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define DP_HIST_LEN       120
#define DP_UI_MAX_THREADS 16
#define DP_GPU_TELEM_ROWS 4

typedef struct {
    lv_obj_t *bg_img;
    lv_obj_t *dim_overlay;
    lv_obj_t *views[DP_SCREEN_COUNT];

    /* Dock a pillola 366 x 56: 7 pulsanti da 48 px a passo 50, 8 px di margine per lato
     * dentro il bordo di 1 px (LVGL posiziona i figli dentro bordo + padding) */
    lv_obj_t *dock;
    lv_obj_t *dock_btns[DP_DOCK_COUNT];
    lv_obj_t *dock_pills[DP_DOCK_COUNT];
    lv_obj_t *dock_imgs[DP_DOCK_COUNT];

    /* Schermata 1: Musica + controllo volume in card separata */
    lv_obj_t *music_card;
    lv_obj_t *music_hdr;
    lv_obj_t *music_art;
    lv_obj_t *music_art_img;
    lv_obj_t *music_title;
    lv_obj_t *music_artist;
    lv_obj_t *music_bar;
    lv_obj_t *music_t_cur;
    lv_obj_t *music_t_end;
    uint32_t  music_seek_lock_ms;
    lv_obj_t *music_prev_img;
    lv_obj_t *music_play_bg;
    lv_obj_t *music_play_img;
    lv_obj_t *music_next_img;
    lv_obj_t *music_vol_card;
    lv_obj_t *music_vol_hdr;
    lv_obj_t *music_vol_val;
    lv_obj_t *music_vol_pct;
    lv_obj_t *music_vol_minus_btn;
    lv_obj_t *music_vol_minus_lbl;
    lv_obj_t *music_vol_plus_btn;
    lv_obj_t *music_vol_plus_lbl;
    lv_obj_t *music_vol_slider;
    lv_obj_t *music_vol_mute_btn;
    lv_obj_t *music_vol_mute_img;
    lv_obj_t *music_vol_mute_lbl;
    char      music_vol_id[24];
    int       music_vol_cur;
    bool      music_vol_muted;
    uint32_t  music_vol_lock_ms;
    uint32_t  music_vol_last_tx_ms;

    /* Schermata 2: Meteo dettagliato */
    lv_obj_t *weather_main;
    lv_obj_t *weather_hdr;
    lv_obj_t *weather_temp;
    lv_obj_t *weather_icon;
    lv_obj_t *weather_desc;
    lv_obj_t *weather_sub;
    lv_obj_t *weather_tiles[4];
    lv_obj_t *weather_tile_hdrs[4];
    lv_obj_t *weather_tile_vals[4];
    lv_obj_t *weather_hourly_card;
    lv_obj_t *weather_hourly_hdr;
    lv_obj_t *weather_hr_time[DP_WEATHER_MAX_HOURS];
    lv_obj_t *weather_hr_icon[DP_WEATHER_MAX_HOURS];
    lv_obj_t *weather_hr_temp[DP_WEATHER_MAX_HOURS];
    lv_obj_t *weather_days;
    lv_obj_t *weather_days_hdr;
    lv_obj_t *weather_day_lbls[DP_WEATHER_MAX_DAYS];
    lv_obj_t *weather_day_icons[DP_WEATHER_MAX_DAYS];
    lv_obj_t *weather_day_los[DP_WEATHER_MAX_DAYS];
    lv_obj_t *weather_day_bar_bg[DP_WEATHER_MAX_DAYS];
    lv_obj_t *weather_day_bar_fg[DP_WEATHER_MAX_DAYS];
    lv_obj_t *weather_day_his[DP_WEATHER_MAX_DAYS];
    lv_obj_t *weather_day_pops[DP_WEATHER_MAX_DAYS];

    /* Schermata 3: Shortcuts configurabili da PC */
    lv_obj_t *sc_hdr;
    lv_obj_t *sc_btn_web;
    lv_obj_t *sc_lbl_web;
    lv_obj_t *sc_tiles[DP_SHORTCUT_MAX];
    lv_obj_t *sc_badges[DP_SHORTCUT_MAX];
    lv_obj_t *sc_icons[DP_SHORTCUT_MAX];
    lv_obj_t *sc_subs[DP_SHORTCUT_MAX];
    lv_obj_t *sc_titles[DP_SHORTCUT_MAX];
    char      sc_ids[DP_SHORTCUT_MAX][16];
    char      sc_icon_names[DP_SHORTCUT_MAX][16];
    bool      sc_active[DP_SHORTCUT_MAX];

    /* Schermata 4: Audio deck live (CoreAudio per-app) */
    lv_obj_t *audio_hdr;
    lv_obj_t *audio_cards[DP_AUDIO_MAX_CH];
    lv_obj_t *audio_badges[DP_AUDIO_MAX_CH];
    lv_obj_t *audio_badge_lbls[DP_AUDIO_MAX_CH];
    lv_obj_t *audio_names[DP_AUDIO_MAX_CH];
    lv_obj_t *audio_vals[DP_AUDIO_MAX_CH];
    lv_obj_t *audio_sliders[DP_AUDIO_MAX_CH];
    lv_obj_t *audio_mutes[DP_AUDIO_MAX_CH];
    lv_obj_t *audio_mute_imgs[DP_AUDIO_MAX_CH];
    int       audio_visible_cnt;
    char      audio_ids[DP_AUDIO_MAX_CH][24];
    bool      audio_active[DP_AUDIO_MAX_CH];
    bool      audio_muted[DP_AUDIO_MAX_CH];
    uint32_t  audio_lock_ms[DP_AUDIO_MAX_CH];
    uint32_t  audio_last_tx_ms[DP_AUDIO_MAX_CH];

    /* Schermata 5: Orologio ambient */
    lv_obj_t *amb_time;
    lv_obj_t *amb_date;
    lv_obj_t *amb_div;
    lv_obj_t *amb_wx_hdr;
    lv_obj_t *amb_wx_icon;
    lv_obj_t *amb_wx_temp;
    lv_obj_t *amb_wx_sub;
    lv_obj_t *amb_med_hdr;
    lv_obj_t *amb_med_title;
    lv_obj_t *amb_med_artist;
    lv_obj_t *amb_pc_hdr;
    lv_obj_t *amb_pc_val;
    lv_obj_t *amb_back_btn;
    lv_obj_t *amb_back_lbl;

    /* Schermata 6: Impostazioni */
    lv_obj_t *set_left_card;
    lv_obj_t *set_lbl_app_hdr;
    lv_obj_t *set_lbl_theme;
    lv_obj_t *set_btn_theme[3];
    lv_obj_t *set_lbl_theme_opt[3];
    lv_obj_t *set_lbl_lang;
    lv_obj_t *set_btn_lang[2];
    lv_obj_t *set_lbl_lang_opt[2];
    lv_obj_t *set_lbl_accent;
    lv_obj_t *set_lbl_accent_val;
    lv_obj_t *set_swatch_hit[DP_ACCENT_COUNT];
    lv_obj_t *set_swatch_circle[DP_ACCENT_COUNT];
    lv_obj_t *set_lbl_bright;
    lv_obj_t *set_lbl_bright_val;
    lv_obj_t *set_slider_bright;
    lv_obj_t *set_lbl_amb;
    lv_obj_t *set_btn_amb[4];
    lv_obj_t *set_lbl_amb_opt[4];

    lv_obj_t *set_right_card;
    lv_obj_t *set_lbl_sys_hdr;
    lv_obj_t *set_lbl_city;
    lv_obj_t *set_lbl_city_val;
    lv_obj_t *set_btn_city_web;
    lv_obj_t *set_lbl_city_web;
    lv_obj_t *set_lbl_warn;
    lv_obj_t *set_btn_warn[3];
    lv_obj_t *set_lbl_warn_opt[3];
    lv_obj_t *set_lbl_intv;
    lv_obj_t *set_btn_intv[3];
    lv_obj_t *set_lbl_intv_opt[3];
    lv_obj_t *set_lbl_pawnio;
    lv_obj_t *set_lbl_pawnio_sub;
    lv_obj_t *set_btn_pawnio;
    lv_obj_t *set_lbl_pawnio_val;
    lv_obj_t *set_lbl_user1;
    lv_obj_t *set_btn_user1[2];
    lv_obj_t *set_lbl_user1_opt[2];
    lv_obj_t *set_sys_divider;
    lv_obj_t *set_lbl_diag_hdr;
    lv_obj_t *set_btn_flip;
    lv_obj_t *set_lbl_flip;
    lv_obj_t *set_lbl_diag1;
    lv_obj_t *set_lbl_diag2;

    /* Schermata 7: Dettaglio 60 secondi CPU / GPU */
    bool               det_is_gpu;
    lv_obj_t          *det_left_card;
    lv_obj_t          *det_hdr;
    lv_obj_t          *det_back_btn;
    lv_obj_t          *det_back_lbl;
    lv_obj_t          *det_big_val;
    lv_obj_t          *det_big_temp;
    lv_obj_t          *det_sub_stats;
    lv_obj_t          *det_chart;
    lv_chart_series_t *det_ser_load;
    lv_chart_series_t *det_ser_temp;
    lv_obj_t          *det_lbl_t60;
    lv_obj_t          *det_leg_dot1;
    lv_obj_t          *det_leg_lbl1;
    lv_obj_t          *det_leg_dot2;
    lv_obj_t          *det_leg_lbl2;
    lv_obj_t          *det_lbl_t0;

    lv_obj_t          *det_right_card;
    lv_obj_t          *det_right_hdr;
    lv_obj_t          *det_cpu_box;
    lv_obj_t          *det_thr_names[DP_UI_MAX_THREADS];
    lv_obj_t          *det_thr_vals[DP_UI_MAX_THREADS];
    lv_obj_t          *det_thr_bars[DP_UI_MAX_THREADS];
    lv_obj_t          *det_gpu_box;
    lv_obj_t          *det_gpu_names[DP_GPU_TELEM_ROWS];
    lv_obj_t          *det_gpu_vals[DP_GPU_TELEM_ROWS];
    lv_obj_t          *det_gpu_bars[DP_GPU_TELEM_ROWS];
    lv_obj_t          *det_proc_div;
    lv_obj_t          *det_proc_hdr;
    lv_obj_t          *det_proc_names[DP_PROC_MAX];
    lv_obj_t          *det_proc_vals[DP_PROC_MAX];

    /* Schermata 8: Gaming + RivaTuner FPS */
    lv_obj_t          *gam_left_card;
    lv_obj_t          *gam_hdr;
    lv_obj_t          *gam_dur;
    lv_obj_t          *gam_fps;
    lv_obj_t          *gam_fps_unit;
    lv_obj_t          *gam_sub_msg;
    lv_obj_t          *gam_stat_hdr[3];
    lv_obj_t          *gam_stat_val[3];
    lv_obj_t          *gam_chart_div;
    lv_obj_t          *gam_chart_hdr;
    lv_obj_t          *gam_chart_src;
    lv_obj_t          *gam_chart;
    lv_chart_series_t *gam_ser_ft;
    lv_obj_t          *gam_gpu_card;
    lv_obj_t          *gam_gpu_hdr;
    lv_obj_t          *gam_gpu_temp;
    lv_obj_t          *gam_gpu_load;
    lv_obj_t          *gam_gpu_sub;
    lv_obj_t          *gam_gpu_bar;
    lv_obj_t          *gam_gpu_vram_lbl;
    lv_obj_t          *gam_gpu_vram;
    lv_obj_t          *gam_cpu_card;
    lv_obj_t          *gam_cpu_hdr;
    lv_obj_t          *gam_cpu_temp;
    lv_obj_t          *gam_cpu_load;
    lv_obj_t          *gam_cpu_ram;
    lv_obj_t          *gam_cpu_bar;
    lv_obj_t          *gam_cpu_ping_lbl;
    lv_obj_t          *gam_cpu_ping;

    int16_t            hist_cpu_load[DP_HIST_LEN];
    int16_t            hist_cpu_temp[DP_HIST_LEN];
    int16_t            hist_gpu_load[DP_HIST_LEN];
    int16_t            hist_gpu_temp[DP_HIST_LEN];
    int16_t            hist_ft_tenths[DP_HIST_LEN];
    int                hist_head;
    int                hist_count;

    /* OSD Toast per tasti fisici USER1 / USER2 e controllo buio totale */
    lv_obj_t          *osd_pill;
    lv_obj_t          *osd_lbl;
    uint32_t           osd_hide_ms;

    /* Riepilogo fine partita (J1): card flottante 10s */
    lv_obj_t           *gsum_card;
    lv_obj_t           *gsum_eyebrow;
    lv_obj_t           *gsum_tap_hint;
    lv_obj_t           *gsum_title;
    lv_obj_t           *gsum_dur;
    lv_obj_t           *gsum_div1;
    lv_obj_t           *gsum_k_hdr[3];
    lv_obj_t           *gsum_k_val[3];
    lv_obj_t           *gsum_div2;
    lv_obj_t           *gsum_b_hdr[3];
    lv_obj_t           *gsum_b_val[3];
    uint32_t            gsum_hide_ms;
    int                 last_summary_id;
    char                last_summary_host[48];
    dp_gaming_summary_t cur_summary;

    /* Notifiche Windows in sola lettura (J3): banner alto 6s, coda max 3 */
    lv_obj_t           *ntf_card;
    lv_obj_t           *ntf_badge;
    lv_obj_t           *ntf_icon;
    lv_obj_t           *ntf_app;
    lv_obj_t           *ntf_queue_lbl;
    lv_obj_t           *ntf_title;
    lv_obj_t           *ntf_body;
    lv_obj_t           *ntf_mute_btn;
    lv_obj_t           *ntf_mute_lbl;
    uint32_t            ntf_hide_ms;
    bool                ntf_visible;
    dp_notify_t         ntf_active;
    dp_notify_queue_t   notify_q;

    bool               screen_blackout;
    bool               local_master_muted;
    bool               local_mic_muted;
    int                last_hw_bright_pct;

    dp_screen_id_t active_screen;
    dp_screen_id_t prev_non_ambient;
    dp_screen_id_t prev_before_gaming;
    bool           auto_entered_ambient;
    bool           auto_entered_gaming;
    bool           prev_gaming_active;
    bool           demo_mode;
    bool           demo_two_pc;
    dp_metrics_t   last_metrics;
    bool           connected;
    dp_net_multi_state_t multi_state;
    int            prev_multi_count;
    char           prev_slot_hosts[DP_MAX_AGENTS][48];
    bool           prev_slot_gaming[DP_MAX_AGENTS];
    uint32_t       start_tick_ms;
    uint32_t       last_diag_tx_ms;

    /* Sincronizzazione istantanea ora locale dal PC (senza batteria RTC sulla board) */
    bool           clock_sync_valid;
    int64_t        clock_sync_utc;
    int            clock_sync_tz_off;
    uint32_t       clock_sync_tick_ms;
    bool           rtc_kernel_set;

    /* Cache stati per evitare invalidazioni ridondanti LVGL */
    int             last_dim_hidden;
    int             last_dim_clickable;
    int             last_dim_opa;
    int             last_music_cov_mode;
    const void     *last_music_cov_src;
    uint32_t        last_music_acc_u32;
    bool            last_music_acc_valid;
    dp_theme_mode_t last_music_theme;
    int             last_wx_icon_tint;
    int8_t          last_wx_hr_tint[DP_WEATHER_MAX_HOURS];
    int8_t          last_wx_day_tint[DP_WEATHER_MAX_DAYS];
    int32_t         last_wx_day_bx[DP_WEATHER_MAX_DAYS];
    int32_t         last_wx_day_bw[DP_WEATHER_MAX_DAYS];
    uint32_t        last_det_chart_ms;
    int             last_det_nthr;
    int             last_det_temp_style;
    int8_t          last_det_thr_hot[DP_UI_MAX_THREADS];
    int8_t          last_det_proc_mute;
    uint32_t        last_gam_chart_ms;
    int             last_gam_max_ft;
    int             last_gam_gpu_tstyle;
    int             last_gam_cpu_tstyle;
    int             last_gam_gpu_bstyle;
    int             last_gam_cpu_bstyle;
    uint32_t        last_diag_ui_ms;
} shell_ctx_t;

static shell_ctx_t g_sh;

static const dp_screen_id_t k_dock_screens[DP_DOCK_COUNT] = {
    DP_SCREEN_HOME,
    DP_SCREEN_MUSIC,
    DP_SCREEN_WEATHER,
    DP_SCREEN_SHORTCUTS,
    DP_SCREEN_AUDIO,
    DP_SCREEN_GAMING,
    DP_SCREEN_AMBIENT,
};

static const lv_image_dsc_t *k_dock_icons[DP_DOCK_COUNT] = {
    &ic_dock_home,
    &ic_dock_music,
    &ic_dock_weather,
    &ic_dock_shortcuts,
    &ic_dock_audio,
    &ic_sc_gamepad,
    &ic_dock_clock,
};

static void apply_current_theme(void);
static void refresh_all_i18n(void);
static void update_live_views(const dp_metrics_t *m);
static void refresh_diagnostics_labels(void);
static void refresh_music_vol_style(const dp_palette_t *p);
static void refresh_audio_channel_style(int idx, const dp_palette_t *p);
static void refresh_detail_view(bool force_chart);
static void refresh_gaming_view(bool force_chart);
static void update_effective_brightness(void);
static void show_osd_toast(const char *msg);
static void hide_gaming_summary(void);
static void dismiss_notify_banner(bool advance_queue);
static void format_mmss(int secs, char *buf, size_t cap);

/* Helper che evitano di marcare dirty i widget quando valore/testo/flag non cambia */
static void set_label_if_diff(lv_obj_t *lbl, const char *txt)
{
    if (!lbl || !txt) {
        return;
    }
    if (strcmp(lv_label_get_text(lbl), txt) != 0) {
        lv_label_set_text(lbl, txt);
    }
}

static void set_img_if_diff(lv_obj_t *img, const void *src)
{
    if (!img || !src) {
        return;
    }
    if (lv_image_get_src(img) != src) {
        lv_image_set_src(img, src);
    }
}

static void set_slider_if_diff(lv_obj_t *sl, int32_t val)
{
    if (!sl) {
        return;
    }
    if (lv_slider_get_value(sl) != val) {
        lv_slider_set_value(sl, val, LV_ANIM_OFF);
    }
}

static void set_bar_if_diff(lv_obj_t *bar, int32_t val)
{
    if (!bar) {
        return;
    }
    if (lv_bar_get_value(bar) != val) {
        lv_bar_set_value(bar, val, LV_ANIM_OFF);
    }
}

static void set_flag_if_diff(lv_obj_t *obj, lv_obj_flag_t flag, bool enable)
{
    if (!obj) {
        return;
    }
    bool has = lv_obj_has_flag(obj, flag);
    if (enable && !has) {
        lv_obj_add_flag(obj, flag);
    } else if (!enable && has) {
        lv_obj_remove_flag(obj, flag);
    }
}

static uint32_t color_to_u32(lv_color_t c)
{
    return ((uint32_t)c.red << 16) | ((uint32_t)c.green << 8) | (uint32_t)c.blue;
}

static void reset_shell_view_caches(void)
{
    g_sh.last_music_cov_mode  = -1;
    g_sh.last_music_cov_src   = NULL;
    g_sh.last_music_acc_u32   = 0;
    g_sh.last_music_acc_valid = false;
    g_sh.last_wx_icon_tint    = -1;
    for (int i = 0; i < DP_WEATHER_MAX_HOURS; i++) {
        g_sh.last_wx_hr_tint[i] = -1;
    }
    for (int i = 0; i < DP_WEATHER_MAX_DAYS; i++) {
        g_sh.last_wx_day_tint[i] = -1;
        g_sh.last_wx_day_bx[i]   = -1;
        g_sh.last_wx_day_bw[i]   = -1;
    }
    g_sh.last_det_nthr       = -1;
    g_sh.last_det_temp_style = -1;
    for (int i = 0; i < DP_UI_MAX_THREADS; i++) {
        g_sh.last_det_thr_hot[i] = -1;
    }
    g_sh.last_det_proc_mute  = -1;
    g_sh.last_gam_max_ft     = -1;
    g_sh.last_gam_gpu_tstyle = -1;
    g_sh.last_gam_cpu_tstyle = -1;
    g_sh.last_gam_gpu_bstyle = -1;
    g_sh.last_gam_cpu_bstyle = -1;
}

static const lv_image_dsc_t *shortcut_icon_for(const char *name, bool active)
{
    if (!name || !name[0]) return &ic_sc_globe;
    if (strcmp(name, "mic") == 0) return active ? &ic_sc_mic_off : &ic_sc_mic;
    if (strcmp(name, "chat") == 0) return &ic_sc_chat;
    if (strcmp(name, "music") == 0) return &ic_sc_music;
    if (strcmp(name, "video") == 0) return &ic_sc_video;
    if (strcmp(name, "code") == 0) return &ic_sc_code;
    if (strcmp(name, "vol") == 0) return &ic_sc_vol;
    if (strcmp(name, "crop") == 0) return &ic_sc_crop;
    if (strcmp(name, "lock") == 0) return &ic_sc_lock;
    if (strcmp(name, "pulse") == 0) return &ic_sc_pulse;
    if (strcmp(name, "folder") == 0) return &ic_sc_folder;
    if (strcmp(name, "gamepad") == 0) return &ic_sc_gamepad;
    if (strcmp(name, "display") == 0) return &ic_sc_display;
    if (strcmp(name, "play") == 0) return &ic_sc_play;
    if (strcmp(name, "terminal") == 0) return &ic_sc_terminal;
    if (strcmp(name, "gear") == 0) return &ic_sc_gear;
    return &ic_sc_globe;
}

static const lv_image_dsc_t *weather_icon_for(int code, bool night, bool large)
{
    if (code == 0 || code == 1) {
        if (night) return large ? &ic_wx_moon_lg : &ic_wx_moon;
        return large ? &ic_wx_sun_lg : &ic_wx_sun;
    }
    if (code == 2) {
        return large ? &ic_wx_partly_lg : &ic_wx_partly;
    }
    if (code == 3 || code == 45 || code == 48) {
        return large ? &ic_wx_cloud_lg : &ic_wx_cloud;
    }
    if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82)) {
        return large ? &ic_wx_rain_lg : &ic_wx_rain;
    }
    if (code >= 71 && code <= 77) {
        return large ? &ic_wx_snow_lg : &ic_wx_snow;
    }
    if (code >= 95) {
        return large ? &ic_wx_storm_lg : &ic_wx_storm;
    }
    return large ? &ic_wx_cloud_lg : &ic_wx_cloud;
}

static void to_upper_ascii(const char *src, char *dst, size_t cap)
{
    size_t i = 0;
    for (; src[i] && i + 1 < cap; i++) {
        unsigned char c = (unsigned char)src[i];
        dst[i] = (c < 128) ? (char)toupper(c) : (char)c;
    }
    dst[i] = '\0';
}

static void tint_img(lv_obj_t *img, lv_color_t c)
{
    lv_obj_set_style_image_recolor(img, c, 0);
    lv_obj_set_style_image_recolor_opa(img, LV_OPA_COVER, 0);
}

static void style_choice_pill(lv_obj_t *btn, lv_obj_t *lbl, bool selected, const dp_palette_t *p)
{
    lv_obj_set_style_radius(btn, 18, 0);
    if (selected) {
        lv_obj_set_style_bg_color(btn, p->acc, 0);
        lv_obj_set_style_bg_opa(btn, LV_OPA_COVER, 0);
        lv_obj_set_style_border_width(btn, 0, 0);
        lv_obj_set_style_text_color(lbl, p->on_acc, 0);
    } else {
        lv_obj_set_style_bg_color(btn, p->acc_soft, 0);
        lv_obj_set_style_bg_opa(btn, p->acc_soft_opa, 0);
        lv_obj_set_style_border_width(btn, 1, 0);
        lv_obj_set_style_border_color(btn, p->edge_color, 0);
        lv_obj_set_style_border_opa(btn, p->edge_opa, 0);
        lv_obj_set_style_text_color(lbl, p->ink, 0);
    }
}

static lv_obj_t *make_pill_option(lv_obj_t *parent, int32_t x, int32_t y, int32_t w, int32_t h,
                                  const char *text, lv_event_cb_t cb, intptr_t user_val,
                                  lv_obj_t **lbl_out)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *btn = lv_obj_create(parent);
    lv_obj_remove_style_all(btn);
    lv_obj_set_pos(btn, x, y);
    lv_obj_set_size(btn, w, h);
    lv_obj_add_flag(btn, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_remove_flag(btn, LV_OBJ_FLAG_SCROLLABLE);
    if (cb) {
        lv_obj_add_event_cb(btn, cb, LV_EVENT_CLICKED, (void *)user_val);
    }

    lv_obj_t *lbl = lv_label_create(btn);
    lv_label_set_text(lbl, text);
    lv_obj_set_style_text_font(lbl, f->reg_12, 0);
    lv_obj_center(lbl);
    if (lbl_out) {
        *lbl_out = lbl;
    }
    return btn;
}

/* ==================== Invio Comandi TCP verso Agent Rust ==================== */

static bool home_is_live(void)
{
    return g_sh.connected || (g_sh.demo_mode && g_sh.demo_two_pc);
}

static bool home_is_demo(void)
{
    return g_sh.demo_mode && !g_sh.connected && !g_sh.demo_two_pc;
}

static void sync_agent_params(void)
{
    const dp_settings_t *cfg = dp_settings_get();
    char tok[64], act_h[96], pri_h[96], oth_h[96];
    char cmd[1024];

    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        if (!g_sh.multi_state.slot_connected[i]) {
            continue;
        }
        int other = 1 - i;
        bool standby = (i != g_sh.multi_state.active_slot);
        const char *other_pc = g_sh.multi_state.slot_connected[other]
                                   ? g_sh.multi_state.slot_hosts[other]
                                   : "";
        bool other_active = g_sh.multi_state.slot_connected[other] &&
                            (other == g_sh.multi_state.active_slot);
        bool other_gaming = g_sh.multi_state.slot_connected[other] &&
                            g_sh.multi_state.slot_gaming[other];

        snprintf(cmd, sizeof(cmd),
                 "{\"cmd\":\"board_state\",\"token\":\"%s\",\"theme\":%d,\"accent\":%d,\"lang\":%d,"
                 "\"brightness\":%d,\"auto_ambient\":%d,\"warn_temp_c\":%d,"
                 "\"interval_idx\":%d,\"interval\":%.1f,\"cpu_temp\":%s,\"flip_180\":%s,"
                 "\"user1_mic\":%s,\"night_enabled\":%s,\"night_start_min\":%d,\"night_end_min\":%d,"
                 "\"night_brightness\":%d,\"gaming_auto_open\":%s,\"gaming_full_bright\":%s,"
                 "\"gaming_fps_window\":%d,\"gaming_summary\":%s,"
                 "\"standby\":%s,\"pc_count\":%d,\"active_pc\":\"%s\","
                 "\"primary_pc\":\"%s\",\"other_pc\":\"%s\","
                 "\"other_pc_active\":%s,\"other_pc_gaming\":%s}",
                 dp_json_escape(tok, sizeof(tok), cfg->lan_token),
                 cfg->theme_mode, cfg->accent, cfg->lang,
                 cfg->brightness, cfg->auto_ambient, cfg->warn_temp_c,
                 cfg->interval_idx, dp_settings_interval_sec(cfg->interval_idx),
                 cfg->cpu_temp_opt ? "true" : "false",
                 cfg->flip_180 ? "true" : "false",
                 cfg->user1_mic ? "true" : "false",
                 cfg->night_enabled ? "true" : "false",
                 cfg->night_start_min, cfg->night_end_min, cfg->night_brightness,
                 cfg->gaming_auto_open ? "true" : "false",
                 cfg->gaming_full_bright ? "true" : "false",
                 cfg->gaming_fps_window,
                 cfg->gaming_summary ? "true" : "false",
                 standby ? "true" : "false",
                 g_sh.multi_state.connected_count,
                 dp_json_escape(act_h, sizeof(act_h), g_sh.multi_state.active_host),
                 dp_json_escape(pri_h, sizeof(pri_h), cfg->primary_pc),
                 dp_json_escape(oth_h, sizeof(oth_h), other_pc),
                 other_active ? "true" : "false",
                 other_gaming ? "true" : "false");
        dp_net_send_cmd_slot(i, cmd);
    }
}

static void send_media_cmd(const char *action)
{
    char tok[64], act[48];
    char cmd[192];
    snprintf(cmd, sizeof(cmd), "{\"cmd\":\"media\",\"token\":\"%s\",\"action\":\"%s\"}",
             dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token),
             dp_json_escape(act, sizeof(act), action));
    dp_net_send_cmd(cmd);
}

static void send_media_seek_cmd(int pos_s)
{
    char tok[64];
    char cmd[192];
    if (pos_s < 0) pos_s = 0;
    snprintf(cmd, sizeof(cmd), "{\"cmd\":\"media\",\"token\":\"%s\",\"action\":\"seek\",\"pos_s\":%d}",
             dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token), pos_s);
    dp_net_send_cmd(cmd);
}

static void send_detail_cmd(bool open, bool is_gpu)
{
    char tok[64];
    char cmd[192];
    if (open) {
        snprintf(cmd, sizeof(cmd), "{\"cmd\":\"detail_open\",\"token\":\"%s\",\"kind\":\"%s\"}",
                 dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token),
                 is_gpu ? "gpu" : "cpu");
    } else {
        snprintf(cmd, sizeof(cmd), "{\"cmd\":\"detail_close\",\"token\":\"%s\"}",
                 dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token));
    }
    dp_net_send_cmd(cmd);
}

static void send_board_diag_now(void)
{
    dp_board_sys_diag_t sd;
    dp_read_board_sys_diag(&sd);

    char tok[64], esc_os[64], esc_ip[48], esc_if[32], esc_wip[48];
    char cmd[480];

    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        if (!g_sh.multi_state.slot_connected[i]) {
            continue;
        }
        char ip[40], iface[24];
        dp_net_rx_get_slot_endpoint(i, ip, sizeof(ip), iface, sizeof(iface));

        snprintf(cmd, sizeof(cmd),
                 "{\"cmd\":\"board_diag\",\"token\":\"%s\",\"fw\":\"%s\",\"os\":\"%s\","
                 "\"cpu_pct\":%d,\"soc_temp\":%.1f,\"ram_used_mb\":%d,\"ram_total_mb\":%d,"
                 "\"uptime_s\":%llu,\"ip\":\"%s\",\"iface\":\"%s\",\"wifi_dbm\":%d,"
                 "\"wifi_ip\":\"%s\",\"ssh_enabled\":%s}",
                 dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token),
                 DP_FW_VERSION,
                 dp_json_escape(esc_os, sizeof(esc_os), sd.os_name),
                 sd.cpu_pct, sd.soc_temp, sd.ram_used_mb, sd.ram_total_mb,
                 (unsigned long long)sd.uptime_s,
                 dp_json_escape(esc_ip, sizeof(esc_ip), ip),
                 dp_json_escape(esc_if, sizeof(esc_if), iface),
                 sd.wifi_dbm,
                 dp_json_escape(esc_wip, sizeof(esc_wip), sd.wifi_ip),
                 sd.ssh_enabled ? "true" : "false");
        dp_net_send_cmd_slot(i, cmd);
    }
}

static void sync_detail_slots_if_open(void)
{
    if (g_sh.active_screen != DP_SCREEN_DETAIL) {
        return;
    }
    if (g_sh.multi_state.active_slot >= 0) {
        int other = 1 - g_sh.multi_state.active_slot;
        if (g_sh.multi_state.slot_connected[other]) {
            char tok[64], close_cmd[192];
            snprintf(close_cmd, sizeof(close_cmd), "{\"cmd\":\"detail_close\",\"token\":\"%s\"}",
                     dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token));
            dp_net_send_cmd_slot(other, close_cmd);
        }
        send_detail_cmd(true, g_sh.det_is_gpu);
    }
}

static void on_home_pc_switch(void)
{
    if (!dp_net_rx_switch_active_pc()) {
        return;
    }
    dp_net_rx_poll_multi(&g_sh.multi_state);
    dp_ui_home_set_pc_count(g_sh.multi_state.connected_count);

    dp_metrics_t incoming;
    bool conn = false;
    if (dp_net_rx_poll(&incoming, &conn, NULL)) {
        g_sh.last_metrics = incoming;
        dp_cover_sync_ui(incoming.has_media ? incoming.media_art_id : 0, false);
    }
    g_sh.connected = conn;
    sync_agent_params();
    sync_detail_slots_if_open();
    if (g_sh.active_screen == DP_SCREEN_HOME) {
        dp_ui_home_update_metrics(&g_sh.last_metrics, home_is_live(), home_is_demo());
    } else if (g_sh.active_screen == DP_SCREEN_DETAIL) {
        refresh_detail_view(true);
    } else if (g_sh.active_screen == DP_SCREEN_GAMING) {
        refresh_gaming_view(true);
    } else {
        update_live_views(&g_sh.last_metrics);
    }

    char msg[64];
    snprintf(msg, sizeof(msg), "PC: %s",
             g_sh.multi_state.active_host[0] ? g_sh.multi_state.active_host : "—");
    show_osd_toast(msg);
}

void dp_ui_shell_set_demo_two_pc(bool enabled)
{
    dp_notify_queue_init(&g_sh.notify_q);
    dismiss_notify_banner(false);
    hide_gaming_summary();
    if (g_sh.osd_pill) {
        lv_obj_add_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN);
    }
    g_sh.demo_two_pc = enabled;
    if (enabled) {
        snprintf(g_sh.last_metrics.host, sizeof(g_sh.last_metrics.host), "DESKTOP-PRO");
        dp_ui_home_set_pc_count(2);
    } else {
        snprintf(g_sh.last_metrics.host, sizeof(g_sh.last_metrics.host), "DEMO");
        dp_ui_home_set_pc_count(0);
    }
    dp_ui_home_update_metrics(&g_sh.last_metrics, home_is_live(), home_is_demo());
}

static void send_audio_vol_cmd(const char *target_id, int vol)
{
    if (!target_id || !target_id[0]) {
        return;
    }
    char tok[64], tid[96];
    char cmd[224];
    snprintf(cmd, sizeof(cmd), "{\"cmd\":\"audio\",\"token\":\"%s\",\"target\":\"%s\",\"vol\":%d}",
             dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token),
             dp_json_escape(tid, sizeof(tid), target_id), vol);
    dp_net_send_cmd(cmd);
}

static void send_audio_mute_cmd(const char *target_id)
{
    if (!target_id || !target_id[0]) {
        return;
    }
    char tok[64], tid[96];
    char cmd[224];
    snprintf(cmd, sizeof(cmd),
             "{\"cmd\":\"audio\",\"token\":\"%s\",\"target\":\"%s\",\"toggle_mute\":true}",
             dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token),
             dp_json_escape(tid, sizeof(tid), target_id));
    dp_net_send_cmd(cmd);
}

static void on_open_web_config_cb(lv_event_t *e)
{
    (void)e;
    char tok[64];
    char cmd[128];
    snprintf(cmd, sizeof(cmd), "{\"cmd\":\"open_web_config\",\"token\":\"%s\"}",
             dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token));
    dp_net_send_cmd(cmd);
}

static struct tm *get_effective_tm(void)
{
    if (g_sh.clock_sync_valid) {
        int64_t elapsed_s = (int64_t)(lv_tick_get() - g_sh.clock_sync_tick_ms) / 1000;
        time_t adj = (time_t)(g_sh.clock_sync_utc + (int64_t)g_sh.clock_sync_tz_off + elapsed_s);
        return gmtime(&adj);
    }
    time_t now = time(NULL);
    return localtime(&now);
}

static int current_local_minutes(void)
{
    struct tm *lt = get_effective_tm();
    if (!lt) return 12 * 60;
    return lt->tm_hour * 60 + lt->tm_min;
}

static bool is_night_active(void)
{
    const dp_settings_t *cfg = dp_settings_get();
    if (!cfg->night_enabled) {
        return false;
    }
    int cur = current_local_minutes();
    int st  = cfg->night_start_min;
    int en  = cfg->night_end_min;
    if (st == en) {
        return false;
    }
    if (st > en) {
        return (cur >= st || cur < en);
    }
    return (cur >= st && cur < en);
}

static dp_theme_mode_t resolve_effective_theme_mode(void)
{
    const dp_settings_t *cfg = dp_settings_get();
    if (cfg->theme_mode == 1) {
        return DP_THEME_DARK;
    }
    if (cfg->theme_mode == 2) {
        if (cfg->night_enabled) {
            return is_night_active() ? DP_THEME_DARK : DP_THEME_LIGHT;
        }
        int cur = current_local_minutes();
        return (cur >= 20 * 60 || cur < 7 * 60) ? DP_THEME_DARK : DP_THEME_LIGHT;
    }
    return DP_THEME_LIGHT;
}

static void set_dim_overlay_state(bool hidden, bool clickable, lv_opa_t opa)
{
    if (!g_sh.dim_overlay) {
        return;
    }
    int h_val = hidden ? 1 : 0;
    int c_val = clickable ? 1 : 0;
    int o_val = (int)opa;

    if (g_sh.last_dim_hidden != h_val) {
        g_sh.last_dim_hidden = h_val;
        set_flag_if_diff(g_sh.dim_overlay, LV_OBJ_FLAG_HIDDEN, hidden);
    }
    if (g_sh.last_dim_clickable != c_val) {
        g_sh.last_dim_clickable = c_val;
        set_flag_if_diff(g_sh.dim_overlay, LV_OBJ_FLAG_CLICKABLE, clickable);
    }
    if (!hidden && g_sh.last_dim_opa != o_val) {
        g_sh.last_dim_opa = o_val;
        lv_obj_set_style_bg_opa(g_sh.dim_overlay, opa, 0);
    }
}

static void apply_brightness_visual(int pct)
{
    if (g_sh.last_hw_bright_pct != pct) {
        g_sh.last_hw_bright_pct = pct;
        dp_settings_apply_hw_backlight(pct);
    }
    if (!g_sh.dim_overlay) {
        return;
    }
    if (pct <= 0) {
        set_dim_overlay_state(false, true, LV_OPA_COVER);
        return;
    }
    if (pct >= 99) {
        set_dim_overlay_state(true, false, LV_OPA_TRANSP);
    } else {
        int opa = ((100 - pct) * 210) / 100;
        if (opa < 0) opa = 0;
        if (opa > 205) opa = 205;
        set_dim_overlay_state(false, false, (lv_opa_t)opa);
    }
}

static void update_effective_brightness(void)
{
    const dp_settings_t *cfg = dp_settings_get();
    bool gaming_now = g_sh.last_metrics.valid && g_sh.last_metrics.gaming.active;

    if (g_sh.screen_blackout) {
        apply_brightness_visual(0);
    } else if (cfg->gaming_full_bright && gaming_now) {
        apply_brightness_visual(100);
    } else if (g_sh.active_screen == DP_SCREEN_AMBIENT) {
        /* Attenuazione notturna automatica in StandBy (4E) */
        int base_b = is_night_active() ? cfg->night_brightness : cfg->brightness;
        int hw_amb = (base_b * 32) / 100;
        if (hw_amb < 12) hw_amb = 12;
        if (hw_amb > 45) hw_amb = 45;
        if (g_sh.last_hw_bright_pct != hw_amb) {
            g_sh.last_hw_bright_pct = hw_amb;
            dp_settings_apply_hw_backlight(hw_amb);
        }

        int vis_pct = (base_b * 68) / 100;
        int opa = ((100 - vis_pct) * 190) / 100;
        if (opa < 35) opa = 35;
        if (opa > 180) opa = 180;
        set_dim_overlay_state(false, false, (lv_opa_t)opa);
    } else if (is_night_active()) {
        apply_brightness_visual(cfg->night_brightness);
    } else {
        apply_brightness_visual(cfg->brightness);
    }
}

static void on_blackout_wake_cb(lv_event_t *e)
{
    (void)e;
    dp_ui_shell_wake_if_blackout();
}

static void hide_gaming_summary(void)
{
    if (g_sh.gsum_card) {
        lv_obj_add_flag(g_sh.gsum_card, LV_OBJ_FLAG_HIDDEN);
    }
}

static void on_gsum_dismiss_cb(lv_event_t *e)
{
    (void)e;
    hide_gaming_summary();
}

static void format_summary_duration(int secs, char *buf, size_t cap)
{
    if (secs < 0) secs = 0;
    int h = secs / 3600;
    int m = (secs % 3600) / 60;
    int s = secs % 60;
    if (h > 0) {
        snprintf(buf, cap, "%d h %02d min", h, m);
    } else if (m > 0) {
        snprintf(buf, cap, "%d min %02d s", m, s);
    } else {
        snprintf(buf, cap, "%d s", s);
    }
}

static void refresh_gaming_summary_view(void)
{
    if (!g_sh.gsum_card || !g_sh.cur_summary.valid) {
        return;
    }
    const dp_palette_t *p = dp_theme_palette();
    const dp_fonts_t *f = dp_theme_fonts();
    const dp_settings_t *cfg = dp_settings_get();
    const dp_gaming_summary_t *gs = &g_sh.cur_summary;

    dp_style_glass_panel(g_sh.gsum_card, p, 26);
    lv_obj_set_style_bg_color(g_sh.gsum_card,
                              (p->mode == DP_THEME_DARK) ? lv_color_make(0x11, 0x1A, 0x29)
                                                         : lv_color_make(0xFA, 0xFC, 0xFF), 0);
    lv_obj_set_style_bg_opa(g_sh.gsum_card, 252, 0);
    lv_obj_set_style_border_color(g_sh.gsum_card, p->acc, 0);
    lv_obj_set_style_border_opa(g_sh.gsum_card, 165, 0);

    dp_style_section_label(g_sh.gsum_eyebrow, p);
    lv_label_set_text(g_sh.gsum_eyebrow, dp_tr(STR_GSUM_HDR));
    lv_obj_set_style_text_color(g_sh.gsum_tap_hint, p->mute, 0);
    lv_label_set_text(g_sh.gsum_tap_hint, dp_tr(STR_GSUM_TAP_CLOSE));

    lv_obj_set_style_text_color(g_sh.gsum_title, p->ink, 0);
    lv_label_set_text(g_sh.gsum_title, gs->name[0] ? gs->name : "Game");
    lv_obj_set_style_text_color(g_sh.gsum_dur, p->acc, 0);
    lv_obj_set_style_bg_color(g_sh.gsum_div1, p->line_color, 0);
    lv_obj_set_style_bg_opa(g_sh.gsum_div1, p->line_opa, 0);
    lv_obj_set_style_bg_color(g_sh.gsum_div2, p->line_color, 0);
    lv_obj_set_style_bg_opa(g_sh.gsum_div2, p->line_opa, 0);

    char dur_buf[32];
    format_summary_duration(gs->duration_s, dur_buf, sizeof(dur_buf));
    char cpu_buf[24] = "—";
    char gpu_buf[24] = "—";
    char gavg_buf[24] = "—";
    if (gs->has_cpu_temp_max) {
        snprintf(cpu_buf, sizeof(cpu_buf), "%.0f °C", gs->cpu_temp_max);
    }
    if (gs->has_gpu_temp_max) {
        snprintf(gpu_buf, sizeof(gpu_buf), "%.0f °C", gs->gpu_temp_max);
    }
    if (gs->has_gpu_load_avg) {
        snprintf(gavg_buf, sizeof(gavg_buf), "%d %%", gs->gpu_load_avg);
    }
    bool cpu_hot = gs->has_cpu_temp_max && ((int)(gs->cpu_temp_max + 0.5f) >= cfg->warn_temp_c);
    bool gpu_hot = gs->has_gpu_temp_max && ((int)(gs->gpu_temp_max + 0.5f) >= cfg->warn_temp_c);

    if (gs->rtss) {
        lv_label_set_text(g_sh.gsum_dur, dur_buf);
        lv_obj_remove_flag(g_sh.gsum_dur, LV_OBJ_FLAG_HIDDEN);

        lv_label_set_text(g_sh.gsum_k_hdr[0], dp_tr(STR_GSUM_AVG_FPS));
        lv_label_set_text(g_sh.gsum_k_hdr[1], dp_tr(STR_GAMING_LOW1));
        lv_label_set_text(g_sh.gsum_k_hdr[2], dp_tr(STR_GAMING_FRAMETIME));

        char fps_b[16], low_b[16], ft_b[24];
        snprintf(fps_b, sizeof(fps_b), "%d", gs->fps_avg);
        snprintf(low_b, sizeof(low_b), "%d", gs->fps_low1);
        if (gs->ft_avg_tenths > 0) {
            snprintf(ft_b, sizeof(ft_b), "%d.%d ms", gs->ft_avg_tenths / 10, gs->ft_avg_tenths % 10);
        } else {
            snprintf(ft_b, sizeof(ft_b), "— ms");
        }
        lv_obj_set_style_text_font(g_sh.gsum_k_val[0], f->num_46, 0);
        lv_obj_set_style_text_font(g_sh.gsum_k_val[1], f->num_46, 0);
        lv_obj_set_style_text_font(g_sh.gsum_k_val[2], f->num_32, 0);
        lv_obj_set_y(g_sh.gsum_k_val[0], 116);
        lv_obj_set_y(g_sh.gsum_k_val[1], 116);
        lv_obj_set_y(g_sh.gsum_k_val[2], 124);
        lv_obj_set_style_text_color(g_sh.gsum_k_val[0], p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gsum_k_val[1], p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gsum_k_val[2], p->ink, 0);
        lv_label_set_text(g_sh.gsum_k_val[0], fps_b);
        lv_label_set_text(g_sh.gsum_k_val[1], low_b);
        lv_label_set_text(g_sh.gsum_k_val[2], ft_b);

        lv_label_set_text(g_sh.gsum_b_hdr[0], dp_tr(STR_GSUM_MAX_CPU));
        lv_label_set_text(g_sh.gsum_b_hdr[1], dp_tr(STR_GSUM_MAX_GPU));
        lv_label_set_text(g_sh.gsum_b_hdr[2], dp_tr(STR_GSUM_GPU_AVG));
        lv_label_set_text(g_sh.gsum_b_val[0], cpu_buf);
        lv_label_set_text(g_sh.gsum_b_val[1], gpu_buf);
        lv_label_set_text(g_sh.gsum_b_val[2], gavg_buf);
        lv_obj_set_style_text_color(g_sh.gsum_b_val[0], cpu_hot ? p->warm : p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gsum_b_val[1], gpu_hot ? p->warm : p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gsum_b_val[2], p->ink, 0);
        for (int i = 0; i < 3; i++) {
            dp_style_section_label(g_sh.gsum_k_hdr[i], p);
            dp_style_section_label(g_sh.gsum_b_hdr[i], p);
            lv_obj_remove_flag(g_sh.gsum_b_hdr[i], LV_OBJ_FLAG_HIDDEN);
            lv_obj_remove_flag(g_sh.gsum_b_val[i], LV_OBJ_FLAG_HIDDEN);
        }
    } else {
        lv_obj_add_flag(g_sh.gsum_dur, LV_OBJ_FLAG_HIDDEN);

        lv_label_set_text(g_sh.gsum_k_hdr[0], dp_tr(STR_GSUM_DURATION));
        lv_label_set_text(g_sh.gsum_k_hdr[1], dp_tr(STR_GSUM_MAX_CPU));
        lv_label_set_text(g_sh.gsum_k_hdr[2], dp_tr(STR_GSUM_MAX_GPU));
        lv_obj_set_style_text_font(g_sh.gsum_k_val[0], f->num_30, 0);
        lv_obj_set_style_text_font(g_sh.gsum_k_val[1], f->num_46, 0);
        lv_obj_set_style_text_font(g_sh.gsum_k_val[2], f->num_46, 0);
        lv_obj_set_y(g_sh.gsum_k_val[0], 124);
        lv_obj_set_y(g_sh.gsum_k_val[1], 116);
        lv_obj_set_y(g_sh.gsum_k_val[2], 116);
        lv_obj_set_style_text_color(g_sh.gsum_k_val[0], p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gsum_k_val[1], cpu_hot ? p->warm : p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gsum_k_val[2], gpu_hot ? p->warm : p->ink, 0);
        lv_label_set_text(g_sh.gsum_k_val[0], dur_buf);
        lv_label_set_text(g_sh.gsum_k_val[1], cpu_buf);
        lv_label_set_text(g_sh.gsum_k_val[2], gpu_buf);

        lv_label_set_text(g_sh.gsum_b_hdr[0], dp_tr(STR_GSUM_GPU_AVG));
        lv_label_set_text(g_sh.gsum_b_val[0], gavg_buf);
        lv_obj_set_style_text_color(g_sh.gsum_b_val[0], p->ink, 0);
        for (int i = 0; i < 3; i++) {
            dp_style_section_label(g_sh.gsum_k_hdr[i], p);
            dp_style_section_label(g_sh.gsum_b_hdr[i], p);
        }
        lv_obj_remove_flag(g_sh.gsum_b_hdr[0], LV_OBJ_FLAG_HIDDEN);
        lv_obj_remove_flag(g_sh.gsum_b_val[0], LV_OBJ_FLAG_HIDDEN);
        lv_obj_add_flag(g_sh.gsum_b_hdr[1], LV_OBJ_FLAG_HIDDEN);
        lv_obj_add_flag(g_sh.gsum_b_val[1], LV_OBJ_FLAG_HIDDEN);
        lv_obj_add_flag(g_sh.gsum_b_hdr[2], LV_OBJ_FLAG_HIDDEN);
        lv_obj_add_flag(g_sh.gsum_b_val[2], LV_OBJ_FLAG_HIDDEN);
    }
}

static void show_gaming_summary(const dp_gaming_summary_t *gs)
{
    if (!g_sh.gsum_card || !gs || !gs->valid) {
        return;
    }
    g_sh.cur_summary = *gs;
    refresh_gaming_summary_view();
    lv_obj_remove_flag(g_sh.gsum_card, LV_OBJ_FLAG_HIDDEN);
    lv_obj_move_foreground(g_sh.gsum_card);
    if (g_sh.osd_pill && !lv_obj_has_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN)) {
        lv_obj_move_foreground(g_sh.osd_pill);
    }
    g_sh.gsum_hide_ms = lv_tick_get() + 10000u;
}

static void build_gaming_summary_overlay(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *c = lv_obj_create(parent);
    lv_obj_set_pos(c, 70, 82);
    lv_obj_set_size(c, 660, 296);
    lv_obj_remove_flag(c, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_flag(c, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_flag(c, LV_OBJ_FLAG_HIDDEN);
    lv_obj_add_event_cb(c, on_gsum_dismiss_cb, LV_EVENT_CLICKED, NULL);
    g_sh.gsum_card = c;

    g_sh.gsum_eyebrow = lv_label_create(c);
    lv_label_set_text(g_sh.gsum_eyebrow, dp_tr(STR_GSUM_HDR));
    lv_obj_set_pos(g_sh.gsum_eyebrow, 28, 22);

    g_sh.gsum_tap_hint = lv_label_create(c);
    lv_label_set_text(g_sh.gsum_tap_hint, dp_tr(STR_GSUM_TAP_CLOSE));
    lv_obj_set_style_text_font(g_sh.gsum_tap_hint, f->reg_12, 0);
    lv_obj_set_width(g_sh.gsum_tap_hint, 212);
    lv_obj_set_style_text_align(g_sh.gsum_tap_hint, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gsum_tap_hint, 420, 20);

    g_sh.gsum_title = lv_label_create(c);
    lv_label_set_text(g_sh.gsum_title, "Game");
    lv_obj_set_style_text_font(g_sh.gsum_title, f->num_24, 0);
    lv_obj_set_width(g_sh.gsum_title, 440);
    lv_label_set_long_mode(g_sh.gsum_title, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.gsum_title, 28, 42);

    g_sh.gsum_dur = lv_label_create(c);
    lv_label_set_text(g_sh.gsum_dur, "");
    lv_obj_set_style_text_font(g_sh.gsum_dur, f->num_18, 0);
    lv_obj_set_width(g_sh.gsum_dur, 156);
    lv_obj_set_style_text_align(g_sh.gsum_dur, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gsum_dur, 476, 46);

    g_sh.gsum_div1 = lv_obj_create(c);
    lv_obj_remove_style_all(g_sh.gsum_div1);
    lv_obj_set_pos(g_sh.gsum_div1, 28, 82);
    lv_obj_set_size(g_sh.gsum_div1, 604, 1);

    for (int i = 0; i < 3; i++) {
        int32_t sx = 28 + i * 204;
        g_sh.gsum_k_hdr[i] = lv_label_create(c);
        lv_label_set_text(g_sh.gsum_k_hdr[i], "");
        lv_obj_set_pos(g_sh.gsum_k_hdr[i], sx, 98);

        g_sh.gsum_k_val[i] = lv_label_create(c);
        lv_label_set_text(g_sh.gsum_k_val[i], "—");
        lv_obj_set_style_text_font(g_sh.gsum_k_val[i], f->num_46, 0);
        lv_obj_set_pos(g_sh.gsum_k_val[i], sx, 116);
    }

    g_sh.gsum_div2 = lv_obj_create(c);
    lv_obj_remove_style_all(g_sh.gsum_div2);
    lv_obj_set_pos(g_sh.gsum_div2, 28, 200);
    lv_obj_set_size(g_sh.gsum_div2, 604, 1);

    for (int i = 0; i < 3; i++) {
        int32_t sx = 28 + i * 204;
        g_sh.gsum_b_hdr[i] = lv_label_create(c);
        lv_label_set_text(g_sh.gsum_b_hdr[i], "");
        lv_obj_set_pos(g_sh.gsum_b_hdr[i], sx, 218);

        g_sh.gsum_b_val[i] = lv_label_create(c);
        lv_label_set_text(g_sh.gsum_b_val[i], "—");
        lv_obj_set_style_text_font(g_sh.gsum_b_val[i], f->num_24, 0);
        lv_obj_set_pos(g_sh.gsum_b_val[i], sx, 236);
    }
}

void dp_ui_shell_show_demo_gaming_summary(bool with_rtss)
{
    if (g_sh.osd_pill) {
        lv_obj_add_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN);
    }
    dp_gaming_summary_t gs;
    memset(&gs, 0, sizeof(gs));
    gs.valid            = true;
    gs.id               = with_rtss ? 9001 : 9002;
    snprintf(gs.name, sizeof(gs.name), "%s", with_rtss ? "Cyberpunk 2077" : "Elden Ring");
    gs.duration_s       = with_rtss ? 4320 : 2715;
    gs.rtss             = with_rtss;
    gs.fps_avg          = with_rtss ? 139 : 0;
    gs.fps_low1         = with_rtss ? 118 : 0;
    gs.ft_avg_tenths    = with_rtss ? 72 : 0;
    gs.has_cpu_temp_max = true;
    gs.cpu_temp_max     = with_rtss ? 76.0f : 72.0f;
    gs.has_gpu_temp_max = true;
    gs.gpu_temp_max     = with_rtss ? 69.0f : 81.0f;
    gs.has_gpu_load_avg = true;
    gs.gpu_load_avg     = with_rtss ? 91 : 84;
    show_gaming_summary(&gs);
}

static void show_next_notify(void);

static void dismiss_notify_banner(bool advance_queue)
{
    g_sh.ntf_visible = false;
    if (g_sh.ntf_card) {
        lv_obj_add_flag(g_sh.ntf_card, LV_OBJ_FLAG_HIDDEN);
    }
    if (advance_queue) {
        dp_notify_queue_pop(&g_sh.notify_q);
        show_next_notify();
    }
}

static void on_ntf_dismiss_cb(lv_event_t *e)
{
    (void)e;
    dismiss_notify_banner(true);
}

static void on_ntf_gesture_cb(lv_event_t *e)
{
    (void)e;
    lv_indev_t *indev = lv_indev_active();
    if (indev && lv_indev_get_gesture_dir(indev) == LV_DIR_TOP) {
        lv_indev_wait_release(indev);
        dismiss_notify_banner(true);
    }
}

static void on_ntf_mute_mic_cb(lv_event_t *e)
{
    (void)e;
    g_sh.local_mic_muted = !g_sh.local_mic_muted;
    send_audio_mute_cmd("mic");
    dismiss_notify_banner(true);
    show_osd_toast(dp_tr(g_sh.local_mic_muted ? STR_OSD_MIC_ON : STR_OSD_MIC_OFF));
}

static void refresh_notify_banner_view(void)
{
    if (!g_sh.ntf_card || !g_sh.ntf_active.valid) {
        return;
    }
    const dp_palette_t *p = dp_theme_palette();
    const dp_notify_t *nt = &g_sh.ntf_active;

    dp_style_glass_panel(g_sh.ntf_card, p, 22);
    lv_obj_set_style_bg_color(g_sh.ntf_card,
                              (p->mode == DP_THEME_DARK) ? lv_color_make(0x13, 0x1D, 0x2F)
                                                         : lv_color_make(0xFA, 0xFC, 0xFF), 0);
    lv_obj_set_style_bg_opa(g_sh.ntf_card, 250, 0);
    lv_obj_set_style_border_color(g_sh.ntf_card, (nt->kind == 2) ? p->ok : p->acc, 0);
    lv_obj_set_style_border_opa(g_sh.ntf_card, 170, 0);

    lv_color_t badge_bg = (nt->kind == 2) ? p->ok : p->acc_soft;
    lv_opa_t badge_opa  = (nt->kind == 2) ? 45 : p->acc_soft_opa;
    lv_color_t icon_col = (nt->kind == 2) ? p->ok : p->acc;
    lv_obj_set_style_bg_color(g_sh.ntf_badge, badge_bg, 0);
    lv_obj_set_style_bg_opa(g_sh.ntf_badge, badge_opa, 0);

    const lv_image_dsc_t *ic = &ic_sc_gear;
    if (nt->kind == 2) ic = &ic_sc_mic;
    else if (nt->kind == 1) ic = &ic_sc_chat;
    lv_image_set_src(g_sh.ntf_icon, ic);
    tint_img(g_sh.ntf_icon, icon_col);

    dp_style_section_label(g_sh.ntf_app, p);
    lv_obj_set_style_text_color(g_sh.ntf_app, icon_col, 0);
    char app_up[36];
    snprintf(app_up, sizeof(app_up), "%s", nt->app);
    for (int i = 0; app_up[i]; i++) {
        app_up[i] = (char)toupper((unsigned char)app_up[i]);
    }
    lv_label_set_text(g_sh.ntf_app, app_up);

    int queued_extra = (g_sh.notify_q.count > 1) ? (g_sh.notify_q.count - 1) : 0;
    if (queued_extra > 0) {
        char qbuf[12];
        snprintf(qbuf, sizeof(qbuf), "+%d", queued_extra);
        lv_label_set_text(g_sh.ntf_queue_lbl, qbuf);
        lv_obj_set_style_text_color(g_sh.ntf_queue_lbl, p->mute, 0);
        lv_obj_remove_flag(g_sh.ntf_queue_lbl, LV_OBJ_FLAG_HIDDEN);
    } else {
        lv_obj_add_flag(g_sh.ntf_queue_lbl, LV_OBJ_FLAG_HIDDEN);
    }

    lv_obj_set_style_text_color(g_sh.ntf_title, p->ink, 0);
    lv_obj_set_style_text_color(g_sh.ntf_body, p->mute, 0);
    if (nt->title[0] != '\0') {
        lv_label_set_text(g_sh.ntf_title, nt->title);
        lv_label_set_text(g_sh.ntf_body, nt->body[0] ? nt->body : dp_tr(STR_NOTIFY_NEW));
    } else {
        lv_label_set_text(g_sh.ntf_title, nt->app);
        lv_label_set_text(g_sh.ntf_body, dp_tr(STR_NOTIFY_NEW));
    }

    bool is_call = (nt->kind == 2);
    if (is_call) {
        int32_t tx = 86;
        lv_obj_set_width(g_sh.ntf_title, 480);
        lv_obj_set_width(g_sh.ntf_body, 480);
        lv_obj_set_pos(g_sh.ntf_title, tx, 32);
        lv_obj_set_pos(g_sh.ntf_body, tx, 56);
        lv_obj_set_style_bg_color(g_sh.ntf_mute_btn, p->acc, 0);
        lv_obj_set_style_bg_opa(g_sh.ntf_mute_btn, LV_OPA_COVER, 0);
        lv_obj_set_style_border_width(g_sh.ntf_mute_btn, 0, 0);
        lv_obj_set_style_text_color(g_sh.ntf_mute_lbl, p->on_acc, 0);
        lv_label_set_text(g_sh.ntf_mute_lbl, dp_tr(STR_NOTIFY_MUTE_MIC));
        lv_obj_remove_flag(g_sh.ntf_mute_btn, LV_OBJ_FLAG_HIDDEN);
    } else {
        lv_obj_set_width(g_sh.ntf_title, 608);
        lv_obj_set_width(g_sh.ntf_body, 608);
        lv_obj_add_flag(g_sh.ntf_mute_btn, LV_OBJ_FLAG_HIDDEN);
    }
}

static void show_next_notify(void)
{
    const dp_notify_t *front = dp_notify_queue_peek(&g_sh.notify_q);
    if (!front || !g_sh.ntf_card) {
        g_sh.ntf_visible = false;
        if (g_sh.ntf_card) {
            lv_obj_add_flag(g_sh.ntf_card, LV_OBJ_FLAG_HIDDEN);
        }
        return;
    }
    g_sh.ntf_active = *front;
    g_sh.ntf_visible = true;
    refresh_notify_banner_view();
    lv_obj_remove_flag(g_sh.ntf_card, LV_OBJ_FLAG_HIDDEN);
    lv_obj_move_foreground(g_sh.ntf_card);
    if (g_sh.osd_pill && !lv_obj_has_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN)) {
        lv_obj_move_foreground(g_sh.osd_pill);
    }
    g_sh.ntf_hide_ms = lv_tick_get() + 6000u;
}

static void build_notify_banner(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *c = lv_obj_create(parent);
    lv_obj_set_pos(c, 40, 12);
    lv_obj_set_size(c, 720, 92);
    lv_obj_remove_flag(c, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_flag(c, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_flag(c, LV_OBJ_FLAG_HIDDEN);
    lv_obj_add_event_cb(c, on_ntf_dismiss_cb, LV_EVENT_CLICKED, NULL);
    lv_obj_add_event_cb(c, on_ntf_gesture_cb, LV_EVENT_GESTURE, NULL);
    g_sh.ntf_card = c;

    g_sh.ntf_badge = lv_obj_create(c);
    lv_obj_remove_style_all(g_sh.ntf_badge);
    lv_obj_set_pos(g_sh.ntf_badge, 18, 22);
    lv_obj_set_size(g_sh.ntf_badge, 48, 48);
    lv_obj_set_style_radius(g_sh.ntf_badge, 14, 0);
    lv_obj_remove_flag(g_sh.ntf_badge, LV_OBJ_FLAG_CLICKABLE);

    g_sh.ntf_icon = lv_image_create(g_sh.ntf_badge);
    lv_image_set_src(g_sh.ntf_icon, &ic_sc_chat);
    lv_obj_center(g_sh.ntf_icon);

    g_sh.ntf_app = lv_label_create(c);
    lv_label_set_text(g_sh.ntf_app, "APP");
    lv_obj_set_pos(g_sh.ntf_app, 86, 14);

    g_sh.ntf_queue_lbl = lv_label_create(c);
    lv_label_set_text(g_sh.ntf_queue_lbl, "");
    lv_obj_set_style_text_font(g_sh.ntf_queue_lbl, f->reg_12, 0);
    lv_obj_set_width(g_sh.ntf_queue_lbl, 60);
    lv_obj_set_style_text_align(g_sh.ntf_queue_lbl, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.ntf_queue_lbl, 636, 13);

    g_sh.ntf_title = lv_label_create(c);
    lv_label_set_text(g_sh.ntf_title, "");
    lv_obj_set_style_text_font(g_sh.ntf_title, f->med_14, 0);
    lv_obj_set_width(g_sh.ntf_title, 608);
    lv_label_set_long_mode(g_sh.ntf_title, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.ntf_title, 86, 32);

    g_sh.ntf_body = lv_label_create(c);
    lv_label_set_text(g_sh.ntf_body, "");
    lv_obj_set_style_text_font(g_sh.ntf_body, f->reg_12, 0);
    lv_obj_set_width(g_sh.ntf_body, 608);
    lv_label_set_long_mode(g_sh.ntf_body, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.ntf_body, 86, 56);

    g_sh.ntf_mute_btn = lv_obj_create(c);
    lv_obj_set_size(g_sh.ntf_mute_btn, 114, 34);
    lv_obj_set_pos(g_sh.ntf_mute_btn, 584, 34);
    lv_obj_set_style_radius(g_sh.ntf_mute_btn, 17, 0);
    lv_obj_remove_flag(g_sh.ntf_mute_btn, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_flag(g_sh.ntf_mute_btn, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_flag(g_sh.ntf_mute_btn, LV_OBJ_FLAG_HIDDEN);
    lv_obj_add_event_cb(g_sh.ntf_mute_btn, on_ntf_mute_mic_cb, LV_EVENT_CLICKED, NULL);

    g_sh.ntf_mute_lbl = lv_label_create(g_sh.ntf_mute_btn);
    lv_label_set_text(g_sh.ntf_mute_lbl, dp_tr(STR_NOTIFY_MUTE_MIC));
    lv_obj_set_style_text_font(g_sh.ntf_mute_lbl, f->med_14, 0);
    lv_obj_center(g_sh.ntf_mute_lbl);
}

void dp_ui_shell_show_demo_notify(int kind)
{
    if (g_sh.osd_pill) {
        lv_obj_add_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN);
    }
    hide_gaming_summary();
    dp_notify_queue_init(&g_sh.notify_q);
    dp_notify_t nt;
    memset(&nt, 0, sizeof(nt));
    nt.valid = true;
    nt.id    = (kind == 2) ? 7002 : 7001;
    nt.kind  = kind;
    if (kind == 2) {
        snprintf(nt.app, sizeof(nt.app), "Discord");
        snprintf(nt.title, sizeof(nt.title), "Alex — Chiamata vocale in arrivo");
        snprintf(nt.body, sizeof(nt.body), "Canale Squadra · Clicca per rispondere sul PC");
    } else {
        snprintf(nt.app, sizeof(nt.app), "WhatsApp");
        snprintf(nt.title, sizeof(nt.title), "Marco");
        snprintf(nt.body, sizeof(nt.body), "Sei online stasera per una partita veloce?");
    }
    dp_notify_queue_push(&g_sh.notify_q, &nt);
    show_next_notify();
}

static void show_osd_toast(const char *msg)
{
    if (!g_sh.osd_pill || !msg) {
        return;
    }
    const dp_palette_t *p = dp_theme_palette();
    dp_style_glass_panel(g_sh.osd_pill, p, 20);
    lv_obj_set_style_bg_color(g_sh.osd_pill,
                              (p->mode == DP_THEME_DARK) ? lv_color_make(0x16, 0x1B, 0x26)
                                                         : lv_color_make(0xFA, 0xFC, 0xFF), 0);
    lv_obj_set_style_bg_opa(g_sh.osd_pill, 238, 0);
    lv_obj_set_style_border_color(g_sh.osd_pill, p->acc, 0);
    lv_obj_set_style_border_opa(g_sh.osd_pill, 190, 0);
    lv_obj_set_style_pad_left(g_sh.osd_pill, 20, 0);
    lv_obj_set_style_pad_right(g_sh.osd_pill, 20, 0);
    lv_obj_set_style_pad_top(g_sh.osd_pill, 9, 0);
    lv_obj_set_style_pad_bottom(g_sh.osd_pill, 9, 0);
    lv_obj_set_style_text_color(g_sh.osd_lbl, p->ink, 0);

    lv_label_set_text(g_sh.osd_lbl, msg);
    lv_obj_remove_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN);
    lv_obj_move_foreground(g_sh.osd_pill);
    lv_obj_align(g_sh.osd_pill, LV_ALIGN_TOP_MID, 0, 12);
    g_sh.osd_hide_ms = lv_tick_get() + 1800u;
}

/* ==================== Callback Navigazione, Media, Audio & Shortcuts ==================== */

static void on_dock_btn_clicked(lv_event_t *e)
{
    int idx = (int)(intptr_t)lv_event_get_user_data(e);
    if (idx < 0 || idx >= DP_DOCK_COUNT) {
        return;
    }
    g_sh.auto_entered_ambient = false;
    g_sh.auto_entered_gaming  = false;
    dp_ui_shell_show_screen(k_dock_screens[idx]);
}

static void on_home_nav(int idx)
{
    if (idx == DP_HOME_OPEN_CPU_DETAIL) {
        dp_ui_shell_open_detail(false);
    } else if (idx == DP_HOME_OPEN_GPU_DETAIL) {
        dp_ui_shell_open_detail(true);
    } else if (idx >= 0 && idx < DP_SCREEN_COUNT) {
        dp_ui_shell_show_screen((dp_screen_id_t)idx);
    }
}

static void on_det_back_clicked(lv_event_t *e)
{
    (void)e;
    dp_ui_shell_show_screen(DP_SCREEN_HOME);
}

static void on_open_settings_clicked(void)
{
    if (g_sh.active_screen == DP_SCREEN_SETTINGS) {
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
    } else {
        dp_ui_shell_show_screen(DP_SCREEN_SETTINGS);
    }
}

static void on_amb_back_clicked(lv_event_t *e)
{
    (void)e;
    g_sh.auto_entered_ambient = false;
    dp_screen_id_t dst = (g_sh.prev_non_ambient != DP_SCREEN_AMBIENT) ? g_sh.prev_non_ambient : DP_SCREEN_HOME;
    dp_ui_shell_show_screen(dst);
}

static void on_music_prev_cb(lv_event_t *e) { (void)e; send_media_cmd("prev"); }
static void on_music_play_cb(lv_event_t *e)
{
    (void)e;
    g_sh.last_metrics.media_playing = !g_sh.last_metrics.media_playing;
    lv_image_set_src(g_sh.music_play_img,
                     g_sh.last_metrics.media_playing ? &ic_media_pause : &ic_media_play);
    send_media_cmd("play_pause");
}
static void on_music_next_cb(lv_event_t *e) { (void)e; send_media_cmd("next"); }

static void on_music_seek_cb(lv_event_t *e)
{
    int dur = g_sh.last_metrics.media_dur_s;
    if (dur <= 0 || !g_sh.music_bar) {
        return;
    }
    lv_event_code_t code = lv_event_get_code(e);
    int val = lv_slider_get_value(g_sh.music_bar);
    int pos = (val * dur + 500) / 1000;
    if (pos < 0) pos = 0;
    if (pos > dur) pos = dur;

    g_sh.music_seek_lock_ms = lv_tick_get() + 900u;

    char buf[32], rem_s[24];
    format_mmss(pos, buf, sizeof(buf));
    set_label_if_diff(g_sh.music_t_cur, buf);
    format_mmss(dur - pos, rem_s, sizeof(rem_s));
    snprintf(buf, sizeof(buf), "−%s", rem_s);
    set_label_if_diff(g_sh.music_t_end, buf);

    if (code == LV_EVENT_RELEASED) {
        g_sh.last_metrics.media_pos_s = pos;
        send_media_seek_cmd(pos);
    }
}

static void on_music_vol_changed(lv_event_t *e)
{
    lv_event_code_t code = lv_event_get_code(e);
    int val = lv_slider_get_value(g_sh.music_vol_slider);
    g_sh.music_vol_cur = val;
    char buf[16];
    snprintf(buf, sizeof(buf), "%d", val);
    set_label_if_diff(g_sh.music_vol_val, buf);

    uint32_t now = lv_tick_get();
    g_sh.music_vol_lock_ms = now + 500;
    if (code == LV_EVENT_RELEASED || (now - g_sh.music_vol_last_tx_ms) >= 60) {
        g_sh.music_vol_last_tx_ms = now;
        send_audio_vol_cmd(g_sh.music_vol_id[0] ? g_sh.music_vol_id : "master", val);
    }
}

static void on_music_vol_step_cb(lv_event_t *e)
{
    int delta = (int)(intptr_t)lv_event_get_user_data(e);
    int val = g_sh.music_vol_cur + delta;
    if (val < 0) val = 0;
    if (val > 100) val = 100;
    g_sh.music_vol_cur = val;
    lv_slider_set_value(g_sh.music_vol_slider, val, LV_ANIM_OFF);
    char buf[16];
    snprintf(buf, sizeof(buf), "%d", val);
    set_label_if_diff(g_sh.music_vol_val, buf);
    uint32_t now = lv_tick_get();
    g_sh.music_vol_lock_ms = now + 500;
    g_sh.music_vol_last_tx_ms = now;
    send_audio_vol_cmd(g_sh.music_vol_id[0] ? g_sh.music_vol_id : "master", val);
}

static void on_music_vol_mute_cb(lv_event_t *e)
{
    (void)e;
    g_sh.music_vol_muted = !g_sh.music_vol_muted;
    g_sh.music_vol_lock_ms = lv_tick_get() + 500;
    refresh_music_vol_style(dp_theme_palette());
    send_audio_mute_cmd(g_sh.music_vol_id[0] ? g_sh.music_vol_id : "master");
}

static void on_audio_slider_event(lv_event_t *e)
{
    int idx = (int)(intptr_t)lv_event_get_user_data(e);
    if (!g_sh.audio_active[idx]) {
        return;
    }
    lv_event_code_t code = lv_event_get_code(e);
    int val = lv_slider_get_value(g_sh.audio_sliders[idx]);
    char buf[16];
    if (g_sh.audio_muted[idx]) {
        snprintf(buf, sizeof(buf), "%s", dp_tr(STR_AUDIO_MUTE_LBL));
    } else {
        snprintf(buf, sizeof(buf), "%d%%", val);
    }
    set_label_if_diff(g_sh.audio_vals[idx], buf);

    uint32_t now = lv_tick_get();
    g_sh.audio_lock_ms[idx] = now + 500;
    if (code == LV_EVENT_RELEASED || (now - g_sh.audio_last_tx_ms[idx]) >= 60) {
        g_sh.audio_last_tx_ms[idx] = now;
        send_audio_vol_cmd(g_sh.audio_ids[idx], val);
    }
}

static void on_audio_mute_clicked(lv_event_t *e)
{
    int idx = (int)(intptr_t)lv_event_get_user_data(e);
    if (!g_sh.audio_active[idx]) {
        return;
    }
    g_sh.audio_muted[idx] = !g_sh.audio_muted[idx];
    g_sh.audio_lock_ms[idx] = lv_tick_get() + 500;
    refresh_audio_channel_style(idx, dp_theme_palette());
    send_audio_mute_cmd(g_sh.audio_ids[idx]);
}

static void on_shortcut_tile_clicked(lv_event_t *e)
{
    int idx = (int)(intptr_t)lv_event_get_user_data(e);
    if (idx < 0 || idx >= DP_SHORTCUT_MAX || !g_sh.sc_ids[idx][0]) {
        return;
    }
    char tok[64], sid[48];
    char cmd[176];
    snprintf(cmd, sizeof(cmd), "{\"cmd\":\"shortcut\",\"token\":\"%s\",\"id\":\"%s\"}",
             dp_json_escape(tok, sizeof(tok), dp_settings_get()->lan_token),
             dp_json_escape(sid, sizeof(sid), g_sh.sc_ids[idx]));
    dp_net_send_cmd(cmd);
}

/* ==================== Callback Settings ==================== */

static void on_set_theme_cb(lv_event_t *e)
{
    int mode = (int)(intptr_t)lv_event_get_user_data(e);
    dp_settings_get()->theme_mode = mode;
    dp_settings_save();
    dp_theme_set_mode(resolve_effective_theme_mode());
    apply_current_theme();
    sync_agent_params();
}

static void on_set_user1_cb(lv_event_t *e)
{
    bool mic = ((int)(intptr_t)lv_event_get_user_data(e) != 0);
    dp_settings_get()->user1_mic = mic;
    dp_settings_save();
    apply_current_theme();
    sync_agent_params();
}

static void on_set_lang_cb(lv_event_t *e)
{
    int lang = (int)(intptr_t)lv_event_get_user_data(e);
    dp_settings_get()->lang = lang;
    dp_settings_save();
    refresh_all_i18n();
    apply_current_theme();
    sync_agent_params();
}

static void on_set_accent_cb(lv_event_t *e)
{
    int acc = (int)(intptr_t)lv_event_get_user_data(e);
    dp_settings_get()->accent = acc;
    dp_settings_save();
    dp_ui_shell_set_accent((dp_accent_id_t)acc);
    sync_agent_params();
}

static void on_set_bright_cb(lv_event_t *e)
{
    lv_event_code_t code = lv_event_get_code(e);
    int val = lv_slider_get_value(g_sh.set_slider_bright);
    dp_settings_get()->brightness = val;
    char buf[16];
    snprintf(buf, sizeof(buf), "%d%%", val);
    lv_label_set_text(g_sh.set_lbl_bright_val, buf);
    update_effective_brightness();
    if (code == LV_EVENT_RELEASED) {
        dp_settings_save();
        sync_agent_params();
    }
}

static void on_set_amb_cb(lv_event_t *e)
{
    int mode = (int)(intptr_t)lv_event_get_user_data(e);
    dp_settings_get()->auto_ambient = mode;
    dp_settings_save();
    apply_current_theme();
    sync_agent_params();
}

static void on_set_warn_cb(lv_event_t *e)
{
    int temp_c = (int)(intptr_t)lv_event_get_user_data(e);
    dp_settings_get()->warn_temp_c = temp_c;
    dp_settings_save();
    apply_current_theme();
    sync_agent_params();
}

static void on_set_intv_cb(lv_event_t *e)
{
    int idx = (int)(intptr_t)lv_event_get_user_data(e);
    dp_settings_get()->interval_idx = idx;
    dp_settings_save();
    sync_agent_params();
    apply_current_theme();
}

static void on_set_pawnio_cb(lv_event_t *e)
{
    (void)e;
    dp_settings_t *cfg = dp_settings_get();
    cfg->cpu_temp_opt = !cfg->cpu_temp_opt;
    dp_settings_save();
    sync_agent_params();
    apply_current_theme();
}

static void on_set_flip_cb(lv_event_t *e)
{
    (void)e;
    dp_settings_t *cfg = dp_settings_get();
    dp_settings_apply_rotation(!cfg->flip_180);
    dp_settings_save();
    apply_current_theme();
    sync_agent_params();
}

/* ==================== Costruzione Viste ==================== */

static void build_music_view(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *v = lv_obj_create(parent);
    lv_obj_remove_style_all(v);
    lv_obj_set_size(v, DP_SCREEN_W, 408);
    lv_obj_remove_flag(v, LV_OBJ_FLAG_SCROLLABLE);
    g_sh.views[DP_SCREEN_MUSIC] = v;

    snprintf(g_sh.music_vol_id, sizeof(g_sh.music_vol_id), "master");
    g_sh.music_vol_cur = 100;

    /* Card sinistra: Brano, copertina, barra avanzamento e controlli */
    g_sh.music_card = lv_obj_create(v);
    lv_obj_set_pos(g_sh.music_card, 18, 16);
    lv_obj_set_size(g_sh.music_card, 504, 382);

    g_sh.music_art = lv_obj_create(g_sh.music_card);
    lv_obj_remove_style_all(g_sh.music_art);
    lv_obj_set_pos(g_sh.music_art, 28, 28);
    lv_obj_set_size(g_sh.music_art, DP_COVER_BIG_SZ, DP_COVER_BIG_SZ);
    lv_obj_set_style_radius(g_sh.music_art, 18, 0);

    g_sh.music_art_img = lv_image_create(g_sh.music_art);
    lv_image_set_src(g_sh.music_art_img, &ic_dock_music);
    lv_obj_center(g_sh.music_art_img);

    g_sh.music_hdr = lv_label_create(g_sh.music_card);
    lv_label_set_text(g_sh.music_hdr, dp_tr(STR_MUSIC_PLAYING_HDR));
    lv_obj_set_pos(g_sh.music_hdr, 236, 36);

    g_sh.music_title = lv_label_create(g_sh.music_card);
    lv_label_set_text(g_sh.music_title, dp_tr(STR_MUSIC_IDLE_TITLE));
    lv_obj_set_style_text_font(g_sh.music_title, f->num_24, 0);
    lv_obj_set_size(g_sh.music_title, 240, 64);
    lv_label_set_long_mode(g_sh.music_title, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.music_title, 236, 62);

    g_sh.music_artist = lv_label_create(g_sh.music_card);
    lv_label_set_text(g_sh.music_artist, dp_tr(STR_MUSIC_IDLE_ARTIST));
    lv_obj_set_style_text_font(g_sh.music_artist, f->med_14, 0);
    lv_obj_set_width(g_sh.music_artist, 240);
    lv_label_set_long_mode(g_sh.music_artist, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.music_artist, 236, 134);

    g_sh.music_bar = lv_slider_create(g_sh.music_card);
    lv_obj_set_pos(g_sh.music_bar, 28, 241);
    lv_obj_set_size(g_sh.music_bar, 448, 8);
    lv_slider_set_range(g_sh.music_bar, 0, 1000);
    lv_slider_set_value(g_sh.music_bar, 0, LV_ANIM_OFF);
    lv_obj_set_ext_click_area(g_sh.music_bar, 18);
    lv_obj_remove_flag(g_sh.music_bar, LV_OBJ_FLAG_GESTURE_BUBBLE);
    lv_obj_add_event_cb(g_sh.music_bar, on_music_seek_cb, LV_EVENT_VALUE_CHANGED, NULL);
    lv_obj_add_event_cb(g_sh.music_bar, on_music_seek_cb, LV_EVENT_RELEASED, NULL);

    g_sh.music_t_cur = lv_label_create(g_sh.music_card);
    lv_label_set_text(g_sh.music_t_cur, "0:00");
    lv_obj_set_style_text_font(g_sh.music_t_cur, f->reg_12, 0);
    lv_obj_set_pos(g_sh.music_t_cur, 28, 256);

    g_sh.music_t_end = lv_label_create(g_sh.music_card);
    lv_label_set_text(g_sh.music_t_end, "0:00");
    lv_obj_set_style_text_font(g_sh.music_t_end, f->reg_12, 0);
    lv_obj_set_width(g_sh.music_t_end, 64);
    lv_obj_set_style_text_align(g_sh.music_t_end, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.music_t_end, 412, 256);

    lv_obj_t *prev = lv_obj_create(g_sh.music_card);
    lv_obj_remove_style_all(prev);
    lv_obj_set_pos(prev, 148, 298);
    lv_obj_set_size(prev, 54, 54);
    lv_obj_add_flag(prev, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(prev, on_music_prev_cb, LV_EVENT_CLICKED, NULL);
    g_sh.music_prev_img = lv_image_create(prev);
    lv_image_set_src(g_sh.music_prev_img, &ic_media_prev);
    lv_obj_center(g_sh.music_prev_img);

    g_sh.music_play_bg = lv_obj_create(g_sh.music_card);
    lv_obj_remove_style_all(g_sh.music_play_bg);
    lv_obj_set_pos(g_sh.music_play_bg, 222, 294);
    lv_obj_set_size(g_sh.music_play_bg, 60, 60);
    lv_obj_set_style_radius(g_sh.music_play_bg, LV_RADIUS_CIRCLE, 0);
    lv_obj_add_flag(g_sh.music_play_bg, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_sh.music_play_bg, on_music_play_cb, LV_EVENT_CLICKED, NULL);
    g_sh.music_play_img = lv_image_create(g_sh.music_play_bg);
    lv_image_set_src(g_sh.music_play_img, &ic_media_play);
    lv_obj_center(g_sh.music_play_img);

    lv_obj_t *next = lv_obj_create(g_sh.music_card);
    lv_obj_remove_style_all(next);
    lv_obj_set_pos(next, 302, 298);
    lv_obj_set_size(next, 54, 54);
    lv_obj_add_flag(next, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(next, on_music_next_cb, LV_EVENT_CLICKED, NULL);
    g_sh.music_next_img = lv_image_create(next);
    lv_image_set_src(g_sh.music_next_img, &ic_media_next);
    lv_obj_center(g_sh.music_next_img);

    /* Card destra: Volume app attiva / Master (niente "Mi piace", niente "Uscita") */
    g_sh.music_vol_card = lv_obj_create(v);
    lv_obj_set_pos(g_sh.music_vol_card, 534, 16);
    lv_obj_set_size(g_sh.music_vol_card, 248, 382);

    g_sh.music_vol_hdr = lv_label_create(g_sh.music_vol_card);
    lv_label_set_text(g_sh.music_vol_hdr, "VOLUME · MASTER");
    lv_obj_set_width(g_sh.music_vol_hdr, 200);
    lv_label_set_long_mode(g_sh.music_vol_hdr, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.music_vol_hdr, 24, 24);

    lv_obj_t *vol_row = lv_obj_create(g_sh.music_vol_card);
    lv_obj_remove_style_all(vol_row);
    lv_obj_set_size(vol_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(vol_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(vol_row, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_END, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(vol_row, 3, 0);
    lv_obj_align(vol_row, LV_ALIGN_TOP_MID, 0, 74);

    g_sh.music_vol_val = lv_label_create(vol_row);
    lv_label_set_text(g_sh.music_vol_val, "100");
    lv_obj_set_style_text_font(g_sh.music_vol_val, f->num_64, 0);
    lv_obj_set_style_text_letter_space(g_sh.music_vol_val, -2, 0);

    g_sh.music_vol_pct = lv_label_create(vol_row);
    lv_label_set_text(g_sh.music_vol_pct, "%");
    lv_obj_set_style_text_font(g_sh.music_vol_pct, f->num_24, 0);
    lv_obj_set_style_pad_bottom(g_sh.music_vol_pct, 10, 0);

    g_sh.music_vol_minus_btn = lv_obj_create(g_sh.music_vol_card);
    lv_obj_remove_style_all(g_sh.music_vol_minus_btn);
    lv_obj_set_pos(g_sh.music_vol_minus_btn, 14, 174);
    lv_obj_set_size(g_sh.music_vol_minus_btn, 44, 44);
    lv_obj_add_flag(g_sh.music_vol_minus_btn, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_sh.music_vol_minus_btn, on_music_vol_step_cb, LV_EVENT_CLICKED, (void *)(intptr_t)-5);
    g_sh.music_vol_minus_lbl = lv_label_create(g_sh.music_vol_minus_btn);
    lv_label_set_text(g_sh.music_vol_minus_lbl, "−");
    lv_obj_set_style_text_font(g_sh.music_vol_minus_lbl, f->num_24, 0);
    lv_obj_center(g_sh.music_vol_minus_lbl);

    g_sh.music_vol_slider = lv_slider_create(g_sh.music_vol_card);
    lv_obj_set_pos(g_sh.music_vol_slider, 62, 192);
    lv_obj_set_size(g_sh.music_vol_slider, 124, 8);
    lv_slider_set_range(g_sh.music_vol_slider, 0, 100);
    lv_slider_set_value(g_sh.music_vol_slider, 100, LV_ANIM_OFF);
    lv_obj_remove_flag(g_sh.music_vol_slider, LV_OBJ_FLAG_GESTURE_BUBBLE);
    lv_obj_add_event_cb(g_sh.music_vol_slider, on_music_vol_changed, LV_EVENT_VALUE_CHANGED, NULL);
    lv_obj_add_event_cb(g_sh.music_vol_slider, on_music_vol_changed, LV_EVENT_RELEASED, NULL);

    g_sh.music_vol_plus_btn = lv_obj_create(g_sh.music_vol_card);
    lv_obj_remove_style_all(g_sh.music_vol_plus_btn);
    lv_obj_set_pos(g_sh.music_vol_plus_btn, 190, 174);
    lv_obj_set_size(g_sh.music_vol_plus_btn, 44, 44);
    lv_obj_add_flag(g_sh.music_vol_plus_btn, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_sh.music_vol_plus_btn, on_music_vol_step_cb, LV_EVENT_CLICKED, (void *)(intptr_t)5);
    g_sh.music_vol_plus_lbl = lv_label_create(g_sh.music_vol_plus_btn);
    lv_label_set_text(g_sh.music_vol_plus_lbl, "+");
    lv_obj_set_style_text_font(g_sh.music_vol_plus_lbl, f->num_24, 0);
    lv_obj_center(g_sh.music_vol_plus_lbl);

    g_sh.music_vol_mute_btn = lv_obj_create(g_sh.music_vol_card);
    lv_obj_remove_style_all(g_sh.music_vol_mute_btn);
    lv_obj_set_pos(g_sh.music_vol_mute_btn, 24, 304);
    lv_obj_set_size(g_sh.music_vol_mute_btn, 200, 50);
    lv_obj_set_style_radius(g_sh.music_vol_mute_btn, 18, 0);
    lv_obj_add_flag(g_sh.music_vol_mute_btn, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_sh.music_vol_mute_btn, on_music_vol_mute_cb, LV_EVENT_CLICKED, NULL);

    lv_obj_t *m_row = lv_obj_create(g_sh.music_vol_mute_btn);
    lv_obj_remove_style_all(m_row);
    lv_obj_set_size(m_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(m_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(m_row, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(m_row, 8, 0);
    lv_obj_remove_flag(m_row, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_center(m_row);

    g_sh.music_vol_mute_img = lv_image_create(m_row);
    lv_image_set_src(g_sh.music_vol_mute_img, &ic_vol_high);
    g_sh.music_vol_mute_lbl = lv_label_create(m_row);
    lv_label_set_text(g_sh.music_vol_mute_lbl, dp_tr(STR_ON));
    lv_obj_set_style_text_font(g_sh.music_vol_mute_lbl, f->med_14, 0);
}

static void build_weather_view(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *v = lv_obj_create(parent);
    lv_obj_remove_style_all(v);
    lv_obj_set_size(v, DP_SCREEN_W, 408);
    lv_obj_remove_flag(v, LV_OBJ_FLAG_SCROLLABLE);
    g_sh.views[DP_SCREEN_WEATHER] = v;

    /* Card sinistra: Meteo attuale + 4 sottotessere della stessa dimensione (125x78) */
    g_sh.weather_main = lv_obj_create(v);
    lv_obj_set_pos(g_sh.weather_main, 18, 16);
    lv_obj_set_size(g_sh.weather_main, 292, 382);

    g_sh.weather_hdr = lv_label_create(g_sh.weather_main);
    lv_label_set_text(g_sh.weather_hdr, "CATANIA · ADESSO");
    lv_obj_set_width(g_sh.weather_hdr, 256);
    lv_label_set_long_mode(g_sh.weather_hdr, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.weather_hdr, 18, 16);

    g_sh.weather_temp = lv_label_create(g_sh.weather_main);
    lv_label_set_text(g_sh.weather_temp, "—°");
    lv_obj_set_style_text_font(g_sh.weather_temp, f->num_64, 0);
    lv_obj_set_style_text_letter_space(g_sh.weather_temp, -2, 0);
    lv_obj_set_pos(g_sh.weather_temp, 18, 40);

    g_sh.weather_icon = lv_image_create(g_sh.weather_main);
    lv_image_set_src(g_sh.weather_icon, &ic_wx_partly_lg);
    lv_obj_set_pos(g_sh.weather_icon, 224, 54);

    g_sh.weather_desc = lv_label_create(g_sh.weather_main);
    lv_label_set_text(g_sh.weather_desc, "—");
    lv_obj_set_style_text_font(g_sh.weather_desc, f->med_14, 0);
    lv_obj_set_width(g_sh.weather_desc, 256);
    lv_label_set_long_mode(g_sh.weather_desc, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.weather_desc, 18, 120);

    g_sh.weather_sub = lv_label_create(g_sh.weather_main);
    lv_label_set_text(g_sh.weather_sub, "Open-Meteo");
    lv_obj_set_style_text_font(g_sh.weather_sub, f->reg_12, 0);
    lv_obj_set_width(g_sh.weather_sub, 256);
    lv_label_set_long_mode(g_sh.weather_sub, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.weather_sub, 18, 144);

    for (int i = 0; i < 4; i++) {
        int col = i % 2;
        int row = i / 2;
        lv_obj_t *t = lv_obj_create(g_sh.weather_main);
        lv_obj_remove_style_all(t);
        lv_obj_set_pos(t, 16 + col * 135, 192 + row * 88);
        lv_obj_set_size(t, 125, 78);
        lv_obj_set_style_radius(t, 14, 0);
        lv_obj_remove_flag(t, LV_OBJ_FLAG_SCROLLABLE);
        g_sh.weather_tiles[i] = t;

        lv_obj_t *th = lv_label_create(t);
        lv_label_set_text(th, "—");
        lv_obj_set_pos(th, 10, 10);
        g_sh.weather_tile_hdrs[i] = th;

        lv_obj_t *tv = lv_label_create(t);
        lv_label_set_text(tv, "—");
        lv_obj_set_style_text_font(tv, (i == 3) ? f->reg_13 : f->med_14, 0);
        lv_obj_set_width(tv, 105);
        lv_obj_set_pos(tv, 10, (i == 3) ? 31 : 36);
        g_sh.weather_tile_vals[i] = tv;
    }

    /* Card destra alta: Prossime ore (7 slot) */
    g_sh.weather_hourly_card = lv_obj_create(v);
    lv_obj_set_pos(g_sh.weather_hourly_card, 322, 16);
    lv_obj_set_size(g_sh.weather_hourly_card, 460, 136);

    g_sh.weather_hourly_hdr = lv_label_create(g_sh.weather_hourly_card);
    lv_label_set_text(g_sh.weather_hourly_hdr, dp_tr(STR_WEATHER_HOURLY_HDR));
    lv_obj_set_pos(g_sh.weather_hourly_hdr, 20, 14);

    for (int i = 0; i < DP_WEATHER_MAX_HOURS; i++) {
        int32_t col_x = 18 + i * 60;
        lv_obj_t *ht = lv_label_create(g_sh.weather_hourly_card);
        lv_label_set_text(ht, (i == 0) ? dp_tr(STR_WEATHER_NOW_SLOT) : "—");
        lv_obj_set_style_text_font(ht, f->reg_12, 0);
        lv_obj_set_width(ht, 60);
        lv_obj_set_style_text_align(ht, LV_TEXT_ALIGN_CENTER, 0);
        lv_obj_set_pos(ht, col_x, 42);
        g_sh.weather_hr_time[i] = ht;

        lv_obj_t *hi = lv_image_create(g_sh.weather_hourly_card);
        lv_image_set_src(hi, &ic_wx_partly);
        lv_obj_set_pos(hi, col_x + 19, 68);
        g_sh.weather_hr_icon[i] = hi;

        lv_obj_t *hv = lv_label_create(g_sh.weather_hourly_card);
        lv_label_set_text(hv, "—°");
        lv_obj_set_style_text_font(hv, f->med_14, 0);
        lv_obj_set_width(hv, 60);
        lv_obj_set_style_text_align(hv, LV_TEXT_ALIGN_CENTER, 0);
        lv_obj_set_pos(hv, col_x, 100);
        g_sh.weather_hr_temp[i] = hv;
    }

    /* Card destra bassa: Prossimi 5 giorni con barra escursione e probabilita' pioggia */
    g_sh.weather_days = lv_obj_create(v);
    lv_obj_set_pos(g_sh.weather_days, 322, 164);
    lv_obj_set_size(g_sh.weather_days, 460, 234);

    g_sh.weather_days_hdr = lv_label_create(g_sh.weather_days);
    lv_label_set_text(g_sh.weather_days_hdr, dp_tr(STR_WEATHER_5DAYS_HDR));
    lv_obj_set_pos(g_sh.weather_days_hdr, 20, 14);

    for (int i = 0; i < DP_WEATHER_MAX_DAYS; i++) {
        int32_t ry = 46 + i * 36;
        g_sh.weather_day_lbls[i] = lv_label_create(g_sh.weather_days);
        lv_label_set_text(g_sh.weather_day_lbls[i], "—");
        lv_obj_set_style_text_font(g_sh.weather_day_lbls[i], f->med_14, 0);
        lv_obj_set_width(g_sh.weather_day_lbls[i], 44);
        lv_obj_set_pos(g_sh.weather_day_lbls[i], 20, ry);

        g_sh.weather_day_icons[i] = lv_image_create(g_sh.weather_days);
        lv_image_set_src(g_sh.weather_day_icons[i], &ic_wx_partly);
        lv_obj_set_pos(g_sh.weather_day_icons[i], 72, ry - 2);

        g_sh.weather_day_los[i] = lv_label_create(g_sh.weather_days);
        lv_label_set_text(g_sh.weather_day_los[i], "—°");
        lv_obj_set_style_text_font(g_sh.weather_day_los[i], f->reg_13, 0);
        lv_obj_set_width(g_sh.weather_day_los[i], 38);
        lv_obj_set_style_text_align(g_sh.weather_day_los[i], LV_TEXT_ALIGN_RIGHT, 0);
        lv_obj_set_pos(g_sh.weather_day_los[i], 106, ry);

        lv_obj_t *bg = lv_obj_create(g_sh.weather_days);
        lv_obj_remove_style_all(bg);
        lv_obj_set_pos(bg, 156, ry + 7);
        lv_obj_set_size(bg, 174, 6);
        lv_obj_set_style_radius(bg, LV_RADIUS_CIRCLE, 0);
        g_sh.weather_day_bar_bg[i] = bg;

        lv_obj_t *fg = lv_obj_create(bg);
        lv_obj_remove_style_all(fg);
        lv_obj_set_pos(fg, 0, 0);
        lv_obj_set_size(fg, 60, 6);
        lv_obj_set_style_radius(fg, LV_RADIUS_CIRCLE, 0);
        lv_obj_set_style_bg_opa(fg, LV_OPA_COVER, 0);
        g_sh.weather_day_bar_fg[i] = fg;

        g_sh.weather_day_his[i] = lv_label_create(g_sh.weather_days);
        lv_label_set_text(g_sh.weather_day_his[i], "—°");
        lv_obj_set_style_text_font(g_sh.weather_day_his[i], f->med_14, 0);
        lv_obj_set_width(g_sh.weather_day_his[i], 42);
        lv_obj_set_pos(g_sh.weather_day_his[i], 342, ry);

        g_sh.weather_day_pops[i] = lv_label_create(g_sh.weather_days);
        lv_label_set_text(g_sh.weather_day_pops[i], "");
        lv_obj_set_style_text_font(g_sh.weather_day_pops[i], f->reg_12, 0);
        lv_obj_set_width(g_sh.weather_day_pops[i], 48);
        lv_obj_set_style_text_align(g_sh.weather_day_pops[i], LV_TEXT_ALIGN_RIGHT, 0);
        lv_obj_set_pos(g_sh.weather_day_pops[i], 392, ry + 1);
    }
}

static void build_shortcuts_view(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *v = lv_obj_create(parent);
    lv_obj_remove_style_all(v);
    lv_obj_set_size(v, DP_SCREEN_W, 408);
    lv_obj_remove_flag(v, LV_OBJ_FLAG_SCROLLABLE);
    g_sh.views[DP_SCREEN_SHORTCUTS] = v;

    g_sh.sc_hdr = lv_label_create(v);
    lv_label_set_text(g_sh.sc_hdr, "Shortcuts");
    lv_obj_set_style_text_font(g_sh.sc_hdr, f->num_24, 0);
    lv_obj_set_pos(g_sh.sc_hdr, 22, 18);

    g_sh.sc_btn_web = lv_obj_create(v);
    lv_obj_set_pos(g_sh.sc_btn_web, 672, 14);
    lv_obj_set_size(g_sh.sc_btn_web, 110, 40);
    lv_obj_add_flag(g_sh.sc_btn_web, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_sh.sc_btn_web, on_open_web_config_cb, LV_EVENT_CLICKED, NULL);
    g_sh.sc_lbl_web = lv_label_create(g_sh.sc_btn_web);
    lv_label_set_text(g_sh.sc_lbl_web, dp_tr(STR_SHORTCUTS_EDIT));
    lv_obj_set_style_text_font(g_sh.sc_lbl_web, f->med_14, 0);
    lv_obj_center(g_sh.sc_lbl_web);

    static const char *const def_titles[DP_SHORTCUT_MAX] = {
        "Discord", "Reddit", "YouTube Music", "YouTube",
        "GitHub", "Muto Audio", "Screenshot", "Blocca PC"
    };
    static const char *const def_subs[DP_SHORTCUT_MAX] = {
        "Chrome", "Chrome", "Chrome", "Chrome",
        "Chrome", "Sistema", "Win + Shift + S", "Win + L"
    };
    static const char *const def_icons[DP_SHORTCUT_MAX] = {
        "chat", "globe", "music", "video",
        "code", "vol", "crop", "lock"
    };

    for (int i = 0; i < DP_SHORTCUT_MAX; i++) {
        int col = i % 4;
        int row = i / 4;
        int32_t tx = 18 + col * (182 + 12);
        int32_t ty = 66 + row * (158 + 14);

        snprintf(g_sh.sc_ids[i], sizeof(g_sh.sc_ids[i]), "sc_%d", i + 1);
        snprintf(g_sh.sc_icon_names[i], sizeof(g_sh.sc_icon_names[i]), "%s", def_icons[i]);

        lv_obj_t *tile = lv_obj_create(v);
        lv_obj_set_pos(tile, tx, ty);
        lv_obj_set_size(tile, 182, 158);
        lv_obj_add_flag(tile, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_add_event_cb(tile, on_shortcut_tile_clicked, LV_EVENT_CLICKED, (void *)(intptr_t)i);
        g_sh.sc_tiles[i] = tile;

        lv_obj_t *badge = lv_obj_create(tile);
        lv_obj_remove_style_all(badge);
        lv_obj_set_pos(badge, 18, 18);
        lv_obj_set_size(badge, 42, 42);
        lv_obj_set_style_radius(badge, 13, 0);
        lv_obj_remove_flag(badge, LV_OBJ_FLAG_CLICKABLE);
        g_sh.sc_badges[i] = badge;

        lv_obj_t *ic = lv_image_create(badge);
        lv_image_set_src(ic, shortcut_icon_for(def_icons[i], false));
        lv_obj_center(ic);
        g_sh.sc_icons[i] = ic;

        lv_obj_t *t = lv_label_create(tile);
        lv_label_set_text(t, def_titles[i]);
        lv_obj_set_style_text_font(t, f->med_14, 0);
        lv_label_set_long_mode(t, LV_LABEL_LONG_DOT);
        lv_obj_set_width(t, 146);
        lv_obj_set_pos(t, 18, 96);
        g_sh.sc_titles[i] = t;

        lv_obj_t *s = lv_label_create(tile);
        lv_label_set_text(s, def_subs[i]);
        lv_obj_set_style_text_font(s, f->reg_12, 0);
        lv_label_set_long_mode(s, LV_LABEL_LONG_DOT);
        lv_obj_set_width(s, 146);
        lv_obj_set_pos(s, 18, 120);
        g_sh.sc_subs[i] = s;
    }
}

static void layout_audio_cards(int visible_cnt)
{
    if (visible_cnt < 1) visible_cnt = 1;
    if (visible_cnt > DP_AUDIO_MAX_CH) visible_cnt = DP_AUDIO_MAX_CH;
    g_sh.audio_visible_cnt = visible_cnt;

    const int32_t gap = 12;
    const int32_t avail_w = 764;
    int32_t cw = (visible_cnt <= 4) ? 182 : (avail_w - (visible_cnt - 1) * gap) / visible_cnt;
    int32_t total_w = visible_cnt * cw + (visible_cnt - 1) * gap;
    int32_t start_x = 18 + (avail_w - total_w) / 2;

    for (int i = 0; i < DP_AUDIO_MAX_CH; i++) {
        if (i < visible_cnt) {
            lv_obj_remove_flag(g_sh.audio_cards[i], LV_OBJ_FLAG_HIDDEN);
            lv_obj_set_pos(g_sh.audio_cards[i], start_x + i * (cw + gap), 60);
            lv_obj_set_size(g_sh.audio_cards[i], cw, 338);

            lv_obj_set_pos(g_sh.audio_badges[i], (cw - 28) / 2, 16);
            lv_obj_set_width(g_sh.audio_names[i], cw - 16);
            lv_obj_set_pos(g_sh.audio_names[i], 8, 50);

            int32_t fw = (cw >= 140) ? 58 : 48;
            lv_obj_set_size(g_sh.audio_sliders[i], fw, 174);
            lv_obj_set_pos(g_sh.audio_sliders[i], (cw - fw) / 2, 84);

            lv_obj_set_width(g_sh.audio_vals[i], fw);
            lv_obj_set_pos(g_sh.audio_vals[i], (cw - fw) / 2, 228);

            lv_obj_set_pos(g_sh.audio_mutes[i], (cw - 44) / 2, 276);
        } else {
            lv_obj_add_flag(g_sh.audio_cards[i], LV_OBJ_FLAG_HIDDEN);
        }
    }
}

static void build_audio_view(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *v = lv_obj_create(parent);
    lv_obj_remove_style_all(v);
    lv_obj_set_size(v, DP_SCREEN_W, 408);
    lv_obj_remove_flag(v, LV_OBJ_FLAG_SCROLLABLE);
    g_sh.views[DP_SCREEN_AUDIO] = v;

    g_sh.audio_hdr = lv_label_create(v);
    lv_label_set_text(g_sh.audio_hdr, dp_tr(STR_AUDIO_DECK_HDR));
    lv_obj_set_style_text_font(g_sh.audio_hdr, f->num_24, 0);
    lv_obj_set_pos(g_sh.audio_hdr, 22, 18);

    for (int i = 0; i < DP_AUDIO_MAX_CH; i++) {
        lv_obj_t *card = lv_obj_create(v);
        g_sh.audio_cards[i] = card;

        lv_obj_t *bg = lv_obj_create(card);
        lv_obj_remove_style_all(bg);
        lv_obj_set_size(bg, 28, 28);
        lv_obj_set_style_radius(bg, 9, 0);
        lv_obj_remove_flag(bg, LV_OBJ_FLAG_CLICKABLE);
        g_sh.audio_badges[i] = bg;

        lv_obj_t *bl = lv_label_create(bg);
        lv_label_set_text(bl, (i == 0) ? "M" : "A");
        lv_obj_set_style_text_font(bl, f->med_14, 0);
        lv_obj_center(bl);
        g_sh.audio_badge_lbls[i] = bl;

        lv_obj_t *nm = lv_label_create(card);
        lv_label_set_text(nm, (i == 0) ? "Master" : "");
        lv_obj_set_style_text_font(nm, f->med_14, 0);
        lv_label_set_long_mode(nm, LV_LABEL_LONG_DOT);
        lv_obj_set_style_text_align(nm, LV_TEXT_ALIGN_CENTER, 0);
        g_sh.audio_names[i] = nm;

        lv_obj_t *sl = lv_slider_create(card);
        lv_slider_set_range(sl, 0, 100);
        lv_slider_set_value(sl, (i == 0) ? 100 : 0, LV_ANIM_OFF);
        lv_obj_remove_flag(sl, LV_OBJ_FLAG_GESTURE_BUBBLE);
        lv_obj_add_event_cb(sl, on_audio_slider_event, LV_EVENT_VALUE_CHANGED, (void *)(intptr_t)i);
        lv_obj_add_event_cb(sl, on_audio_slider_event, LV_EVENT_RELEASED, (void *)(intptr_t)i);
        g_sh.audio_sliders[i] = sl;

        lv_obj_t *vl = lv_label_create(card);
        lv_label_set_text(vl, (i == 0) ? "100%" : "");
        lv_obj_set_style_text_font(vl, f->reg_12, 0);
        lv_obj_set_style_text_align(vl, LV_TEXT_ALIGN_CENTER, 0);
        lv_obj_remove_flag(vl, LV_OBJ_FLAG_CLICKABLE);
        g_sh.audio_vals[i] = vl;

        lv_obj_t *mb = lv_obj_create(card);
        lv_obj_remove_style_all(mb);
        lv_obj_set_size(mb, 44, 44);
        lv_obj_set_style_radius(mb, LV_RADIUS_CIRCLE, 0);
        lv_obj_add_flag(mb, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_add_event_cb(mb, on_audio_mute_clicked, LV_EVENT_CLICKED, (void *)(intptr_t)i);
        g_sh.audio_mutes[i] = mb;

        lv_obj_t *mi = lv_image_create(mb);
        lv_image_set_src(mi, &ic_vol_high);
        lv_obj_center(mi);
        g_sh.audio_mute_imgs[i] = mi;

        g_sh.audio_active[i] = (i == 0);
        if (i == 0) {
            snprintf(g_sh.audio_ids[0], sizeof(g_sh.audio_ids[0]), "master");
        }
    }
    layout_audio_cards(1);
}

static void build_ambient_view(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *v = lv_obj_create(parent);
    lv_obj_remove_style_all(v);
    lv_obj_set_size(v, DP_SCREEN_W, DP_SCREEN_H);
    lv_obj_remove_flag(v, LV_OBJ_FLAG_SCROLLABLE);
    /* Tocco ovunque sullo schermo Ambient per risvegliare il pannello */
    lv_obj_add_flag(v, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(v, on_amb_back_clicked, LV_EVENT_CLICKED, NULL);
    g_sh.views[DP_SCREEN_AMBIENT] = v;

    g_sh.amb_time = lv_label_create(v);
    lv_label_set_text(g_sh.amb_time, "12:08");
    lv_obj_set_style_text_font(g_sh.amb_time, f->clock_168, 0);
    lv_obj_set_style_text_letter_space(g_sh.amb_time, -4, 0);
    lv_obj_set_pos(g_sh.amb_time, 52, 112);

    g_sh.amb_date = lv_label_create(v);
    lv_label_set_text(g_sh.amb_date, "—");
    lv_obj_set_style_text_font(g_sh.amb_date, f->num_18, 0);
    lv_obj_set_pos(g_sh.amb_date, 58, 304);

    g_sh.amb_div = lv_obj_create(v);
    lv_obj_remove_style_all(g_sh.amb_div);
    lv_obj_set_pos(g_sh.amb_div, 526, 126);
    lv_obj_set_size(g_sh.amb_div, 1, 224);

    g_sh.amb_wx_hdr = lv_label_create(v);
    lv_label_set_text(g_sh.amb_wx_hdr, dp_tr(STR_AMBIENT_WEATHER));
    lv_obj_set_pos(g_sh.amb_wx_hdr, 554, 132);

    g_sh.amb_wx_icon = lv_image_create(v);
    lv_image_set_src(g_sh.amb_wx_icon, &ic_wx_moon);
    lv_obj_set_pos(g_sh.amb_wx_icon, 554, 158);

    g_sh.amb_wx_temp = lv_label_create(v);
    lv_label_set_text(g_sh.amb_wx_temp, "—°");
    lv_obj_set_style_text_font(g_sh.amb_wx_temp, f->num_24, 0);
    lv_obj_set_pos(g_sh.amb_wx_temp, 584, 152);

    g_sh.amb_wx_sub = lv_label_create(v);
    lv_label_set_text(g_sh.amb_wx_sub, "—");
    lv_obj_set_style_text_font(g_sh.amb_wx_sub, f->reg_12, 0);
    lv_obj_set_width(g_sh.amb_wx_sub, 200);
    lv_label_set_long_mode(g_sh.amb_wx_sub, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.amb_wx_sub, 554, 184);

    g_sh.amb_med_hdr = lv_label_create(v);
    lv_label_set_text(g_sh.amb_med_hdr, dp_tr(STR_AMBIENT_PLAYING));
    lv_obj_set_pos(g_sh.amb_med_hdr, 554, 224);

    g_sh.amb_med_title = lv_label_create(v);
    lv_label_set_text(g_sh.amb_med_title, "—");
    lv_obj_set_style_text_font(g_sh.amb_med_title, f->med_14, 0);
    lv_obj_set_width(g_sh.amb_med_title, 206);
    lv_label_set_long_mode(g_sh.amb_med_title, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.amb_med_title, 554, 244);

    g_sh.amb_med_artist = lv_label_create(v);
    lv_label_set_text(g_sh.amb_med_artist, "");
    lv_obj_set_style_text_font(g_sh.amb_med_artist, f->reg_12, 0);
    lv_obj_set_width(g_sh.amb_med_artist, 206);
    lv_label_set_long_mode(g_sh.amb_med_artist, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.amb_med_artist, 554, 266);

    g_sh.amb_pc_hdr = lv_label_create(v);
    lv_label_set_text(g_sh.amb_pc_hdr, dp_tr(STR_AMBIENT_PC));
    lv_obj_set_pos(g_sh.amb_pc_hdr, 554, 304);

    g_sh.amb_pc_val = lv_label_create(v);
    lv_label_set_text(g_sh.amb_pc_val, "—");
    lv_obj_set_style_text_font(g_sh.amb_pc_val, f->reg_13, 0);
    lv_obj_set_width(g_sh.amb_pc_val, 210);
    lv_obj_set_pos(g_sh.amb_pc_val, 554, 324);

    g_sh.amb_back_btn = lv_obj_create(v);
    lv_obj_set_size(g_sh.amb_back_btn, 168, 40);
    lv_obj_align(g_sh.amb_back_btn, LV_ALIGN_BOTTOM_MID, 0, -18);
    lv_obj_add_flag(g_sh.amb_back_btn, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_sh.amb_back_btn, on_amb_back_clicked, LV_EVENT_CLICKED, NULL);

    g_sh.amb_back_lbl = lv_label_create(g_sh.amb_back_btn);
    lv_label_set_text(g_sh.amb_back_lbl, dp_tr(STR_BACK_TO_HOME));
    lv_obj_set_style_text_font(g_sh.amb_back_lbl, f->reg_12, 0);
    lv_obj_center(g_sh.amb_back_lbl);
}

static void build_settings_view(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    const dp_settings_t *cfg = dp_settings_get();

    lv_obj_t *v = lv_obj_create(parent);
    lv_obj_remove_style_all(v);
    lv_obj_set_size(v, DP_SCREEN_W, 408);
    lv_obj_remove_flag(v, LV_OBJ_FLAG_SCROLLABLE);
    g_sh.views[DP_SCREEN_SETTINGS] = v;

    /* Card sinistra: Aspetto e Schermo */
    lv_obj_t *lc = lv_obj_create(v);
    lv_obj_set_pos(lc, 18, 16);
    lv_obj_set_size(lc, 376, 382);
    g_sh.set_left_card = lc;

    g_sh.set_lbl_app_hdr = lv_label_create(lc);
    lv_label_set_text(g_sh.set_lbl_app_hdr, dp_tr(STR_SET_APPEARANCE_HDR));
    lv_obj_set_pos(g_sh.set_lbl_app_hdr, 20, 16);

    g_sh.set_lbl_theme = lv_label_create(lc);
    lv_label_set_text(g_sh.set_lbl_theme, dp_tr(STR_SET_THEME));
    lv_obj_set_style_text_font(g_sh.set_lbl_theme, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_theme, 20, 50);

    g_sh.set_btn_theme[0] = make_pill_option(lc, 138, 42, 70, 36, dp_tr(STR_SET_LIGHT),
                                             on_set_theme_cb, 0, &g_sh.set_lbl_theme_opt[0]);
    g_sh.set_btn_theme[1] = make_pill_option(lc, 212, 42, 70, 36, dp_tr(STR_SET_DARK),
                                             on_set_theme_cb, 1, &g_sh.set_lbl_theme_opt[1]);
    g_sh.set_btn_theme[2] = make_pill_option(lc, 286, 42, 70, 36, dp_tr(STR_SET_AUTO),
                                             on_set_theme_cb, 2, &g_sh.set_lbl_theme_opt[2]);

    g_sh.set_lbl_lang = lv_label_create(lc);
    lv_label_set_text(g_sh.set_lbl_lang, dp_tr(STR_SET_LANG));
    lv_obj_set_style_text_font(g_sh.set_lbl_lang, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_lang, 20, 96);

    g_sh.set_btn_lang[0] = make_pill_option(lc, 184, 88, 84, 36, "Italiano",
                                            on_set_lang_cb, 0, &g_sh.set_lbl_lang_opt[0]);
    g_sh.set_btn_lang[1] = make_pill_option(lc, 274, 88, 82, 36, "English",
                                            on_set_lang_cb, 1, &g_sh.set_lbl_lang_opt[1]);

    g_sh.set_lbl_accent = lv_label_create(lc);
    lv_label_set_text(g_sh.set_lbl_accent, dp_tr(STR_SET_ACCENT));
    lv_obj_set_style_text_font(g_sh.set_lbl_accent, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_accent, 20, 140);

    g_sh.set_lbl_accent_val = lv_label_create(lc);
    lv_label_set_text(g_sh.set_lbl_accent_val, dp_accent_name(cfg->accent));
    lv_obj_set_style_text_font(g_sh.set_lbl_accent_val, f->reg_12, 0);
    lv_obj_set_width(g_sh.set_lbl_accent_val, 140);
    lv_obj_set_style_text_align(g_sh.set_lbl_accent_val, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.set_lbl_accent_val, 216, 141);

    for (int i = 0; i < DP_ACCENT_COUNT; i++) {
        lv_obj_t *hit = lv_obj_create(lc);
        lv_obj_remove_style_all(hit);
        lv_obj_set_pos(hit, 18 + i * 57, 164);
        lv_obj_set_size(hit, 48, 48);
        lv_obj_add_flag(hit, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_add_event_cb(hit, on_set_accent_cb, LV_EVENT_CLICKED, (void *)(intptr_t)i);
        g_sh.set_swatch_hit[i] = hit;

        lv_obj_t *c = lv_obj_create(hit);
        lv_obj_remove_style_all(c);
        lv_obj_set_size(c, 34, 34);
        lv_obj_set_style_radius(c, LV_RADIUS_CIRCLE, 0);
        lv_obj_set_style_bg_opa(c, LV_OPA_COVER, 0);
        lv_obj_remove_flag(c, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_center(c);
        g_sh.set_swatch_circle[i] = c;
    }

    g_sh.set_lbl_bright = lv_label_create(lc);
    lv_label_set_text(g_sh.set_lbl_bright, dp_tr(STR_SET_BRIGHTNESS));
    lv_obj_set_style_text_font(g_sh.set_lbl_bright, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_bright, 20, 224);

    g_sh.set_lbl_bright_val = lv_label_create(lc);
    char bbuf[16];
    snprintf(bbuf, sizeof(bbuf), "%d%%", cfg->brightness);
    lv_label_set_text(g_sh.set_lbl_bright_val, bbuf);
    lv_obj_set_style_text_font(g_sh.set_lbl_bright_val, f->reg_12, 0);
    lv_obj_set_width(g_sh.set_lbl_bright_val, 60);
    lv_obj_set_style_text_align(g_sh.set_lbl_bright_val, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.set_lbl_bright_val, 296, 225);

    g_sh.set_slider_bright = lv_slider_create(lc);
    lv_obj_set_pos(g_sh.set_slider_bright, 22, 254);
    lv_obj_set_size(g_sh.set_slider_bright, 332, 8);
    lv_slider_set_range(g_sh.set_slider_bright, 20, 100);
    lv_slider_set_value(g_sh.set_slider_bright, cfg->brightness, LV_ANIM_OFF);
    lv_obj_remove_flag(g_sh.set_slider_bright, LV_OBJ_FLAG_GESTURE_BUBBLE);
    lv_obj_add_event_cb(g_sh.set_slider_bright, on_set_bright_cb, LV_EVENT_VALUE_CHANGED, NULL);
    lv_obj_add_event_cb(g_sh.set_slider_bright, on_set_bright_cb, LV_EVENT_RELEASED, NULL);

    g_sh.set_lbl_amb = lv_label_create(lc);
    lv_label_set_text(g_sh.set_lbl_amb, dp_tr(STR_SET_AUTO_AMBIENT));
    lv_obj_set_style_text_font(g_sh.set_lbl_amb, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_amb, 20, 286);

    g_sh.set_btn_amb[0] = make_pill_option(lc, 20,  316, 78, 38, dp_tr(STR_SET_AMB_NEVER), on_set_amb_cb, 0, &g_sh.set_lbl_amb_opt[0]);
    g_sh.set_btn_amb[1] = make_pill_option(lc, 105, 316, 78, 38, "5 min",                  on_set_amb_cb, 1, &g_sh.set_lbl_amb_opt[1]);
    g_sh.set_btn_amb[2] = make_pill_option(lc, 190, 316, 78, 38, "15 min",                 on_set_amb_cb, 2, &g_sh.set_lbl_amb_opt[2]);
    g_sh.set_btn_amb[3] = make_pill_option(lc, 275, 316, 81, 38, dp_tr(STR_SET_AMB_NOPC),  on_set_amb_cb, 3, &g_sh.set_lbl_amb_opt[3]);

    /* Card destra: Sensori, Meteo (gestito da PC Web :8765) & Board */
    lv_obj_t *rc = lv_obj_create(v);
    lv_obj_set_pos(rc, 406, 16);
    lv_obj_set_size(rc, 376, 382);
    g_sh.set_right_card = rc;

    g_sh.set_lbl_sys_hdr = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_sys_hdr, dp_tr(STR_SET_SYSTEM_HDR));
    lv_obj_set_pos(g_sh.set_lbl_sys_hdr, 20, 16);

    g_sh.set_lbl_city = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_city, dp_tr(STR_SET_CITY));
    lv_obj_set_style_text_font(g_sh.set_lbl_city, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_city, 20, 44);

    g_sh.set_lbl_city_val = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_city_val, dp_settings_city_name(cfg->city_idx));
    lv_obj_set_style_text_font(g_sh.set_lbl_city_val, f->med_14, 0);
    lv_label_set_long_mode(g_sh.set_lbl_city_val, LV_LABEL_LONG_DOT);
    lv_obj_set_width(g_sh.set_lbl_city_val, 128);
    lv_obj_set_style_text_align(g_sh.set_lbl_city_val, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.set_lbl_city_val, 132, 44);

    g_sh.set_btn_city_web = make_pill_option(rc, 270, 36, 86, 34, dp_tr(STR_OPEN_PC_CFG),
                                             on_open_web_config_cb, 0, &g_sh.set_lbl_city_web);

    g_sh.set_lbl_warn = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_warn, dp_tr(STR_SET_WARN_TEMP));
    lv_obj_set_style_text_font(g_sh.set_lbl_warn, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_warn, 20, 88);

    g_sh.set_btn_warn[0] = make_pill_option(rc, 166, 81, 58, 34, "75°C", on_set_warn_cb, 75, &g_sh.set_lbl_warn_opt[0]);
    g_sh.set_btn_warn[1] = make_pill_option(rc, 231, 81, 58, 34, "80°C", on_set_warn_cb, 80, &g_sh.set_lbl_warn_opt[1]);
    g_sh.set_btn_warn[2] = make_pill_option(rc, 296, 81, 60, 34, "85°C", on_set_warn_cb, 85, &g_sh.set_lbl_warn_opt[2]);

    g_sh.set_lbl_intv = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_intv, dp_tr(STR_SET_INTERVAL));
    lv_obj_set_style_text_font(g_sh.set_lbl_intv, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_intv, 20, 132);

    g_sh.set_btn_intv[0] = make_pill_option(rc, 166, 125, 58, 34, "0.5s", on_set_intv_cb, 0, &g_sh.set_lbl_intv_opt[0]);
    g_sh.set_btn_intv[1] = make_pill_option(rc, 231, 125, 58, 34, "1.0s", on_set_intv_cb, 1, &g_sh.set_lbl_intv_opt[1]);
    g_sh.set_btn_intv[2] = make_pill_option(rc, 296, 125, 60, 34, "2.0s", on_set_intv_cb, 2, &g_sh.set_lbl_intv_opt[2]);

    g_sh.set_lbl_pawnio = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_pawnio, dp_tr(STR_SET_PAWNIO));
    lv_obj_set_style_text_font(g_sh.set_lbl_pawnio, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_pawnio, 20, 170);

    g_sh.set_lbl_pawnio_sub = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_pawnio_sub, dp_tr(STR_SET_PAWNIO_NOTE));
    lv_obj_set_style_text_font(g_sh.set_lbl_pawnio_sub, f->reg_12, 0);
    lv_obj_set_pos(g_sh.set_lbl_pawnio_sub, 20, 189);

    g_sh.set_btn_pawnio = make_pill_option(rc, 274, 169, 82, 34, "OFF", on_set_pawnio_cb, 0, &g_sh.set_lbl_pawnio_val);

    g_sh.set_lbl_user1 = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_user1, dp_tr(STR_SET_USER1));
    lv_obj_set_style_text_font(g_sh.set_lbl_user1, f->reg_13, 0);
    lv_obj_set_pos(g_sh.set_lbl_user1, 20, 220);

    g_sh.set_btn_user1[0] = make_pill_option(rc, 198, 213, 76, 32, dp_tr(STR_SET_USER1_MASTER),
                                             on_set_user1_cb, 0, &g_sh.set_lbl_user1_opt[0]);
    g_sh.set_btn_user1[1] = make_pill_option(rc, 280, 213, 76, 32, dp_tr(STR_SET_USER1_MIC),
                                             on_set_user1_cb, 1, &g_sh.set_lbl_user1_opt[1]);

    g_sh.set_sys_divider = lv_obj_create(rc);
    lv_obj_remove_style_all(g_sh.set_sys_divider);
    lv_obj_set_pos(g_sh.set_sys_divider, 20, 256);
    lv_obj_set_size(g_sh.set_sys_divider, 336, 1);

    g_sh.set_lbl_diag_hdr = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_diag_hdr, "STATO BOARD · MP157");
    lv_obj_set_pos(g_sh.set_lbl_diag_hdr, 20, 272);

    g_sh.set_btn_flip = make_pill_option(rc, 258, 263, 98, 30, dp_tr(STR_SET_FLIP_180),
                                         on_set_flip_cb, 0, &g_sh.set_lbl_flip);

    g_sh.set_lbl_diag1 = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_diag1, "—");
    lv_obj_set_style_text_font(g_sh.set_lbl_diag1, f->reg_12, 0);
    lv_obj_set_pos(g_sh.set_lbl_diag1, 20, 298);

    g_sh.set_lbl_diag2 = lv_label_create(rc);
    lv_label_set_text(g_sh.set_lbl_diag2, "—");
    lv_obj_set_style_text_font(g_sh.set_lbl_diag2, f->reg_12, 0);
    lv_obj_set_style_text_line_space(g_sh.set_lbl_diag2, 6, 0);
    lv_obj_set_pos(g_sh.set_lbl_diag2, 20, 322);
}

static void build_detail_view(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();

    lv_obj_t *v = lv_obj_create(parent);
    lv_obj_remove_style_all(v);
    lv_obj_set_size(v, DP_SCREEN_W, 408);
    lv_obj_remove_flag(v, LV_OBJ_FLAG_SCROLLABLE);
    g_sh.views[DP_SCREEN_DETAIL] = v;

    /* Card sinistra: Grafico storico 60s + statistiche Min/Media/Picco */
    lv_obj_t *lc = lv_obj_create(v);
    lv_obj_set_pos(lc, 18, 16);
    lv_obj_set_size(lc, 452, 382);
    g_sh.det_left_card = lc;

    g_sh.det_hdr = lv_label_create(lc);
    lv_label_set_text(g_sh.det_hdr, dp_tr(STR_DETAIL_CPU_HDR));
    lv_obj_set_pos(g_sh.det_hdr, 22, 18);

    g_sh.det_back_btn = make_pill_option(lc, 340, 12, 92, 32, dp_tr(STR_BACK_SHORT),
                                         on_det_back_clicked, 0, &g_sh.det_back_lbl);

    g_sh.det_big_val = lv_label_create(lc);
    lv_label_set_text(g_sh.det_big_val, "0%");
    lv_obj_set_style_text_font(g_sh.det_big_val, f->num_32, 0);
    lv_obj_set_style_text_letter_space(g_sh.det_big_val, -1, 0);
    lv_obj_set_pos(g_sh.det_big_val, 22, 44);

    g_sh.det_big_temp = lv_label_create(lc);
    lv_label_set_text(g_sh.det_big_temp, "— °C");
    lv_obj_set_style_text_font(g_sh.det_big_temp, f->num_24, 0);
    lv_obj_set_pos(g_sh.det_big_temp, 126, 51);

    g_sh.det_sub_stats = lv_label_create(lc);
    lv_label_set_text(g_sh.det_sub_stats, "—");
    lv_obj_set_style_text_font(g_sh.det_sub_stats, f->reg_12, 0);
    lv_label_set_long_mode(g_sh.det_sub_stats, LV_LABEL_LONG_DOT);
    lv_obj_set_width(g_sh.det_sub_stats, 408);
    lv_obj_set_pos(g_sh.det_sub_stats, 22, 88);

    g_sh.det_chart = lv_chart_create(lc);
    lv_obj_set_pos(g_sh.det_chart, 22, 118);
    lv_obj_set_size(g_sh.det_chart, 408, 218);
    lv_chart_set_type(g_sh.det_chart, LV_CHART_TYPE_LINE);
    lv_chart_set_point_count(g_sh.det_chart, DP_HIST_LEN);
    lv_chart_set_range(g_sh.det_chart, LV_CHART_AXIS_PRIMARY_Y, 0, 100);
    lv_chart_set_div_line_count(g_sh.det_chart, 5, 0);
    lv_obj_remove_flag(g_sh.det_chart, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_set_style_pad_all(g_sh.det_chart, 8, LV_PART_MAIN);
    lv_obj_set_style_radius(g_sh.det_chart, 14, LV_PART_MAIN);
    lv_obj_set_style_size(g_sh.det_chart, 0, 0, LV_PART_ITEMS);
    lv_obj_set_style_line_width(g_sh.det_chart, 2, LV_PART_ITEMS);

    g_sh.det_ser_load = lv_chart_add_series(g_sh.det_chart, lv_color_make(0x0A, 0x6C, 0xF0), LV_CHART_AXIS_PRIMARY_Y);
    g_sh.det_ser_temp = lv_chart_add_series(g_sh.det_chart, lv_color_make(0xA8, 0x4A, 0x08), LV_CHART_AXIS_PRIMARY_Y);
    lv_chart_set_all_value(g_sh.det_chart, g_sh.det_ser_load, LV_CHART_POINT_NONE);
    lv_chart_set_all_value(g_sh.det_chart, g_sh.det_ser_temp, LV_CHART_POINT_NONE);

    g_sh.det_lbl_t60 = lv_label_create(lc);
    lv_label_set_text(g_sh.det_lbl_t60, "-60s");
    lv_obj_set_style_text_font(g_sh.det_lbl_t60, f->reg_12, 0);
    lv_obj_set_pos(g_sh.det_lbl_t60, 22, 346);

    lv_obj_t *leg_row = lv_obj_create(lc);
    lv_obj_remove_style_all(leg_row);
    lv_obj_set_size(leg_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(leg_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(leg_row, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(leg_row, 6, 0);
    lv_obj_align(leg_row, LV_ALIGN_TOP_MID, 0, 346);

    g_sh.det_leg_dot1 = lv_obj_create(leg_row);
    lv_obj_remove_style_all(g_sh.det_leg_dot1);
    lv_obj_set_size(g_sh.det_leg_dot1, 8, 8);
    lv_obj_set_style_radius(g_sh.det_leg_dot1, LV_RADIUS_CIRCLE, 0);
    lv_obj_set_style_bg_opa(g_sh.det_leg_dot1, LV_OPA_COVER, 0);

    g_sh.det_leg_lbl1 = lv_label_create(leg_row);
    lv_label_set_text(g_sh.det_leg_lbl1, dp_tr(STR_DETAIL_LOAD_LEG));
    lv_obj_set_style_text_font(g_sh.det_leg_lbl1, f->reg_12, 0);
    lv_obj_set_style_pad_right(g_sh.det_leg_lbl1, 10, 0);

    g_sh.det_leg_dot2 = lv_obj_create(leg_row);
    lv_obj_remove_style_all(g_sh.det_leg_dot2);
    lv_obj_set_size(g_sh.det_leg_dot2, 8, 8);
    lv_obj_set_style_radius(g_sh.det_leg_dot2, LV_RADIUS_CIRCLE, 0);
    lv_obj_set_style_bg_opa(g_sh.det_leg_dot2, LV_OPA_COVER, 0);

    g_sh.det_leg_lbl2 = lv_label_create(leg_row);
    lv_label_set_text(g_sh.det_leg_lbl2, dp_tr(STR_DETAIL_TEMP_LEG));
    lv_obj_set_style_text_font(g_sh.det_leg_lbl2, f->reg_12, 0);

    g_sh.det_lbl_t0 = lv_label_create(lc);
    lv_label_set_text(g_sh.det_lbl_t0, "0s");
    lv_obj_set_style_text_font(g_sh.det_lbl_t0, f->reg_12, 0);
    lv_obj_set_width(g_sh.det_lbl_t0, 40);
    lv_obj_set_style_text_align(g_sh.det_lbl_t0, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.det_lbl_t0, 390, 346);

    /* Card destra: Parte superiore Thread CPU / Telemetria GPU + parte inferiore Processi Principali */
    lv_obj_t *rc = lv_obj_create(v);
    lv_obj_set_pos(rc, 482, 16);
    lv_obj_set_size(rc, 300, 382);
    g_sh.det_right_card = rc;

    g_sh.det_right_hdr = lv_label_create(rc);
    lv_label_set_text(g_sh.det_right_hdr, dp_tr(STR_DETAIL_THREADS_HDR));
    lv_obj_set_pos(g_sh.det_right_hdr, 20, 14);

    g_sh.det_cpu_box = lv_obj_create(rc);
    lv_obj_remove_style_all(g_sh.det_cpu_box);
    lv_obj_set_pos(g_sh.det_cpu_box, 20, 40);
    lv_obj_set_size(g_sh.det_cpu_box, 260, 158);

    for (int i = 0; i < DP_UI_MAX_THREADS; i++) {
        int col = i % 2;
        int row = i / 2;
        int32_t sx = col * 136;
        int32_t sy = row * 25;

        char tname[12];
        snprintf(tname, sizeof(tname), "T%02d", i + 1);
        g_sh.det_thr_names[i] = lv_label_create(g_sh.det_cpu_box);
        lv_label_set_text(g_sh.det_thr_names[i], tname);
        lv_obj_set_pos(g_sh.det_thr_names[i], sx, sy);

        g_sh.det_thr_vals[i] = lv_label_create(g_sh.det_cpu_box);
        lv_label_set_text(g_sh.det_thr_vals[i], "0%");
        lv_obj_set_style_text_font(g_sh.det_thr_vals[i], f->reg_12, 0);
        lv_obj_set_width(g_sh.det_thr_vals[i], 48);
        lv_obj_set_style_text_align(g_sh.det_thr_vals[i], LV_TEXT_ALIGN_RIGHT, 0);
        lv_obj_set_pos(g_sh.det_thr_vals[i], sx + 74, sy - 1);

        g_sh.det_thr_bars[i] = lv_bar_create(g_sh.det_cpu_box);
        lv_obj_set_pos(g_sh.det_thr_bars[i], sx, sy + 15);
        lv_obj_set_size(g_sh.det_thr_bars[i], 122, 5);
        lv_bar_set_range(g_sh.det_thr_bars[i], 0, 100);
        lv_bar_set_value(g_sh.det_thr_bars[i], 0, LV_ANIM_OFF);
        lv_obj_set_style_radius(g_sh.det_thr_bars[i], LV_RADIUS_CIRCLE, LV_PART_MAIN);
        lv_obj_set_style_radius(g_sh.det_thr_bars[i], LV_RADIUS_CIRCLE, LV_PART_INDICATOR);
    }

    g_sh.det_gpu_box = lv_obj_create(rc);
    lv_obj_remove_style_all(g_sh.det_gpu_box);
    lv_obj_set_pos(g_sh.det_gpu_box, 20, 42);
    lv_obj_set_size(g_sh.det_gpu_box, 260, 156);
    lv_obj_add_flag(g_sh.det_gpu_box, LV_OBJ_FLAG_HIDDEN);

    for (int i = 0; i < DP_GPU_TELEM_ROWS; i++) {
        int32_t ry = i * 38;
        g_sh.det_gpu_names[i] = lv_label_create(g_sh.det_gpu_box);
        lv_label_set_text(g_sh.det_gpu_names[i], "—");
        lv_obj_set_pos(g_sh.det_gpu_names[i], 0, ry);

        g_sh.det_gpu_vals[i] = lv_label_create(g_sh.det_gpu_box);
        lv_label_set_text(g_sh.det_gpu_vals[i], "—");
        lv_obj_set_style_text_font(g_sh.det_gpu_vals[i], f->reg_13, 0);
        lv_obj_set_width(g_sh.det_gpu_vals[i], 150);
        lv_obj_set_style_text_align(g_sh.det_gpu_vals[i], LV_TEXT_ALIGN_RIGHT, 0);
        lv_obj_set_pos(g_sh.det_gpu_vals[i], 110, ry - 1);

        g_sh.det_gpu_bars[i] = lv_bar_create(g_sh.det_gpu_box);
        lv_obj_set_pos(g_sh.det_gpu_bars[i], 0, ry + 19);
        lv_obj_set_size(g_sh.det_gpu_bars[i], 260, 6);
        lv_bar_set_range(g_sh.det_gpu_bars[i], 0, 1000);
        lv_bar_set_value(g_sh.det_gpu_bars[i], 0, LV_ANIM_OFF);
        lv_obj_set_style_radius(g_sh.det_gpu_bars[i], LV_RADIUS_CIRCLE, LV_PART_MAIN);
        lv_obj_set_style_radius(g_sh.det_gpu_bars[i], LV_RADIUS_CIRCLE, LV_PART_INDICATOR);
    }

    /* Parte inferiore destra: Top 5 Processi CPU / VRAM */
    g_sh.det_proc_div = lv_obj_create(rc);
    lv_obj_remove_style_all(g_sh.det_proc_div);
    lv_obj_set_pos(g_sh.det_proc_div, 20, 208);
    lv_obj_set_size(g_sh.det_proc_div, 260, 1);

    g_sh.det_proc_hdr = lv_label_create(rc);
    lv_label_set_text(g_sh.det_proc_hdr, dp_tr(STR_DETAIL_PROCS_HDR));
    lv_obj_set_pos(g_sh.det_proc_hdr, 20, 218);

    for (int i = 0; i < DP_PROC_MAX; i++) {
        int32_t py = 244 + i * 24;
        g_sh.det_proc_names[i] = lv_label_create(rc);
        lv_label_set_text(g_sh.det_proc_names[i], (i == 0) ? dp_tr(STR_DETAIL_PROCS_EMPTY) : "");
        lv_obj_set_style_text_font(g_sh.det_proc_names[i], f->reg_13, 0);
        lv_obj_set_width(g_sh.det_proc_names[i], 172);
        lv_label_set_long_mode(g_sh.det_proc_names[i], LV_LABEL_LONG_DOT);
        lv_obj_set_pos(g_sh.det_proc_names[i], 20, py);

        g_sh.det_proc_vals[i] = lv_label_create(rc);
        lv_label_set_text(g_sh.det_proc_vals[i], "");
        lv_obj_set_style_text_font(g_sh.det_proc_vals[i], f->med_14, 0);
        lv_obj_set_width(g_sh.det_proc_vals[i], 88);
        lv_obj_set_style_text_align(g_sh.det_proc_vals[i], LV_TEXT_ALIGN_RIGHT, 0);
        lv_obj_set_pos(g_sh.det_proc_vals[i], 192, py - 1);
    }
}

static void build_gaming_view(lv_obj_t *parent)
{
    const dp_fonts_t *f = dp_theme_fonts();
    lv_obj_t *v = lv_obj_create(parent);
    lv_obj_remove_style_all(v);
    lv_obj_set_size(v, DP_SCREEN_W, 408);
    lv_obj_remove_flag(v, LV_OBJ_FLAG_SCROLLABLE);
    g_sh.views[DP_SCREEN_GAMING] = v;

    /* Card sinistra (486x382): FPS, 1% low, Media, Frametime + grafico ultimi 60s */
    lv_obj_t *lc = lv_obj_create(v);
    lv_obj_set_pos(lc, 16, 14);
    lv_obj_set_size(lc, 486, 382);
    g_sh.gam_left_card = lc;

    g_sh.gam_hdr = lv_label_create(lc);
    lv_label_set_text(g_sh.gam_hdr, dp_tr(STR_GAMING_NO_GAME));
    lv_obj_set_width(g_sh.gam_hdr, 310);
    lv_label_set_long_mode(g_sh.gam_hdr, LV_LABEL_LONG_DOT);
    lv_obj_set_pos(g_sh.gam_hdr, 24, 18);

    g_sh.gam_dur = lv_label_create(lc);
    lv_label_set_text(g_sh.gam_dur, "");
    lv_obj_set_style_text_font(g_sh.gam_dur, f->reg_12, 0);
    lv_obj_set_width(g_sh.gam_dur, 124);
    lv_obj_set_style_text_align(g_sh.gam_dur, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gam_dur, 338, 17);

    lv_obj_t *fps_row = lv_obj_create(lc);
    lv_obj_remove_style_all(fps_row);
    lv_obj_set_pos(fps_row, 24, 42);
    lv_obj_set_size(fps_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(fps_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(fps_row, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_END, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(fps_row, 10, 0);

    g_sh.gam_fps = lv_label_create(fps_row);
    lv_label_set_text(g_sh.gam_fps, "—");
    lv_obj_set_style_text_font(g_sh.gam_fps, f->num_96, 0);
    lv_obj_set_style_text_letter_space(g_sh.gam_fps, -3, 0);

    g_sh.gam_fps_unit = lv_label_create(fps_row);
    lv_label_set_text(g_sh.gam_fps_unit, "fps");
    lv_obj_set_style_text_font(g_sh.gam_fps_unit, f->num_18, 0);
    lv_obj_set_style_pad_bottom(g_sh.gam_fps_unit, 16, 0);

    g_sh.gam_sub_msg = lv_label_create(lc);
    lv_label_set_text(g_sh.gam_sub_msg, "");
    lv_obj_set_style_text_font(g_sh.gam_sub_msg, f->reg_12, 0);
    lv_obj_set_pos(g_sh.gam_sub_msg, 224, 118);

    const dp_str_id_t stat_lbls[3] = {STR_GAMING_LOW1, STR_GAMING_AVG30, STR_GAMING_FRAMETIME};
    for (int i = 0; i < 3; i++) {
        int32_t sx = 24 + i * 150;
        g_sh.gam_stat_hdr[i] = lv_label_create(lc);
        lv_label_set_text(g_sh.gam_stat_hdr[i], dp_tr(stat_lbls[i]));
        lv_obj_set_pos(g_sh.gam_stat_hdr[i], sx, 160);

        g_sh.gam_stat_val[i] = lv_label_create(lc);
        lv_label_set_text(g_sh.gam_stat_val[i], "—");
        lv_obj_set_style_text_font(g_sh.gam_stat_val[i], f->num_30, 0);
        lv_obj_set_pos(g_sh.gam_stat_val[i], sx, 176);
    }

    g_sh.gam_chart_div = lv_obj_create(lc);
    lv_obj_remove_style_all(g_sh.gam_chart_div);
    lv_obj_set_pos(g_sh.gam_chart_div, 24, 222);
    lv_obj_set_size(g_sh.gam_chart_div, 438, 1);

    g_sh.gam_chart_hdr = lv_label_create(lc);
    lv_label_set_text(g_sh.gam_chart_hdr, dp_tr(STR_GAMING_CHART_HDR));
    lv_obj_set_style_text_font(g_sh.gam_chart_hdr, f->reg_12, 0);
    lv_obj_set_pos(g_sh.gam_chart_hdr, 24, 232);

    g_sh.gam_chart_src = lv_label_create(lc);
    lv_label_set_text(g_sh.gam_chart_src, "RivaTuner");
    lv_obj_set_style_text_font(g_sh.gam_chart_src, f->reg_12, 0);
    lv_obj_set_width(g_sh.gam_chart_src, 120);
    lv_obj_set_style_text_align(g_sh.gam_chart_src, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gam_chart_src, 342, 232);

    g_sh.gam_chart = lv_chart_create(lc);
    lv_obj_set_pos(g_sh.gam_chart, 24, 256);
    lv_obj_set_size(g_sh.gam_chart, 438, 108);
    lv_chart_set_type(g_sh.gam_chart, LV_CHART_TYPE_LINE);
    lv_chart_set_point_count(g_sh.gam_chart, DP_HIST_LEN);
    lv_chart_set_range(g_sh.gam_chart, LV_CHART_AXIS_PRIMARY_Y, 0, 300);
    lv_chart_set_div_line_count(g_sh.gam_chart, 4, 0);
    lv_obj_remove_flag(g_sh.gam_chart, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_set_style_pad_all(g_sh.gam_chart, 6, LV_PART_MAIN);
    lv_obj_set_style_radius(g_sh.gam_chart, 12, LV_PART_MAIN);
    lv_obj_set_style_size(g_sh.gam_chart, 0, 0, LV_PART_ITEMS);
    lv_obj_set_style_line_width(g_sh.gam_chart, 2, LV_PART_ITEMS);
    g_sh.gam_ser_ft = lv_chart_add_series(g_sh.gam_chart, lv_color_make(0x0A, 0x6C, 0xF0), LV_CHART_AXIS_PRIMARY_Y);
    lv_chart_set_all_value(g_sh.gam_chart, g_sh.gam_ser_ft, LV_CHART_POINT_NONE);

    /* Card destra alta: GPU */
    lv_obj_t *gc = lv_obj_create(v);
    lv_obj_set_pos(gc, 516, 14);
    lv_obj_set_size(gc, 268, 184);
    g_sh.gam_gpu_card = gc;

    g_sh.gam_gpu_hdr = lv_label_create(gc);
    lv_label_set_text(g_sh.gam_gpu_hdr, "GPU");
    lv_obj_set_pos(g_sh.gam_gpu_hdr, 20, 18);

    g_sh.gam_gpu_temp = lv_label_create(gc);
    lv_label_set_text(g_sh.gam_gpu_temp, "— °C");
    lv_obj_set_style_text_font(g_sh.gam_gpu_temp, f->num_18, 0);
    lv_obj_set_width(g_sh.gam_gpu_temp, 90);
    lv_obj_set_style_text_align(g_sh.gam_gpu_temp, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gam_gpu_temp, 158, 14);

    g_sh.gam_gpu_load = lv_label_create(gc);
    lv_label_set_text(g_sh.gam_gpu_load, "— %");
    lv_obj_set_style_text_font(g_sh.gam_gpu_load, f->num_32, 0);
    lv_obj_set_pos(g_sh.gam_gpu_load, 20, 58);

    g_sh.gam_gpu_sub = lv_label_create(gc);
    lv_label_set_text(g_sh.gam_gpu_sub, "—");
    lv_obj_set_style_text_font(g_sh.gam_gpu_sub, f->reg_12, 0);
    lv_obj_set_width(g_sh.gam_gpu_sub, 130);
    lv_obj_set_style_text_align(g_sh.gam_gpu_sub, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gam_gpu_sub, 118, 72);

    g_sh.gam_gpu_bar = lv_bar_create(gc);
    lv_obj_set_pos(g_sh.gam_gpu_bar, 20, 114);
    lv_obj_set_size(g_sh.gam_gpu_bar, 228, 6);
    lv_bar_set_range(g_sh.gam_gpu_bar, 0, 100);
    lv_bar_set_value(g_sh.gam_gpu_bar, 0, LV_ANIM_OFF);
    lv_obj_set_style_radius(g_sh.gam_gpu_bar, LV_RADIUS_CIRCLE, LV_PART_MAIN);
    lv_obj_set_style_radius(g_sh.gam_gpu_bar, LV_RADIUS_CIRCLE, LV_PART_INDICATOR);

    g_sh.gam_gpu_vram_lbl = lv_label_create(gc);
    lv_label_set_text(g_sh.gam_gpu_vram_lbl, "VRAM");
    lv_obj_set_style_text_font(g_sh.gam_gpu_vram_lbl, f->reg_12, 0);
    lv_obj_set_pos(g_sh.gam_gpu_vram_lbl, 20, 144);

    g_sh.gam_gpu_vram = lv_label_create(gc);
    lv_label_set_text(g_sh.gam_gpu_vram, "—");
    lv_obj_set_style_text_font(g_sh.gam_gpu_vram, f->med_14, 0);
    lv_obj_set_width(g_sh.gam_gpu_vram, 140);
    lv_obj_set_style_text_align(g_sh.gam_gpu_vram, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gam_gpu_vram, 108, 143);

    /* Card destra bassa: CPU */
    lv_obj_t *cc = lv_obj_create(v);
    lv_obj_set_pos(cc, 516, 212);
    lv_obj_set_size(cc, 268, 184);
    g_sh.gam_cpu_card = cc;

    g_sh.gam_cpu_hdr = lv_label_create(cc);
    lv_label_set_text(g_sh.gam_cpu_hdr, "CPU");
    lv_obj_set_pos(g_sh.gam_cpu_hdr, 20, 18);

    g_sh.gam_cpu_temp = lv_label_create(cc);
    lv_label_set_text(g_sh.gam_cpu_temp, "— °C");
    lv_obj_set_style_text_font(g_sh.gam_cpu_temp, f->num_18, 0);
    lv_obj_set_width(g_sh.gam_cpu_temp, 90);
    lv_obj_set_style_text_align(g_sh.gam_cpu_temp, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gam_cpu_temp, 158, 14);

    g_sh.gam_cpu_load = lv_label_create(cc);
    lv_label_set_text(g_sh.gam_cpu_load, "— %");
    lv_obj_set_style_text_font(g_sh.gam_cpu_load, f->num_32, 0);
    lv_obj_set_pos(g_sh.gam_cpu_load, 20, 58);

    g_sh.gam_cpu_ram = lv_label_create(cc);
    lv_label_set_text(g_sh.gam_cpu_ram, "RAM —");
    lv_obj_set_style_text_font(g_sh.gam_cpu_ram, f->reg_12, 0);
    lv_obj_set_width(g_sh.gam_cpu_ram, 130);
    lv_obj_set_style_text_align(g_sh.gam_cpu_ram, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gam_cpu_ram, 118, 72);

    g_sh.gam_cpu_bar = lv_bar_create(cc);
    lv_obj_set_pos(g_sh.gam_cpu_bar, 20, 114);
    lv_obj_set_size(g_sh.gam_cpu_bar, 228, 6);
    lv_bar_set_range(g_sh.gam_cpu_bar, 0, 100);
    lv_bar_set_value(g_sh.gam_cpu_bar, 0, LV_ANIM_OFF);
    lv_obj_set_style_radius(g_sh.gam_cpu_bar, LV_RADIUS_CIRCLE, LV_PART_MAIN);
    lv_obj_set_style_radius(g_sh.gam_cpu_bar, LV_RADIUS_CIRCLE, LV_PART_INDICATOR);

    g_sh.gam_cpu_ping_lbl = lv_label_create(cc);
    lv_label_set_text(g_sh.gam_cpu_ping_lbl, "Ping");
    lv_obj_set_style_text_font(g_sh.gam_cpu_ping_lbl, f->reg_12, 0);
    lv_obj_set_pos(g_sh.gam_cpu_ping_lbl, 20, 144);

    g_sh.gam_cpu_ping = lv_label_create(cc);
    lv_label_set_text(g_sh.gam_cpu_ping, "— ms");
    lv_obj_set_style_text_font(g_sh.gam_cpu_ping, f->med_14, 0);
    lv_obj_set_width(g_sh.gam_cpu_ping, 140);
    lv_obj_set_style_text_align(g_sh.gam_cpu_ping, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_sh.gam_cpu_ping, 108, 143);
}

static void build_dock(lv_obj_t *parent)
{
    g_sh.dock = lv_obj_create(parent);
    lv_obj_set_size(g_sh.dock, 366, 56);
    lv_obj_set_pos(g_sh.dock, (DP_SCREEN_W - 366) / 2, DP_SCREEN_H - 56 - 12);

    for (int i = 0; i < DP_DOCK_COUNT; i++) {
        lv_obj_t *btn = lv_obj_create(g_sh.dock);
        lv_obj_remove_style_all(btn);
        lv_obj_set_size(btn, 48, 48);
        lv_obj_set_pos(btn, 8 + i * 50, 3);
        lv_obj_add_flag(btn, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_add_event_cb(btn, on_dock_btn_clicked, LV_EVENT_CLICKED, (void *)(intptr_t)i);
        g_sh.dock_btns[i] = btn;

        lv_obj_t *pill = lv_obj_create(btn);
        lv_obj_remove_style_all(pill);
        lv_obj_set_size(pill, 42, 40);
        lv_obj_set_style_radius(pill, 20, 0);
        lv_obj_remove_flag(pill, LV_OBJ_FLAG_CLICKABLE);
        lv_obj_center(pill);
        g_sh.dock_pills[i] = pill;

        lv_obj_t *img = lv_image_create(pill);
        lv_image_set_src(img, k_dock_icons[i]);
        lv_obj_center(img);
        g_sh.dock_imgs[i] = img;
    }
}

/* ==================== Aggiornamento Dati Live & Stili ==================== */

static void refresh_music_vol_style(const dp_palette_t *p)
{
    bool m = g_sh.music_vol_muted;
    lv_obj_set_style_bg_color(g_sh.music_vol_mute_btn, m ? p->warm : p->acc_soft, 0);
    lv_obj_set_style_bg_opa(g_sh.music_vol_mute_btn, m ? LV_OPA_COVER : p->acc_soft_opa, 0);
    lv_image_set_src(g_sh.music_vol_mute_img, m ? &ic_vol_mute : &ic_vol_high);
    tint_img(g_sh.music_vol_mute_img, m ? p->on_acc : p->acc);
    lv_obj_set_style_text_color(g_sh.music_vol_mute_lbl, m ? p->on_acc : p->ink, 0);
    set_label_if_diff(g_sh.music_vol_mute_lbl, dp_tr(m ? STR_AUDIO_MUTE_LBL : STR_AUDIO_ACTIVE_LBL));

    lv_obj_set_style_bg_color(g_sh.music_vol_slider, m ? p->mute : p->acc, LV_PART_INDICATOR);
    lv_obj_set_style_bg_color(g_sh.music_vol_slider, m ? p->mute : p->acc, LV_PART_KNOB);
}

static void refresh_audio_channel_style(int idx, const dp_palette_t *p)
{
    bool active = g_sh.audio_active[idx];
    bool m = g_sh.audio_muted[idx];
    bool is_master = (idx == 0);

    lv_obj_set_style_border_color(g_sh.audio_cards[idx], is_master ? p->acc : p->edge_color, 0);
    lv_obj_set_style_border_opa(g_sh.audio_cards[idx], is_master ? 185 : p->edge_opa, 0);

    lv_obj_set_style_bg_color(g_sh.audio_badges[idx], p->acc_soft, 0);
    lv_obj_set_style_bg_opa(g_sh.audio_badges[idx], p->acc_soft_opa, 0);
    lv_obj_set_style_text_color(g_sh.audio_badge_lbls[idx], p->acc, 0);

    if (active) {
        lv_obj_add_flag(g_sh.audio_sliders[idx], LV_OBJ_FLAG_CLICKABLE);
        lv_obj_remove_flag(g_sh.audio_mutes[idx], LV_OBJ_FLAG_HIDDEN);
        lv_obj_set_style_bg_color(g_sh.audio_mutes[idx], m ? p->warm : p->acc_soft, 0);
        lv_obj_set_style_bg_opa(g_sh.audio_mutes[idx], m ? LV_OPA_COVER : p->acc_soft_opa, 0);
        lv_image_set_src(g_sh.audio_mute_imgs[idx], m ? &ic_vol_mute : &ic_vol_high);
        tint_img(g_sh.audio_mute_imgs[idx], m ? p->on_acc : p->mute);
        lv_obj_set_style_bg_color(g_sh.audio_sliders[idx], m ? p->mute : p->acc, LV_PART_INDICATOR);
        lv_obj_set_style_text_color(g_sh.audio_vals[idx], m ? lv_color_white() : p->on_acc, 0);
    } else {
        lv_obj_remove_flag(g_sh.audio_sliders[idx], LV_OBJ_FLAG_CLICKABLE);
        lv_obj_add_flag(g_sh.audio_mutes[idx], LV_OBJ_FLAG_HIDDEN);
        lv_obj_set_style_bg_color(g_sh.audio_sliders[idx], p->mute, LV_PART_INDICATOR);
        lv_obj_set_style_text_color(g_sh.audio_vals[idx], p->mute, 0);
    }
}

static void refresh_shortcut_tile_style(int idx, const dp_palette_t *p)
{
    bool act = g_sh.sc_active[idx];
    dp_style_glass_panel(g_sh.sc_tiles[idx], p, 22);
    if (act) {
        lv_obj_set_style_border_color(g_sh.sc_tiles[idx], p->warm, 0);
        lv_obj_set_style_border_opa(g_sh.sc_tiles[idx], 210, 0);
        lv_obj_set_style_border_width(g_sh.sc_tiles[idx], 2, 0);
        lv_obj_set_style_bg_color(g_sh.sc_badges[idx], p->warm, 0);
        lv_obj_set_style_bg_opa(g_sh.sc_badges[idx], LV_OPA_COVER, 0);
        lv_image_set_src(g_sh.sc_icons[idx], shortcut_icon_for(g_sh.sc_icon_names[idx], true));
        tint_img(g_sh.sc_icons[idx], p->on_acc);
    } else {
        lv_obj_set_style_bg_color(g_sh.sc_badges[idx], p->acc_soft, 0);
        lv_obj_set_style_bg_opa(g_sh.sc_badges[idx], p->acc_soft_opa, 0);
        lv_image_set_src(g_sh.sc_icons[idx], shortcut_icon_for(g_sh.sc_icon_names[idx], false));
        tint_img(g_sh.sc_icons[idx], p->acc);
    }
    lv_obj_set_style_border_color(g_sh.sc_tiles[idx], p->acc, LV_STATE_PRESSED);
    lv_obj_set_style_border_width(g_sh.sc_tiles[idx], 2, LV_STATE_PRESSED);
    lv_obj_set_style_bg_color(g_sh.sc_tiles[idx], p->acc_soft, LV_STATE_PRESSED);
    lv_obj_set_style_bg_opa(g_sh.sc_tiles[idx], p->acc_soft_opa, LV_STATE_PRESSED);
    lv_obj_set_style_text_color(g_sh.sc_titles[idx], p->ink, 0);
    lv_obj_set_style_text_color(g_sh.sc_subs[idx], act ? p->warm : p->mute, 0);
}

static void format_mmss(int secs, char *buf, size_t cap)
{
    if (secs < 0) secs = 0;
    snprintf(buf, cap, "%d:%02d", secs / 60, secs % 60);
}

static void push_history_sample(const dp_metrics_t *m)
{
    if (!m || !m->valid) {
        return;
    }
    int idx = g_sh.hist_head;
    int cl = (int)(m->cpu_load + 0.5f);
    if (cl < 0) cl = 0;
    if (cl > 100) cl = 100;
    g_sh.hist_cpu_load[idx] = (int16_t)cl;
    g_sh.hist_cpu_temp[idx] = m->has_cpu_temp ? (int16_t)(m->cpu_temp + 0.5f) : -1;

    int gl = m->has_gpu ? (int)(m->gpu_load + 0.5f) : -1;
    if (gl > 100) gl = 100;
    g_sh.hist_gpu_load[idx] = (int16_t)gl;
    g_sh.hist_gpu_temp[idx] = (m->has_gpu && m->has_gpu_temp) ? (int16_t)(m->gpu_temp + 0.5f) : -1;
    g_sh.hist_ft_tenths[idx] = (m->gaming.valid && m->gaming.active && m->gaming.ft_tenths > 0)
                               ? (int16_t)m->gaming.ft_tenths
                               : -1;

    g_sh.hist_head = (idx + 1) % DP_HIST_LEN;
    if (g_sh.hist_count < DP_HIST_LEN) {
        g_sh.hist_count++;
    }
}

static void refresh_detail_view(bool force_chart)
{
    if (!g_sh.det_left_card) {
        return;
    }
    const dp_palette_t *p = dp_theme_palette();
    const dp_metrics_t *m = &g_sh.last_metrics;
    float warn_t = (float)dp_settings_get()->warn_temp_c;
    uint32_t now_ms = lv_tick_get();
    char buf[192];

    bool is_gpu = g_sh.det_is_gpu;
    set_label_if_diff(g_sh.det_hdr, dp_tr(is_gpu ? STR_DETAIL_GPU_HDR : STR_DETAIL_CPU_HDR));

    const int16_t *h_load = is_gpu ? g_sh.hist_gpu_load : g_sh.hist_cpu_load;
    const int16_t *h_temp = is_gpu ? g_sh.hist_gpu_temp : g_sh.hist_cpu_temp;

    int min_l = 100, max_l = 0, sum_l = 0, cnt_l = 0;
    int pad_empty = DP_HIST_LEN - g_sh.hist_count;
    int oldest = (g_sh.hist_head - g_sh.hist_count + DP_HIST_LEN) % DP_HIST_LEN;
    bool update_chart = force_chart || (now_ms - g_sh.last_det_chart_ms) >= 1000u;

    for (int i = 0; i < DP_HIST_LEN; i++) {
        if (i < pad_empty) {
            if (update_chart) {
                lv_chart_set_value_by_id(g_sh.det_chart, g_sh.det_ser_load, (uint32_t)i, LV_CHART_POINT_NONE);
                lv_chart_set_value_by_id(g_sh.det_chart, g_sh.det_ser_temp, (uint32_t)i, LV_CHART_POINT_NONE);
            }
        } else {
            int ring_i = (oldest + (i - pad_empty)) % DP_HIST_LEN;
            int16_t lv = h_load[ring_i];
            int16_t tv = h_temp[ring_i];
            if (update_chart) {
                lv_chart_set_value_by_id(g_sh.det_chart, g_sh.det_ser_load, (uint32_t)i,
                                         (lv >= 0) ? lv : LV_CHART_POINT_NONE);
                lv_chart_set_value_by_id(g_sh.det_chart, g_sh.det_ser_temp, (uint32_t)i,
                                         (tv >= 0) ? (tv > 100 ? 100 : tv) : LV_CHART_POINT_NONE);
            }
            if (lv >= 0) {
                if (lv < min_l) min_l = lv;
                if (lv > max_l) max_l = lv;
                sum_l += lv;
                cnt_l++;
            }
        }
    }
    if (update_chart) {
        g_sh.last_det_chart_ms = now_ms;
        lv_chart_refresh(g_sh.det_chart);
    }

    int avg_l = (cnt_l > 0) ? ((sum_l + cnt_l / 2) / cnt_l) : 0;
    if (cnt_l == 0) min_l = 0;

    if (!is_gpu) {
        int cur_l = m->valid ? (int)(m->cpu_load + 0.5f) : 0;
        snprintf(buf, sizeof(buf), "%d%%", cur_l);
        set_label_if_diff(g_sh.det_big_val, buf);

        int tstyle = 0;
        if (m->valid && m->has_cpu_temp) {
            snprintf(buf, sizeof(buf), "%.0f°C", m->cpu_temp);
            tstyle = (m->cpu_temp >= warn_t) ? 2 : 1;
        } else {
            snprintf(buf, sizeof(buf), "— °C");
            tstyle = 0;
        }
        if (g_sh.last_det_temp_style != tstyle) {
            g_sh.last_det_temp_style = tstyle;
            lv_obj_set_style_text_color(g_sh.det_big_temp,
                                        (tstyle == 2) ? p->warm : ((tstyle == 1) ? p->ink : p->mute), 0);
        }
        set_label_if_diff(g_sh.det_big_temp, buf);

        char stats[96];
        snprintf(stats, sizeof(stats), dp_tr(STR_DETAIL_MIN_MAX), min_l, avg_l, max_l);
        if (m->valid && m->has_cpu_freq && m->cpu_freq_mhz > 0) {
            snprintf(buf, sizeof(buf), "%d MHz · %s", m->cpu_freq_mhz, stats);
        } else {
            snprintf(buf, sizeof(buf), "%s", stats);
        }
        set_label_if_diff(g_sh.det_sub_stats, buf);

        int n_thr = (m->valid && m->cpu_core_cnt > 0) ? m->cpu_core_cnt : 12;
        if (n_thr > DP_UI_MAX_THREADS) n_thr = DP_UI_MAX_THREADS;
        snprintf(buf, sizeof(buf), "%s (%d)", dp_tr(STR_DETAIL_THREADS_HDR),
                 (m->valid && m->cpu_core_cnt > 0) ? m->cpu_core_cnt : n_thr);
        set_label_if_diff(g_sh.det_right_hdr, buf);

        set_flag_if_diff(g_sh.det_cpu_box, LV_OBJ_FLAG_HIDDEN, false);
        set_flag_if_diff(g_sh.det_gpu_box, LV_OBJ_FLAG_HIDDEN, true);

        bool layout_changed = force_chart || (g_sh.last_det_nthr != n_thr);
        g_sh.last_det_nthr = n_thr;
        int rows = (n_thr + 1) / 2;
        int32_t row_pitch = (rows <= 6) ? 25 : 19;

        for (int i = 0; i < DP_UI_MAX_THREADS; i++) {
            if (i < n_thr) {
                if (layout_changed) {
                    int col = i % 2;
                    int row = i / 2;
                    int32_t sx = col * 136;
                    int32_t sy = row * row_pitch;

                    set_flag_if_diff(g_sh.det_thr_names[i], LV_OBJ_FLAG_HIDDEN, false);
                    set_flag_if_diff(g_sh.det_thr_vals[i], LV_OBJ_FLAG_HIDDEN, false);
                    set_flag_if_diff(g_sh.det_thr_bars[i], LV_OBJ_FLAG_HIDDEN, false);

                    lv_obj_set_pos(g_sh.det_thr_names[i], sx, sy);
                    lv_obj_set_pos(g_sh.det_thr_vals[i], sx + 74, sy - 1);
                    lv_obj_set_pos(g_sh.det_thr_bars[i], sx, sy + 14);
                }

                int pct = (m->valid && i < m->cpu_core_cnt) ? m->cpu_cores[i] : 0;
                snprintf(buf, sizeof(buf), "%d%%", pct);
                set_label_if_diff(g_sh.det_thr_vals[i], buf);
                set_bar_if_diff(g_sh.det_thr_bars[i], pct);

                int8_t hot_thr = (pct >= 85) ? 1 : 0;
                if (g_sh.last_det_thr_hot[i] != hot_thr) {
                    g_sh.last_det_thr_hot[i] = hot_thr;
                    lv_obj_set_style_text_color(g_sh.det_thr_vals[i], hot_thr ? p->warm : p->ink, 0);
                    lv_obj_set_style_bg_color(g_sh.det_thr_bars[i], hot_thr ? p->warm : p->acc, LV_PART_INDICATOR);
                }
            } else if (layout_changed) {
                set_flag_if_diff(g_sh.det_thr_names[i], LV_OBJ_FLAG_HIDDEN, true);
                set_flag_if_diff(g_sh.det_thr_vals[i], LV_OBJ_FLAG_HIDDEN, true);
                set_flag_if_diff(g_sh.det_thr_bars[i], LV_OBJ_FLAG_HIDDEN, true);
            }
        }

        int pcnt = m->valid ? m->cpu_proc_cnt : 0;
        int8_t proc_mute = (pcnt == 0) ? 1 : 0;
        if (g_sh.last_det_proc_mute != proc_mute) {
            g_sh.last_det_proc_mute = proc_mute;
            lv_obj_set_style_text_color(g_sh.det_proc_names[0], proc_mute ? p->mute : p->ink, 0);
        }
        for (int i = 0; i < DP_PROC_MAX; i++) {
            if (i < pcnt) {
                set_label_if_diff(g_sh.det_proc_names[i], m->cpu_procs[i].name);
                snprintf(buf, sizeof(buf), "%.1f%%", (float)m->cpu_procs[i].val_x10 / 10.0f);
                set_label_if_diff(g_sh.det_proc_vals[i], buf);
            } else if (i == 0 && pcnt == 0) {
                set_label_if_diff(g_sh.det_proc_names[0], dp_tr(STR_DETAIL_PROCS_EMPTY));
                set_label_if_diff(g_sh.det_proc_vals[0], "");
            } else {
                set_label_if_diff(g_sh.det_proc_names[i], "");
                set_label_if_diff(g_sh.det_proc_vals[i], "");
            }
        }
    } else {
        int cur_l = (m->valid && m->has_gpu) ? (int)(m->gpu_load + 0.5f) : 0;
        snprintf(buf, sizeof(buf), "%d%%", cur_l);
        set_label_if_diff(g_sh.det_big_val, buf);

        int tstyle = 0;
        if (m->valid && m->has_gpu && m->has_gpu_temp) {
            snprintf(buf, sizeof(buf), "%.0f°C", m->gpu_temp);
            tstyle = (m->gpu_temp >= warn_t) ? 2 : 1;
        } else {
            snprintf(buf, sizeof(buf), "— °C");
            tstyle = 0;
        }
        if (g_sh.last_det_temp_style != tstyle) {
            g_sh.last_det_temp_style = tstyle;
            lv_obj_set_style_text_color(g_sh.det_big_temp,
                                        (tstyle == 2) ? p->warm : ((tstyle == 1) ? p->ink : p->mute), 0);
        }
        set_label_if_diff(g_sh.det_big_temp, buf);

        char stats[96];
        snprintf(stats, sizeof(stats), dp_tr(STR_DETAIL_MIN_MAX), min_l, avg_l, max_l);
        if (m->valid && m->has_gpu && m->gpu_name[0]) {
            snprintf(buf, sizeof(buf), "%s · %s", m->gpu_name, stats);
        } else {
            snprintf(buf, sizeof(buf), "%s", stats);
        }
        set_label_if_diff(g_sh.det_sub_stats, buf);

        set_label_if_diff(g_sh.det_right_hdr, dp_tr(STR_DETAIL_GPU_SUB_HDR));
        set_flag_if_diff(g_sh.det_cpu_box, LV_OBJ_FLAG_HIDDEN, true);
        set_flag_if_diff(g_sh.det_gpu_box, LV_OBJ_FLAG_HIDDEN, false);

        /* 0: Potenza (0..220 W) */
        set_label_if_diff(g_sh.det_gpu_names[0], dp_tr(STR_DETAIL_POWER));
        if (m->valid && m->has_gpu && m->has_gpu_power) {
            snprintf(buf, sizeof(buf), "%.1f W", m->gpu_power_w);
            int pm = (int)(m->gpu_power_w * 1000.0f / 220.0f);
            if (pm > 1000) pm = 1000;
            set_bar_if_diff(g_sh.det_gpu_bars[0], ((pm + 5) / 10) * 10);
        } else {
            snprintf(buf, sizeof(buf), "— W");
            set_bar_if_diff(g_sh.det_gpu_bars[0], 0);
        }
        set_label_if_diff(g_sh.det_gpu_vals[0], buf);

        /* 1: VRAM (MB) */
        set_label_if_diff(g_sh.det_gpu_names[1], "VRAM");
        if (m->valid && m->has_gpu && m->gpu_vram_total_mb > 0) {
            snprintf(buf, sizeof(buf), "%d / %d MB", m->gpu_vram_used_mb, m->gpu_vram_total_mb);
            int pm = (m->gpu_vram_used_mb * 1000) / m->gpu_vram_total_mb;
            set_bar_if_diff(g_sh.det_gpu_bars[1], ((pm + 5) / 10) * 10);
        } else {
            snprintf(buf, sizeof(buf), "— MB");
            set_bar_if_diff(g_sh.det_gpu_bars[1], 0);
        }
        set_label_if_diff(g_sh.det_gpu_vals[1], buf);

        /* 2: Frequenza Core (0..2250 MHz) */
        set_label_if_diff(g_sh.det_gpu_names[2], dp_tr(STR_DETAIL_CLOCK));
        if (m->valid && m->has_gpu && m->has_gpu_clock) {
            snprintf(buf, sizeof(buf), "%d MHz", m->gpu_clock_mhz);
            int pm = (m->gpu_clock_mhz * 1000) / 2250;
            if (pm > 1000) pm = 1000;
            set_bar_if_diff(g_sh.det_gpu_bars[2], ((pm + 5) / 10) * 10);
        } else {
            snprintf(buf, sizeof(buf), "— MHz");
            set_bar_if_diff(g_sh.det_gpu_bars[2], 0);
        }
        set_label_if_diff(g_sh.det_gpu_vals[2], buf);

        /* 3: Ventola (%) */
        set_label_if_diff(g_sh.det_gpu_names[3], dp_tr(STR_DETAIL_FAN));
        if (m->valid && m->has_gpu && m->has_gpu_fan) {
            snprintf(buf, sizeof(buf), "%d%%", m->gpu_fan_pct);
            set_bar_if_diff(g_sh.det_gpu_bars[3], m->gpu_fan_pct * 10);
        } else {
            snprintf(buf, sizeof(buf), "—%%");
            set_bar_if_diff(g_sh.det_gpu_bars[3], 0);
        }
        set_label_if_diff(g_sh.det_gpu_vals[3], buf);

        int pcnt = m->valid ? m->gpu_proc_cnt : 0;
        int8_t proc_mute = (pcnt == 0) ? 1 : 0;
        if (g_sh.last_det_proc_mute != proc_mute) {
            g_sh.last_det_proc_mute = proc_mute;
            lv_obj_set_style_text_color(g_sh.det_proc_names[0], proc_mute ? p->mute : p->ink, 0);
        }
        for (int i = 0; i < DP_PROC_MAX; i++) {
            if (i < pcnt) {
                set_label_if_diff(g_sh.det_proc_names[i], m->gpu_procs[i].name);
                snprintf(buf, sizeof(buf), "%d MB", m->gpu_procs[i].mb);
                set_label_if_diff(g_sh.det_proc_vals[i], buf);
            } else if (i == 0 && pcnt == 0) {
                set_label_if_diff(g_sh.det_proc_names[0], dp_tr(STR_DETAIL_PROCS_EMPTY));
                set_label_if_diff(g_sh.det_proc_vals[0], "");
            } else {
                set_label_if_diff(g_sh.det_proc_names[i], "");
                set_label_if_diff(g_sh.det_proc_vals[i], "");
            }
        }
    }
}

static void refresh_gaming_view(bool force_chart)
{
    if (!g_sh.gam_left_card) {
        return;
    }
    const dp_palette_t *p = dp_theme_palette();
    const dp_metrics_t *m = &g_sh.last_metrics;
    const dp_settings_t *cfg = dp_settings_get();
    float warn_t = (float)cfg->warn_temp_c;
    uint32_t now_ms = lv_tick_get();
    char buf[128];

    bool active = m->valid && m->gaming.active;
    bool has_fps = active && m->gaming.rtss && m->gaming.fps > 0;

    if (active && m->gaming.name[0]) {
        char up_game[48];
        to_upper_ascii(m->gaming.name, up_game, sizeof(up_game));
        snprintf(buf, sizeof(buf), "FPS · %s", up_game);
        set_label_if_diff(g_sh.gam_hdr, buf);
        int mins = m->gaming.session_s / 60;
        if (mins >= 60) {
            snprintf(buf, sizeof(buf), "da %d h %d min", mins / 60, mins % 60);
        } else if (mins >= 1) {
            snprintf(buf, sizeof(buf), "da %d min", mins);
        } else {
            snprintf(buf, sizeof(buf), "da %d s", m->gaming.session_s);
        }
        set_label_if_diff(g_sh.gam_dur, buf);
    } else {
        set_label_if_diff(g_sh.gam_hdr, dp_tr(STR_GAMING_NO_GAME));
        set_label_if_diff(g_sh.gam_dur, "");
    }

    int win_idx = m->gaming.valid ? m->gaming.fps_win : cfg->gaming_fps_window;
    dp_str_id_t avg_lbl = (win_idx == 0) ? STR_GAMING_AVG5 : ((win_idx == 2) ? STR_GAMING_AVGSESS : STR_GAMING_AVG30);
    set_label_if_diff(g_sh.gam_stat_hdr[1], dp_tr(avg_lbl));

    if (has_fps) {
        snprintf(buf, sizeof(buf), "%d", m->gaming.fps);
        set_label_if_diff(g_sh.gam_fps, buf);
        set_label_if_diff(g_sh.gam_fps_unit, "fps");
        set_label_if_diff(g_sh.gam_sub_msg, "");

        snprintf(buf, sizeof(buf), "%d", m->gaming.fps_low1);
        set_label_if_diff(g_sh.gam_stat_val[0], buf);
        snprintf(buf, sizeof(buf), "%d", m->gaming.fps_avg);
        set_label_if_diff(g_sh.gam_stat_val[1], buf);
        snprintf(buf, sizeof(buf), "%.1f ms", (float)m->gaming.ft_tenths / 10.0f);
        set_label_if_diff(g_sh.gam_stat_val[2], buf);
    } else {
        set_label_if_diff(g_sh.gam_fps, "—");
        set_label_if_diff(g_sh.gam_fps_unit, "fps");
        set_label_if_diff(g_sh.gam_sub_msg, (!m->gaming.rtss) ? dp_tr(STR_GAMING_NO_RTSS) : "");
        set_label_if_diff(g_sh.gam_stat_val[0], "—");
        set_label_if_diff(g_sh.gam_stat_val[1], "—");
        set_label_if_diff(g_sh.gam_stat_val[2], "—");
    }

    if (force_chart || (now_ms - g_sh.last_gam_chart_ms) >= 1000u) {
        g_sh.last_gam_chart_ms = now_ms;
        int pad_empty = DP_HIST_LEN - g_sh.hist_count;
        int oldest = (g_sh.hist_head - g_sh.hist_count + DP_HIST_LEN) % DP_HIST_LEN;
        int max_ft = 240;
        for (int i = 0; i < DP_HIST_LEN; i++) {
            if (i >= pad_empty) {
                int ring_i = (oldest + (i - pad_empty)) % DP_HIST_LEN;
                if (g_sh.hist_ft_tenths[ring_i] > max_ft) max_ft = g_sh.hist_ft_tenths[ring_i];
            }
        }
        if (max_ft > 600) max_ft = 600;
        if (g_sh.last_gam_max_ft != max_ft) {
            g_sh.last_gam_max_ft = max_ft;
            lv_chart_set_range(g_sh.gam_chart, LV_CHART_AXIS_PRIMARY_Y, 0, max_ft);
        }
        for (int i = 0; i < DP_HIST_LEN; i++) {
            if (i < pad_empty) {
                lv_chart_set_value_by_id(g_sh.gam_chart, g_sh.gam_ser_ft, (uint32_t)i, LV_CHART_POINT_NONE);
            } else {
                int ring_i = (oldest + (i - pad_empty)) % DP_HIST_LEN;
                int16_t ft = g_sh.hist_ft_tenths[ring_i];
                lv_chart_set_value_by_id(g_sh.gam_chart, g_sh.gam_ser_ft, (uint32_t)i,
                                         (ft > 0) ? (ft > max_ft ? max_ft : ft) : LV_CHART_POINT_NONE);
            }
        }
        lv_chart_refresh(g_sh.gam_chart);
    }
    set_label_if_diff(g_sh.gam_chart_src, m->gaming.rtss ? "RivaTuner" : "—");

    /* GPU right card */
    if (m->valid && m->has_gpu) {
        int gtstyle = 0;
        if (m->has_gpu_temp) {
            snprintf(buf, sizeof(buf), "%.0f °C", m->gpu_temp);
            gtstyle = (m->gpu_temp >= warn_t) ? 2 : 1;
        } else {
            snprintf(buf, sizeof(buf), "— °C");
            gtstyle = 0;
        }
        if (g_sh.last_gam_gpu_tstyle != gtstyle) {
            g_sh.last_gam_gpu_tstyle = gtstyle;
            lv_obj_set_style_text_color(g_sh.gam_gpu_temp,
                                        (gtstyle == 2) ? p->warm : ((gtstyle == 1) ? p->ink : p->mute), 0);
        }
        set_label_if_diff(g_sh.gam_gpu_temp, buf);

        int gl = (int)(m->gpu_load + 0.5f);
        snprintf(buf, sizeof(buf), "%d %%", gl);
        set_label_if_diff(g_sh.gam_gpu_load, buf);
        set_bar_if_diff(g_sh.gam_gpu_bar, gl);
        int gbstyle = (m->has_gpu_temp && m->gpu_temp >= warn_t) ? 1 : 0;
        if (g_sh.last_gam_gpu_bstyle != gbstyle) {
            g_sh.last_gam_gpu_bstyle = gbstyle;
            lv_obj_set_style_bg_color(g_sh.gam_gpu_bar, gbstyle ? p->warm : p->acc, LV_PART_INDICATOR);
        }

        if (m->has_gpu_clock && m->has_gpu_power) {
            snprintf(buf, sizeof(buf), "%.1f GHz · %.0f W", (float)m->gpu_clock_mhz / 1000.0f, m->gpu_power_w);
        } else if (m->has_gpu_power) {
            snprintf(buf, sizeof(buf), "%.0f W", m->gpu_power_w);
        } else {
            snprintf(buf, sizeof(buf), "%s", m->gpu_name[0] ? m->gpu_name : "GPU");
        }
        set_label_if_diff(g_sh.gam_gpu_sub, buf);

        if (m->gpu_vram_total_mb > 0) {
            snprintf(buf, sizeof(buf), "%.1f / %.0f GB",
                     (float)m->gpu_vram_used_mb / 1024.0f, (float)m->gpu_vram_total_mb / 1024.0f);
        } else {
            snprintf(buf, sizeof(buf), "—");
        }
        set_label_if_diff(g_sh.gam_gpu_vram, buf);
    }

    /* CPU right card */
    if (m->valid) {
        int ctstyle = 0;
        if (m->has_cpu_temp) {
            snprintf(buf, sizeof(buf), "%.0f °C", m->cpu_temp);
            ctstyle = (m->cpu_temp >= warn_t) ? 2 : 1;
        } else {
            snprintf(buf, sizeof(buf), "— °C");
            ctstyle = 0;
        }
        if (g_sh.last_gam_cpu_tstyle != ctstyle) {
            g_sh.last_gam_cpu_tstyle = ctstyle;
            lv_obj_set_style_text_color(g_sh.gam_cpu_temp,
                                        (ctstyle == 2) ? p->warm : ((ctstyle == 1) ? p->ink : p->mute), 0);
        }
        set_label_if_diff(g_sh.gam_cpu_temp, buf);

        int cl = (int)(m->cpu_load + 0.5f);
        snprintf(buf, sizeof(buf), "%d %%", cl);
        set_label_if_diff(g_sh.gam_cpu_load, buf);
        set_bar_if_diff(g_sh.gam_cpu_bar, cl);
        int cbstyle = (m->has_cpu_temp && m->cpu_temp >= warn_t) ? 1 : 0;
        if (g_sh.last_gam_cpu_bstyle != cbstyle) {
            g_sh.last_gam_cpu_bstyle = cbstyle;
            lv_obj_set_style_bg_color(g_sh.gam_cpu_bar, cbstyle ? p->warm : p->acc, LV_PART_INDICATOR);
        }

        snprintf(buf, sizeof(buf), "RAM %.1f GB", m->ram_used_gb);
        set_label_if_diff(g_sh.gam_cpu_ram, buf);

        if (m->has_net_ping && !m->net_ping_loss) {
            snprintf(buf, sizeof(buf), "%d ms", m->net_ping_ms);
        } else {
            snprintf(buf, sizeof(buf), "— ms");
        }
        set_label_if_diff(g_sh.gam_cpu_ping, buf);
    }
}

static void update_live_views(const dp_metrics_t *m)
{
    const dp_settings_t *cfg = dp_settings_get();
    const dp_palette_t *p = dp_theme_palette();
    uint32_t now_ms = lv_tick_get();
    char buf[128];

    /* Citta' in Settings aggiornata sempre o su apertura Settings */
    const char *city = (m && m->valid && m->has_weather && m->weather_city[0])
                         ? m->weather_city
                         : dp_settings_city_name(cfg->city_idx);
    set_label_if_diff(g_sh.set_lbl_city_val, city);

    /* 1. Vista Musica + Copertina reale + Tinta adattiva + Volume integrato */
    if (g_sh.active_screen == DP_SCREEN_MUSIC) {
        bool demo_cov_active = (g_sh.demo_mode && !g_sh.connected);
        const lv_image_dsc_t *big_cov = dp_cover_get_big_dsc(
            (m && m->valid && m->has_media) ? m->media_art_id : 0, demo_cov_active);

        lv_color_t art_acc = (m && m->valid && m->has_media && m->has_media_art_rgb)
                               ? dp_cover_adaptive_accent(m->media_art_rgb, p->mode)
                               : p->acc;
        lv_color_t art_on_acc = (m && m->valid && m->has_media && m->has_media_art_rgb)
                                  ? ((p->mode == DP_THEME_DARK)
                                       ? lv_color_make(0x0A, 0x10, 0x18)
                                       : lv_color_make(0xFF, 0xFF, 0xFF))
                                  : p->on_acc;

        uint32_t art_acc_u32 = color_to_u32(art_acc);
        int cov_mode = (big_cov && m && m->valid && m->has_media) ? 1 : 0;
        bool acc_chg = !g_sh.last_music_acc_valid || (g_sh.last_music_acc_u32 != art_acc_u32) ||
                       (g_sh.last_music_theme != p->mode);

        if (acc_chg) {
            lv_obj_set_style_bg_color(g_sh.music_bar, art_acc, LV_PART_INDICATOR);
            lv_obj_set_style_bg_color(g_sh.music_bar, art_acc, LV_PART_KNOB);
            lv_obj_set_style_bg_color(g_sh.music_play_bg, art_acc, 0);
            tint_img(g_sh.music_play_img, art_on_acc);
        }

        if (cov_mode == 1) {
            if (g_sh.last_music_cov_mode != 1 || g_sh.last_music_cov_src != big_cov || acc_chg) {
                lv_obj_set_style_bg_opa(g_sh.music_art, LV_OPA_TRANSP, 0);
                lv_obj_set_style_shadow_color(g_sh.music_art, art_acc, 0);
                lv_obj_set_style_shadow_width(g_sh.music_art, 36, 0);
                lv_obj_set_style_shadow_ofs_y(g_sh.music_art, 10, 0);
                lv_obj_set_style_shadow_opa(g_sh.music_art, (p->mode == DP_THEME_DARK) ? 115 : 68, 0);
                set_img_if_diff(g_sh.music_art_img, big_cov);
                lv_obj_set_style_image_recolor_opa(g_sh.music_art_img, LV_OPA_TRANSP, 0);
                g_sh.last_music_cov_mode = 1;
                g_sh.last_music_cov_src  = big_cov;
            }
        } else {
            if (g_sh.last_music_cov_mode != 0 || acc_chg) {
                lv_obj_set_style_bg_color(g_sh.music_art, p->acc_soft, 0);
                lv_obj_set_style_bg_opa(g_sh.music_art, p->acc_soft_opa, 0);
                lv_obj_set_style_shadow_opa(g_sh.music_art, LV_OPA_TRANSP, 0);
                set_img_if_diff(g_sh.music_art_img, &ic_dock_music);
                tint_img(g_sh.music_art_img, art_acc);
                g_sh.last_music_cov_mode = 0;
                g_sh.last_music_cov_src  = &ic_dock_music;
            }
        }
        g_sh.last_music_acc_valid = true;
        g_sh.last_music_acc_u32   = art_acc_u32;
        g_sh.last_music_theme     = p->mode;

        if (m && m->valid && m->has_media) {
            if (m->media_app[0]) {
                char up_app[32];
                to_upper_ascii(m->media_app, up_app, sizeof(up_app));
                snprintf(buf, sizeof(buf), "%s · %s", dp_tr(STR_MUSIC_PLAYING_HDR), up_app);
            } else {
                snprintf(buf, sizeof(buf), "%s", dp_tr(STR_MUSIC_PLAYING_HDR));
            }
            set_label_if_diff(g_sh.music_hdr, buf);
            set_label_if_diff(g_sh.music_title, m->media_title[0] ? m->media_title : dp_tr(STR_MUSIC_IDLE_TITLE));
            set_label_if_diff(g_sh.music_artist, m->media_artist[0] ? m->media_artist : "—");
            set_img_if_diff(g_sh.music_play_img, m->media_playing ? &ic_media_pause : &ic_media_play);

            bool seek_locked = lv_obj_has_state(g_sh.music_bar, LV_STATE_PRESSED) ||
                               now_ms < g_sh.music_seek_lock_ms;
            if (!seek_locked) {
                int permille = (m->media_dur_s > 0) ? (m->media_pos_s * 1000 / m->media_dur_s) : 0;
                if (permille < 0) permille = 0;
                if (permille > 1000) permille = 1000;
                set_slider_if_diff(g_sh.music_bar, permille);

                format_mmss(m->media_pos_s, buf, sizeof(buf));
                set_label_if_diff(g_sh.music_t_cur, buf);
                if (m->media_dur_s > 0) {
                    int rem = m->media_dur_s - m->media_pos_s;
                    if (rem < 0) rem = 0;
                    char rem_s[24];
                    format_mmss(rem, rem_s, sizeof(rem_s));
                    snprintf(buf, sizeof(buf), "−%s", rem_s);
                } else {
                    snprintf(buf, sizeof(buf), "0:00");
                }
                set_label_if_diff(g_sh.music_t_end, buf);
            }
        } else {
            set_label_if_diff(g_sh.music_hdr, dp_tr(STR_MUSIC_PLAYING_HDR));
            set_label_if_diff(g_sh.music_title, dp_tr(STR_MUSIC_IDLE_TITLE));
            set_label_if_diff(g_sh.music_artist, dp_tr(STR_MUSIC_IDLE_ARTIST));
            set_img_if_diff(g_sh.music_play_img, &ic_media_play);
            set_slider_if_diff(g_sh.music_bar, 0);
            set_label_if_diff(g_sh.music_t_cur, "0:00");
            set_label_if_diff(g_sh.music_t_end, "0:00");
        }

        if (m && m->valid && m->has_media_vol) {
            if (m->media_vol_id[0]) {
                snprintf(g_sh.music_vol_id, sizeof(g_sh.music_vol_id), "%s", m->media_vol_id);
            }
            const char *vname = m->media_vol_name[0] ? m->media_vol_name : "Master";
            char up_v[32];
            to_upper_ascii(vname, up_v, sizeof(up_v));
            snprintf(buf, sizeof(buf), "%s · %s", dp_tr(STR_VOL_PREFIX), up_v);
            set_label_if_diff(g_sh.music_vol_hdr, buf);

            if (!lv_obj_has_state(g_sh.music_vol_slider, LV_STATE_PRESSED) &&
                now_ms >= g_sh.music_vol_lock_ms) {
                g_sh.music_vol_cur = m->media_vol;
                set_slider_if_diff(g_sh.music_vol_slider, m->media_vol);
                snprintf(buf, sizeof(buf), "%d", m->media_vol);
                set_label_if_diff(g_sh.music_vol_val, buf);
                if (g_sh.music_vol_muted != m->media_mute) {
                    g_sh.music_vol_muted = m->media_mute;
                    refresh_music_vol_style(p);
                }
            }
        }
        return;
    }

    /* 2. Vista Meteo dettagliato */
    if (g_sh.active_screen == DP_SCREEN_WEATHER) {
        char up_city[40];
        to_upper_ascii(city, up_city, sizeof(up_city));
        snprintf(buf, sizeof(buf), "%s · %s", up_city, dp_tr(STR_WEATHER_NOW));
        set_label_if_diff(g_sh.weather_hdr, buf);

        set_label_if_diff(g_sh.weather_tile_hdrs[0], (cfg->lang == DP_LANG_EN) ? "HUMIDITY" : "UMIDITÀ");
        set_label_if_diff(g_sh.weather_tile_hdrs[1], (cfg->lang == DP_LANG_EN) ? "WIND" : "VENTO");
        set_label_if_diff(g_sh.weather_tile_hdrs[2], dp_tr(STR_WEATHER_RAIN));
        set_label_if_diff(g_sh.weather_tile_hdrs[3], dp_tr(STR_WEATHER_SUN));

        if (m && m->valid && m->has_weather) {
            snprintf(buf, sizeof(buf), "%.0f°", m->weather_temp);
            set_label_if_diff(g_sh.weather_temp, buf);
            set_img_if_diff(g_sh.weather_icon, weather_icon_for(m->weather_code, m->weather_is_night, true));
            if (g_sh.last_wx_icon_tint != 1) {
                g_sh.last_wx_icon_tint = 1;
                tint_img(g_sh.weather_icon, p->acc);
            }
            set_label_if_diff(g_sh.weather_desc, dp_wmo_desc(m->weather_code));

            float feels = m->has_weather_feels ? m->weather_feels : m->weather_temp;
            snprintf(buf, sizeof(buf), "%s %.0f° · Min %.0f° · Max %.0f°",
                     dp_tr(STR_WEATHER_FEELS), feels, m->weather_lo, m->weather_hi);
            set_label_if_diff(g_sh.weather_sub, buf);

            snprintf(buf, sizeof(buf), "%d%%", m->weather_hum);
            set_label_if_diff(g_sh.weather_tile_vals[0], buf);
            if (m->weather_wind_dir[0]) {
                snprintf(buf, sizeof(buf), "%.0f km/h %s", m->weather_wind_kmh, m->weather_wind_dir);
            } else {
                snprintf(buf, sizeof(buf), "%.0f km/h", m->weather_wind_kmh);
            }
            set_label_if_diff(g_sh.weather_tile_vals[1], buf);
            snprintf(buf, sizeof(buf), "%d%%", m->weather_precip_pct);
            set_label_if_diff(g_sh.weather_tile_vals[2], buf);
            if (m->weather_sunrise[0] && m->weather_sunset[0]) {
                snprintf(buf, sizeof(buf), "%s ·\n%s", m->weather_sunrise, m->weather_sunset);
            } else {
                snprintf(buf, sizeof(buf), "—");
            }
            set_label_if_diff(g_sh.weather_tile_vals[3], buf);

            for (int i = 0; i < DP_WEATHER_MAX_HOURS; i++) {
                if (i < m->weather_hours_cnt) {
                    if (i == 0) {
                        set_label_if_diff(g_sh.weather_hr_time[i], dp_tr(STR_WEATHER_NOW_SLOT));
                    } else {
                        snprintf(buf, sizeof(buf), "%02d", m->weather_hours[i].hour);
                        set_label_if_diff(g_sh.weather_hr_time[i], buf);
                    }
                    set_img_if_diff(g_sh.weather_hr_icon[i],
                                    weather_icon_for(m->weather_hours[i].code, m->weather_hours[i].night, false));
                    int8_t htint = (m->weather_hours[i].code <= 1 && !m->weather_hours[i].night) ? 1 : 0;
                    if (g_sh.last_wx_hr_tint[i] != htint) {
                        g_sh.last_wx_hr_tint[i] = htint;
                        tint_img(g_sh.weather_hr_icon[i], htint ? p->warm : p->acc);
                    }
                    snprintf(buf, sizeof(buf), "%d°", m->weather_hours[i].temp);
                    set_label_if_diff(g_sh.weather_hr_temp[i], buf);
                } else {
                    set_label_if_diff(g_sh.weather_hr_time[i], "—");
                    set_label_if_diff(g_sh.weather_hr_temp[i], "—");
                }
            }

            int min_5d = 100, max_5d = -100;
            for (int i = 0; i < m->weather_days_cnt; i++) {
                if (m->weather_d_lo[i] < min_5d) min_5d = m->weather_d_lo[i];
                if (m->weather_d_hi[i] > max_5d) max_5d = m->weather_d_hi[i];
            }
            int span_5d = max_5d - min_5d;
            if (span_5d < 1) span_5d = 1;

            for (int i = 0; i < DP_WEATHER_MAX_DAYS; i++) {
                if (i < m->weather_days_cnt) {
                    set_label_if_diff(g_sh.weather_day_lbls[i], dp_wday_short(m->weather_d_wday[i]));
                    set_img_if_diff(g_sh.weather_day_icons[i],
                                    weather_icon_for(m->weather_d_code[i], false, false));
                    int8_t dtint = (m->weather_d_code[i] <= 1) ? 1 : 0;
                    if (g_sh.last_wx_day_tint[i] != dtint) {
                        g_sh.last_wx_day_tint[i] = dtint;
                        tint_img(g_sh.weather_day_icons[i], dtint ? p->warm : p->acc);
                    }
                    snprintf(buf, sizeof(buf), "%d°", m->weather_d_lo[i]);
                    set_label_if_diff(g_sh.weather_day_los[i], buf);
                    snprintf(buf, sizeof(buf), "%d°", m->weather_d_hi[i]);
                    set_label_if_diff(g_sh.weather_day_his[i], buf);

                    int32_t bar_w = 174;
                    int32_t bx = ((m->weather_d_lo[i] - min_5d) * bar_w) / span_5d;
                    int32_t bw = ((m->weather_d_hi[i] - m->weather_d_lo[i]) * bar_w) / span_5d;
                    if (bw < 18) bw = 18;
                    if (bx + bw > bar_w) bx = bar_w - bw;
                    if (bx < 0) bx = 0;
                    set_flag_if_diff(g_sh.weather_day_bar_bg[i], LV_OBJ_FLAG_HIDDEN, false);
                    if (g_sh.last_wx_day_bx[i] != bx) {
                        g_sh.last_wx_day_bx[i] = bx;
                        lv_obj_set_pos(g_sh.weather_day_bar_fg[i], bx, 0);
                    }
                    if (g_sh.last_wx_day_bw[i] != bw) {
                        g_sh.last_wx_day_bw[i] = bw;
                        lv_obj_set_width(g_sh.weather_day_bar_fg[i], bw);
                    }

                    if (m->weather_d_pop[i] >= 10) {
                        snprintf(buf, sizeof(buf), "%d%%", m->weather_d_pop[i]);
                    } else {
                        buf[0] = '\0';
                    }
                    set_label_if_diff(g_sh.weather_day_pops[i], buf);
                } else {
                    set_label_if_diff(g_sh.weather_day_lbls[i], "—");
                    set_label_if_diff(g_sh.weather_day_los[i], "");
                    set_label_if_diff(g_sh.weather_day_his[i], "");
                    set_label_if_diff(g_sh.weather_day_pops[i], "");
                    set_flag_if_diff(g_sh.weather_day_bar_bg[i], LV_OBJ_FLAG_HIDDEN, true);
                }
            }
        }
        return;
    }

    /* 3. Audio Deck dinamico (solo canali attivi, layout adattivo) */
    if (g_sh.active_screen == DP_SCREEN_AUDIO) {
        int target_cnt = (m && m->valid && m->audio_cnt > 0) ? m->audio_cnt : 1;
        if (target_cnt > DP_AUDIO_MAX_CH) target_cnt = DP_AUDIO_MAX_CH;
        if (g_sh.audio_visible_cnt != target_cnt) {
            layout_audio_cards(target_cnt);
        }

        if (m && m->valid && m->audio_cnt > 0) {
            for (int i = 0; i < DP_AUDIO_MAX_CH; i++) {
                if (i < m->audio_cnt) {
                    const dp_audio_ch_t *ch = &m->audio_ch[i];
                    bool was_active = g_sh.audio_active[i];
                    bool was_muted  = g_sh.audio_muted[i];

                    g_sh.audio_active[i] = true;
                    snprintf(g_sh.audio_ids[i], sizeof(g_sh.audio_ids[i]), "%s", ch->id);
                    const char *cname = ch->name[0] ? ch->name : "App";
                    set_label_if_diff(g_sh.audio_names[i], cname);
                    char init_ch[2] = {(char)toupper((unsigned char)cname[0]), '\0'};
                    set_label_if_diff(g_sh.audio_badge_lbls[i], init_ch);

                    if (!lv_obj_has_state(g_sh.audio_sliders[i], LV_STATE_PRESSED) &&
                        now_ms >= g_sh.audio_lock_ms[i]) {
                        set_slider_if_diff(g_sh.audio_sliders[i], ch->vol);
                        g_sh.audio_muted[i] = ch->mute;
                        if (ch->mute) {
                            set_label_if_diff(g_sh.audio_vals[i], dp_tr(STR_AUDIO_MUTE_LBL));
                        } else {
                            snprintf(buf, sizeof(buf), "%d%%", ch->vol);
                            set_label_if_diff(g_sh.audio_vals[i], buf);
                        }
                    }

                    if (!was_active || was_muted != g_sh.audio_muted[i]) {
                        refresh_audio_channel_style(i, p);
                    }
                } else {
                    g_sh.audio_active[i] = false;
                    g_sh.audio_ids[i][0] = '\0';
                }
            }
        } else {
            g_sh.audio_active[0] = true;
            snprintf(g_sh.audio_ids[0], sizeof(g_sh.audio_ids[0]), "master");
            set_label_if_diff(g_sh.audio_names[0], "Master");
            set_label_if_diff(g_sh.audio_badge_lbls[0], "M");
            for (int i = 1; i < DP_AUDIO_MAX_CH; i++) {
                g_sh.audio_active[i] = false;
                g_sh.audio_ids[i][0] = '\0';
            }
        }
        return;
    }

    /* 4. Shortcuts dinamici dal PC con icone A8 */
    if (g_sh.active_screen == DP_SCREEN_SHORTCUTS) {
        if (m && m->valid && m->shortcut_cnt > 0) {
            for (int i = 0; i < DP_SHORTCUT_MAX && i < m->shortcut_cnt; i++) {
                snprintf(g_sh.sc_ids[i], sizeof(g_sh.sc_ids[i]), "%s", m->shortcuts[i].id);
                set_label_if_diff(g_sh.sc_titles[i], m->shortcuts[i].title);
                set_label_if_diff(g_sh.sc_subs[i], m->shortcuts[i].sub);
                bool icon_changed = strcmp(g_sh.sc_icon_names[i], m->shortcuts[i].icon) != 0 ||
                                    g_sh.sc_active[i] != m->shortcuts[i].active;
                snprintf(g_sh.sc_icon_names[i], sizeof(g_sh.sc_icon_names[i]), "%s",
                         m->shortcuts[i].icon[0] ? m->shortcuts[i].icon : "globe");
                g_sh.sc_active[i] = m->shortcuts[i].active;
                if (icon_changed) {
                    refresh_shortcut_tile_style(i, p);
                }
            }
        }
        return;
    }

    /* 5. Riepilogo laterale dell'Orologio Ambient */
    if (g_sh.active_screen == DP_SCREEN_AMBIENT) {
        if (m && m->valid && m->has_weather) {
            snprintf(buf, sizeof(buf), "%.0f°", m->weather_temp);
            set_label_if_diff(g_sh.amb_wx_temp, buf);
            set_img_if_diff(g_sh.amb_wx_icon, weather_icon_for(m->weather_code, m->weather_is_night, false));
            snprintf(buf, sizeof(buf), "%s · min %.0f°", dp_wmo_desc(m->weather_code), m->weather_lo);
            set_label_if_diff(g_sh.amb_wx_sub, buf);
        } else {
            set_label_if_diff(g_sh.amb_wx_temp, "—°");
            set_label_if_diff(g_sh.amb_wx_sub, "—");
        }
        if (m && m->valid && m->has_media && m->media_title[0]) {
            set_label_if_diff(g_sh.amb_med_title, m->media_title);
            set_label_if_diff(g_sh.amb_med_artist, m->media_artist[0] ? m->media_artist : m->media_app);
        } else {
            set_label_if_diff(g_sh.amb_med_title, "—");
            set_label_if_diff(g_sh.amb_med_artist, "");
        }
        if (m && m->valid) {
            if (m->has_gpu && m->has_gpu_temp && m->has_cpu_temp) {
                snprintf(buf, sizeof(buf), "CPU %.0f° · GPU %.0f°", m->cpu_temp, m->gpu_temp);
            } else if (m->has_gpu && m->has_gpu_temp) {
                snprintf(buf, sizeof(buf), "CPU %.0f%% · GPU %.0f°", m->cpu_load, m->gpu_temp);
            } else {
                snprintf(buf, sizeof(buf), "CPU %.0f%% · RAM %.0f%%", m->cpu_load, m->ram_used_pct);
            }
            set_label_if_diff(g_sh.amb_pc_val, buf);
        } else {
            set_label_if_diff(g_sh.amb_pc_val, "—");
        }
    }
}

static void refresh_diagnostics_labels(void)
{
    const dp_settings_t *cfg = dp_settings_get();
    float soc_t = dp_read_board_soc_temp_c();
    char b1[96], b2[160];

    if (soc_t >= 0.0f) {
        snprintf(b1, sizeof(b1), "STM32MP157F-DK2 · SoC %.1f°C · 800×480", soc_t);
    } else {
        snprintf(b1, sizeof(b1),
                 (cfg->lang == DP_LANG_EN)
                     ? "Target: Win32 Simulator · 800×480 (LVGL 9.2)"
                     : "Target: Simulatore Win32 · 800×480 (LVGL 9.2)");
    }
    set_label_if_diff(g_sh.set_lbl_diag1, b1);

    const char *tok_tag = cfg->lan_token[0] ? " · Token ON" : "";
    if (g_sh.connected && g_sh.last_metrics.host[0]) {
        snprintf(b2, sizeof(b2),
                 (cfg->lang == DP_LANG_EN)
                     ? "TCP :7777 (%s) · Rust Agent%s"
                     : "TCP :7777 (%s) · Agent Rust%s",
                 g_sh.last_metrics.host, tok_tag);
    } else {
        snprintf(b2, sizeof(b2),
                 (cfg->lang == DP_LANG_EN)
                     ? "TCP/UDP :7777 Waiting · Saved in desk_panel.cfg%s"
                     : "TCP/UDP :7777 In attesa · desk_panel.cfg%s",
                 tok_tag);
    }
    set_label_if_diff(g_sh.set_lbl_diag2, b2);
}

static void refresh_dock_theme(const dp_palette_t *p)
{
    dp_style_glass_panel(g_sh.dock, p, 28);

    for (int i = 0; i < DP_DOCK_COUNT; i++) {
        bool active = (g_sh.active_screen == k_dock_screens[i]) ||
                      (k_dock_screens[i] == DP_SCREEN_HOME && g_sh.active_screen == DP_SCREEN_DETAIL);
        if (active) {
            lv_obj_set_style_bg_color(g_sh.dock_pills[i], p->acc, 0);
            lv_obj_set_style_bg_opa(g_sh.dock_pills[i], LV_OPA_COVER, 0);
            tint_img(g_sh.dock_imgs[i], p->on_acc);
        } else {
            lv_obj_set_style_bg_opa(g_sh.dock_pills[i], LV_OPA_TRANSP, 0);
            tint_img(g_sh.dock_imgs[i], p->mute);
        }
    }
}

static void style_horiz_slider(lv_obj_t *sl, const dp_palette_t *p)
{
    lv_obj_set_style_bg_color(sl, p->line_color, LV_PART_MAIN);
    lv_obj_set_style_bg_opa(sl, p->line_opa, LV_PART_MAIN);
    lv_obj_set_style_radius(sl, LV_RADIUS_CIRCLE, LV_PART_MAIN);
    lv_obj_set_style_bg_color(sl, p->acc, LV_PART_INDICATOR);
    lv_obj_set_style_radius(sl, LV_RADIUS_CIRCLE, LV_PART_INDICATOR);
    lv_obj_set_style_bg_color(sl, p->acc, LV_PART_KNOB);
    lv_obj_set_style_radius(sl, LV_RADIUS_CIRCLE, LV_PART_KNOB);
    lv_obj_set_style_pad_all(sl, 4, LV_PART_KNOB);
    lv_obj_set_style_border_width(sl, 2, LV_PART_KNOB);
    lv_obj_set_style_border_color(sl, p->on_acc, LV_PART_KNOB);
}

static void refresh_settings_theme(const dp_palette_t *p)
{
    const dp_settings_t *cfg = dp_settings_get();

    dp_style_glass_panel(g_sh.set_left_card,  p, 22);
    dp_style_glass_panel(g_sh.set_right_card, p, 22);

    dp_style_section_label(g_sh.set_lbl_app_hdr,  p);
    dp_style_section_label(g_sh.set_lbl_sys_hdr,  p);
    dp_style_section_label(g_sh.set_lbl_diag_hdr, p);

    lv_obj_set_style_text_color(g_sh.set_lbl_theme,      p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_lang,       p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_accent,     p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_accent_val, p->acc,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_bright,     p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_bright_val, p->mute, 0);
    lv_obj_set_style_text_color(g_sh.set_lbl_amb,        p->ink,  0);

    lv_obj_set_style_text_color(g_sh.set_lbl_city,       p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_city_val,   p->acc,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_warn,       p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_intv,       p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_pawnio,     p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_pawnio_sub, p->mute, 0);
    lv_obj_set_style_text_color(g_sh.set_lbl_user1,      p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_diag1,      p->ink,  0);
    lv_obj_set_style_text_color(g_sh.set_lbl_diag2,      p->mute, 0);

    lv_obj_set_style_bg_color(g_sh.set_sys_divider, p->line_color, 0);
    lv_obj_set_style_bg_opa(g_sh.set_sys_divider, p->line_opa, 0);

    style_choice_pill(g_sh.set_btn_theme[0], g_sh.set_lbl_theme_opt[0], cfg->theme_mode == 0, p);
    style_choice_pill(g_sh.set_btn_theme[1], g_sh.set_lbl_theme_opt[1], cfg->theme_mode == 1, p);
    style_choice_pill(g_sh.set_btn_theme[2], g_sh.set_lbl_theme_opt[2], cfg->theme_mode == 2, p);

    style_choice_pill(g_sh.set_btn_lang[0], g_sh.set_lbl_lang_opt[0], cfg->lang == 0, p);
    style_choice_pill(g_sh.set_btn_lang[1], g_sh.set_lbl_lang_opt[1], cfg->lang == 1, p);

    lv_label_set_text(g_sh.set_lbl_accent_val, dp_accent_name(cfg->accent));
    for (int i = 0; i < DP_ACCENT_COUNT; i++) {
        lv_color_t sw = dp_theme_swatch_color((dp_accent_id_t)i, p->mode);
        lv_obj_set_style_bg_color(g_sh.set_swatch_circle[i], sw, 0);
        if (cfg->accent == i) {
            lv_obj_set_style_border_width(g_sh.set_swatch_circle[i], 3, 0);
            lv_obj_set_style_border_color(g_sh.set_swatch_circle[i], p->ink, 0);
            lv_obj_set_size(g_sh.set_swatch_circle[i], 36, 36);
        } else {
            lv_obj_set_style_border_width(g_sh.set_swatch_circle[i], 1, 0);
            lv_obj_set_style_border_color(g_sh.set_swatch_circle[i], p->edge_color, 0);
            lv_obj_set_size(g_sh.set_swatch_circle[i], 30, 30);
        }
    }

    style_horiz_slider(g_sh.set_slider_bright, p);

    for (int i = 0; i < 4; i++) {
        style_choice_pill(g_sh.set_btn_amb[i], g_sh.set_lbl_amb_opt[i], cfg->auto_ambient == i, p);
    }

    style_choice_pill(g_sh.set_btn_city_web, g_sh.set_lbl_city_web, false, p);

    static const int wvals[3] = {75, 80, 85};
    for (int i = 0; i < 3; i++) {
        style_choice_pill(g_sh.set_btn_warn[i], g_sh.set_lbl_warn_opt[i], cfg->warn_temp_c == wvals[i], p);
        style_choice_pill(g_sh.set_btn_intv[i], g_sh.set_lbl_intv_opt[i], cfg->interval_idx == i, p);
    }

    lv_label_set_text(g_sh.set_lbl_pawnio_val, cfg->cpu_temp_opt ? "ON" : "OFF");
    style_choice_pill(g_sh.set_btn_pawnio, g_sh.set_lbl_pawnio_val, cfg->cpu_temp_opt, p);
    style_choice_pill(g_sh.set_btn_user1[0], g_sh.set_lbl_user1_opt[0], !cfg->user1_mic, p);
    style_choice_pill(g_sh.set_btn_user1[1], g_sh.set_lbl_user1_opt[1], cfg->user1_mic, p);
    style_choice_pill(g_sh.set_btn_flip, g_sh.set_lbl_flip, cfg->flip_180, p);

    refresh_diagnostics_labels();
}

static void refresh_secondary_views_theme(const dp_palette_t *p)
{
    /* Musica + Volume */
    dp_style_glass_panel(g_sh.music_card, p, 22);
    lv_obj_set_style_bg_color(g_sh.music_art, p->acc_soft, 0);
    lv_obj_set_style_bg_opa(g_sh.music_art, p->acc_soft_opa, 0);
    tint_img(g_sh.music_art_img, p->acc);
    dp_style_section_label(g_sh.music_hdr, p);
    lv_obj_set_style_text_color(g_sh.music_title,  p->ink,  0);
    lv_obj_set_style_text_color(g_sh.music_artist, p->mute, 0);
    style_horiz_slider(g_sh.music_bar, p);
    lv_obj_set_style_pad_all(g_sh.music_bar, 3, LV_PART_KNOB);
    lv_obj_set_style_border_width(g_sh.music_bar, 1, LV_PART_KNOB);
    lv_obj_set_style_border_color(g_sh.music_bar, lv_color_white(), LV_PART_KNOB);
    lv_obj_set_style_text_color(g_sh.music_t_cur, p->mute, 0);
    lv_obj_set_style_text_color(g_sh.music_t_end, p->mute, 0);
    tint_img(g_sh.music_prev_img, p->ink);
    lv_obj_set_style_bg_color(g_sh.music_play_bg, p->acc, 0);
    lv_obj_set_style_bg_opa(g_sh.music_play_bg, LV_OPA_COVER, 0);
    tint_img(g_sh.music_play_img, p->on_acc);
    tint_img(g_sh.music_next_img, p->ink);

    dp_style_glass_panel(g_sh.music_vol_card, p, 22);
    dp_style_section_label(g_sh.music_vol_hdr, p);
    lv_obj_set_style_text_color(g_sh.music_vol_val, p->ink, 0);
    lv_obj_set_style_text_color(g_sh.music_vol_pct, p->mute, 0);
    lv_obj_set_style_text_color(g_sh.music_vol_minus_lbl, p->ink, 0);
    lv_obj_set_style_text_color(g_sh.music_vol_plus_lbl, p->ink, 0);
    style_horiz_slider(g_sh.music_vol_slider, p);
    refresh_music_vol_style(p);

    /* Meteo */
    dp_style_glass_panel(g_sh.weather_main, p, 22);
    dp_style_glass_panel(g_sh.weather_hourly_card, p, 22);
    dp_style_glass_panel(g_sh.weather_days, p, 22);
    dp_style_section_label(g_sh.weather_hdr, p);
    dp_style_section_label(g_sh.weather_hourly_hdr, p);
    dp_style_section_label(g_sh.weather_days_hdr, p);
    lv_obj_set_style_text_color(g_sh.weather_temp, p->ink,  0);
    lv_obj_set_style_text_color(g_sh.weather_desc, p->ink,  0);
    lv_obj_set_style_text_color(g_sh.weather_sub,  p->mute, 0);
    for (int i = 0; i < 4; i++) {
        lv_obj_set_style_bg_color(g_sh.weather_tiles[i], p->line_color, 0);
        lv_obj_set_style_bg_opa(g_sh.weather_tiles[i], (p->mode == DP_THEME_DARK) ? 26 : 18, 0);
        dp_style_section_label(g_sh.weather_tile_hdrs[i], p);
        lv_obj_set_style_text_letter_space(g_sh.weather_tile_hdrs[i], 0, 0);
        lv_obj_set_style_text_color(g_sh.weather_tile_vals[i], p->ink, 0);
    }
    for (int i = 0; i < DP_WEATHER_MAX_HOURS; i++) {
        lv_obj_set_style_text_color(g_sh.weather_hr_time[i], p->mute, 0);
        lv_obj_set_style_text_color(g_sh.weather_hr_temp[i], p->ink, 0);
    }
    for (int i = 0; i < DP_WEATHER_MAX_DAYS; i++) {
        lv_obj_set_style_text_color(g_sh.weather_day_lbls[i], p->ink,  0);
        lv_obj_set_style_text_color(g_sh.weather_day_los[i],  p->mute, 0);
        lv_obj_set_style_text_color(g_sh.weather_day_his[i],  p->ink,  0);
        lv_obj_set_style_text_color(g_sh.weather_day_pops[i], p->acc,  0);
        lv_obj_set_style_bg_color(g_sh.weather_day_bar_bg[i], p->line_color, 0);
        lv_obj_set_style_bg_opa(g_sh.weather_day_bar_bg[i], p->line_opa, 0);
        lv_obj_set_style_bg_color(g_sh.weather_day_bar_fg[i], p->acc, 0);
    }

    /* Shortcuts con icone A8 e feedback di pressione */
    lv_obj_set_style_text_color(g_sh.sc_hdr, p->ink, 0);
    dp_style_glass_panel(g_sh.sc_btn_web, p, 20);
    lv_obj_set_style_text_color(g_sh.sc_lbl_web, p->acc, 0);
    for (int i = 0; i < DP_SHORTCUT_MAX; i++) {
        refresh_shortcut_tile_style(i, p);
    }

    /* Audio deck (fader verticali a pillola senza pomello esterno) */
    lv_obj_set_style_text_color(g_sh.audio_hdr, p->ink, 0);
    for (int i = 0; i < DP_AUDIO_MAX_CH; i++) {
        dp_style_glass_panel(g_sh.audio_cards[i], p, 22);
        lv_obj_set_style_text_color(g_sh.audio_names[i], p->ink, 0);
        lv_obj_set_style_text_font(g_sh.audio_vals[i], dp_theme_fonts()->reg_12, 0);

        lv_obj_t *sl = g_sh.audio_sliders[i];
        lv_obj_set_style_bg_color(sl, p->line_color, LV_PART_MAIN);
        lv_obj_set_style_bg_opa(sl, p->line_opa, LV_PART_MAIN);
        lv_obj_set_style_radius(sl, 16, LV_PART_MAIN);
        lv_obj_set_style_radius(sl, 16, LV_PART_INDICATOR);
        lv_obj_set_style_bg_opa(sl, LV_OPA_TRANSP, LV_PART_KNOB);
        lv_obj_set_style_border_width(sl, 0, LV_PART_KNOB);
        lv_obj_set_style_pad_all(sl, 0, LV_PART_KNOB);

        refresh_audio_channel_style(i, p);
    }

    /* Ambient clock */
    const dp_palette_t *pd = dp_theme_palette_for(DP_THEME_DARK);
    lv_obj_set_style_text_color(g_sh.amb_time, pd->ink,  0);
    lv_obj_set_style_text_color(g_sh.amb_date, pd->mute, 0);
    lv_obj_set_style_bg_color(g_sh.amb_div, pd->line_color, 0);
    lv_obj_set_style_bg_opa(g_sh.amb_div, pd->line_opa, 0);
    dp_style_section_label(g_sh.amb_wx_hdr, pd);
    tint_img(g_sh.amb_wx_icon, pd->acc);
    lv_obj_set_style_text_color(g_sh.amb_wx_temp, pd->ink, 0);
    lv_obj_set_style_text_color(g_sh.amb_wx_sub, pd->mute, 0);
    dp_style_section_label(g_sh.amb_med_hdr, pd);
    lv_obj_set_style_text_color(g_sh.amb_med_title, pd->ink, 0);
    lv_obj_set_style_text_color(g_sh.amb_med_artist, pd->mute, 0);
    dp_style_section_label(g_sh.amb_pc_hdr, pd);
    lv_obj_set_style_text_color(g_sh.amb_pc_val, pd->ink, 0);
    dp_style_glass_panel(g_sh.amb_back_btn, pd, 20);
    lv_obj_set_style_text_color(g_sh.amb_back_lbl, pd->ink, 0);

    refresh_settings_theme(p);

    /* Dettaglio 60 secondi CPU / GPU */
    if (g_sh.det_left_card) {
        dp_style_glass_panel(g_sh.det_left_card,  p, 22);
        dp_style_glass_panel(g_sh.det_right_card, p, 22);
        dp_style_section_label(g_sh.det_hdr,       p);
        dp_style_section_label(g_sh.det_right_hdr, p);
        style_choice_pill(g_sh.det_back_btn, g_sh.det_back_lbl, false, p);

        lv_obj_set_style_text_color(g_sh.det_big_val,   p->ink,  0);
        lv_obj_set_style_text_color(g_sh.det_big_temp,  p->ink,  0);
        lv_obj_set_style_text_color(g_sh.det_sub_stats, p->mute, 0);

        lv_obj_set_style_bg_color(g_sh.det_chart, p->acc_soft, LV_PART_MAIN);
        lv_obj_set_style_bg_opa(g_sh.det_chart, (p->mode == DP_THEME_DARK) ? 20 : 18, LV_PART_MAIN);
        lv_obj_set_style_border_width(g_sh.det_chart, 1, LV_PART_MAIN);
        lv_obj_set_style_border_color(g_sh.det_chart, p->line_color, LV_PART_MAIN);
        lv_obj_set_style_border_opa(g_sh.det_chart, p->line_opa, LV_PART_MAIN);
        lv_obj_set_style_line_color(g_sh.det_chart, p->line_color, LV_PART_MAIN);
        lv_obj_set_style_line_opa(g_sh.det_chart, p->line_opa, LV_PART_MAIN);

        lv_chart_set_series_color(g_sh.det_chart, g_sh.det_ser_load, p->acc);
        lv_chart_set_series_color(g_sh.det_chart, g_sh.det_ser_temp, p->warm);

        lv_obj_set_style_text_color(g_sh.det_lbl_t60,  p->mute, 0);
        lv_obj_set_style_text_color(g_sh.det_lbl_t0,   p->mute, 0);
        lv_obj_set_style_bg_color(g_sh.det_leg_dot1,   p->acc,  0);
        lv_obj_set_style_text_color(g_sh.det_leg_lbl1, p->ink,  0);
        lv_obj_set_style_bg_color(g_sh.det_leg_dot2,   p->warm, 0);
        lv_obj_set_style_text_color(g_sh.det_leg_lbl2, p->ink,  0);

        for (int i = 0; i < DP_UI_MAX_THREADS; i++) {
            dp_style_section_label(g_sh.det_thr_names[i], p);
            lv_obj_set_style_text_color(g_sh.det_thr_vals[i], p->ink, 0);
            lv_obj_set_style_bg_color(g_sh.det_thr_bars[i], p->line_color, LV_PART_MAIN);
            lv_obj_set_style_bg_opa(g_sh.det_thr_bars[i], p->line_opa, LV_PART_MAIN);
            lv_obj_set_style_bg_color(g_sh.det_thr_bars[i], p->acc, LV_PART_INDICATOR);
        }
        for (int i = 0; i < DP_GPU_TELEM_ROWS; i++) {
            dp_style_section_label(g_sh.det_gpu_names[i], p);
            lv_obj_set_style_text_color(g_sh.det_gpu_vals[i], p->ink, 0);
            lv_obj_set_style_bg_color(g_sh.det_gpu_bars[i], p->line_color, LV_PART_MAIN);
            lv_obj_set_style_bg_opa(g_sh.det_gpu_bars[i], p->line_opa, LV_PART_MAIN);
            lv_obj_set_style_bg_color(g_sh.det_gpu_bars[i], p->acc, LV_PART_INDICATOR);
        }
        lv_obj_set_style_bg_color(g_sh.det_proc_div, p->line_color, 0);
        lv_obj_set_style_bg_opa(g_sh.det_proc_div, p->line_opa, 0);
        dp_style_section_label(g_sh.det_proc_hdr, p);
        for (int i = 0; i < DP_PROC_MAX; i++) {
            lv_obj_set_style_text_color(g_sh.det_proc_names[i], p->ink, 0);
            lv_obj_set_style_text_color(g_sh.det_proc_vals[i], p->acc, 0);
        }
        refresh_detail_view(true);
    }

    /* Gaming + RivaTuner */
    if (g_sh.gam_left_card) {
        dp_style_glass_panel(g_sh.gam_left_card, p, 22);
        dp_style_glass_panel(g_sh.gam_gpu_card, p, 22);
        dp_style_glass_panel(g_sh.gam_cpu_card, p, 22);
        dp_style_section_label(g_sh.gam_hdr, p);
        lv_obj_set_style_text_color(g_sh.gam_dur, p->mute, 0);
        lv_obj_set_style_text_color(g_sh.gam_fps, p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gam_fps_unit, p->mute, 0);
        lv_obj_set_style_text_color(g_sh.gam_sub_msg, p->mute, 0);
        for (int i = 0; i < 3; i++) {
            dp_style_section_label(g_sh.gam_stat_hdr[i], p);
            lv_obj_set_style_text_color(g_sh.gam_stat_val[i], p->ink, 0);
        }
        lv_obj_set_style_bg_color(g_sh.gam_chart_div, p->line_color, 0);
        lv_obj_set_style_bg_opa(g_sh.gam_chart_div, p->line_opa, 0);
        lv_obj_set_style_text_color(g_sh.gam_chart_hdr, p->mute, 0);
        lv_obj_set_style_text_color(g_sh.gam_chart_src, p->mute, 0);
        lv_obj_set_style_bg_color(g_sh.gam_chart, p->acc_soft, LV_PART_MAIN);
        lv_obj_set_style_bg_opa(g_sh.gam_chart, (p->mode == DP_THEME_DARK) ? 20 : 18, LV_PART_MAIN);
        lv_obj_set_style_border_width(g_sh.gam_chart, 1, LV_PART_MAIN);
        lv_obj_set_style_border_color(g_sh.gam_chart, p->line_color, LV_PART_MAIN);
        lv_obj_set_style_border_opa(g_sh.gam_chart, p->line_opa, LV_PART_MAIN);
        lv_obj_set_style_line_color(g_sh.gam_chart, p->line_color, LV_PART_MAIN);
        lv_obj_set_style_line_opa(g_sh.gam_chart, p->line_opa, LV_PART_MAIN);
        lv_chart_set_series_color(g_sh.gam_chart, g_sh.gam_ser_ft, p->acc);

        dp_style_section_label(g_sh.gam_gpu_hdr, p);
        lv_obj_set_style_text_color(g_sh.gam_gpu_load, p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gam_gpu_sub, p->mute, 0);
        lv_obj_set_style_text_color(g_sh.gam_gpu_vram_lbl, p->mute, 0);
        lv_obj_set_style_text_color(g_sh.gam_gpu_vram, p->ink, 0);
        lv_obj_set_style_bg_color(g_sh.gam_gpu_bar, p->line_color, LV_PART_MAIN);
        lv_obj_set_style_bg_opa(g_sh.gam_gpu_bar, p->line_opa, LV_PART_MAIN);

        dp_style_section_label(g_sh.gam_cpu_hdr, p);
        lv_obj_set_style_text_color(g_sh.gam_cpu_load, p->ink, 0);
        lv_obj_set_style_text_color(g_sh.gam_cpu_ram, p->mute, 0);
        lv_obj_set_style_text_color(g_sh.gam_cpu_ping_lbl, p->mute, 0);
        lv_obj_set_style_text_color(g_sh.gam_cpu_ping, p->ink, 0);
        lv_obj_set_style_bg_color(g_sh.gam_cpu_bar, p->line_color, LV_PART_MAIN);
        lv_obj_set_style_bg_opa(g_sh.gam_cpu_bar, p->line_opa, LV_PART_MAIN);
        refresh_gaming_view(true);
    }
    reset_shell_view_caches();
}

static void update_clocks_now(void)
{
    struct tm *lt = get_effective_tm();
    if (!lt) {
        return;
    }
    dp_ui_home_update_clock(lt->tm_hour, lt->tm_min, lt->tm_wday, lt->tm_mday, lt->tm_mon);

    char buf[64];
    snprintf(buf, sizeof(buf), "%02d:%02d", lt->tm_hour, lt->tm_min);
    if (strcmp(lv_label_get_text(g_sh.amb_time), buf) != 0) {
        lv_label_set_text(g_sh.amb_time, buf);
    }

    dp_format_date(buf, sizeof(buf), lt->tm_wday, lt->tm_mday, lt->tm_mon);
    if (strcmp(lv_label_get_text(g_sh.amb_date), buf) != 0) {
        lv_label_set_text(g_sh.amb_date, buf);
    }
}

static void refresh_all_i18n(void)
{
    dp_ui_home_refresh_i18n();

    lv_label_set_text(g_sh.weather_hourly_hdr, dp_tr(STR_WEATHER_HOURLY_HDR));
    lv_label_set_text(g_sh.weather_days_hdr,   dp_tr(STR_WEATHER_5DAYS_HDR));
    lv_label_set_text(g_sh.sc_lbl_web,         dp_tr(STR_SHORTCUTS_EDIT));
    lv_label_set_text(g_sh.audio_hdr,          dp_tr(STR_AUDIO_DECK_HDR));
    lv_label_set_text(g_sh.amb_wx_hdr,         dp_tr(STR_AMBIENT_WEATHER));
    lv_label_set_text(g_sh.amb_med_hdr,        dp_tr(STR_AMBIENT_PLAYING));
    lv_label_set_text(g_sh.amb_pc_hdr,         dp_tr(STR_AMBIENT_PC));
    lv_label_set_text(g_sh.amb_back_lbl,       dp_tr(STR_BACK_TO_HOME));

    lv_label_set_text(g_sh.set_lbl_app_hdr,      dp_tr(STR_SET_APPEARANCE_HDR));
    lv_label_set_text(g_sh.set_lbl_theme,        dp_tr(STR_SET_THEME));
    lv_label_set_text(g_sh.set_lbl_theme_opt[0], dp_tr(STR_SET_LIGHT));
    lv_label_set_text(g_sh.set_lbl_theme_opt[1], dp_tr(STR_SET_DARK));
    lv_label_set_text(g_sh.set_lbl_theme_opt[2], dp_tr(STR_SET_AUTO));
    lv_label_set_text(g_sh.set_lbl_lang,         dp_tr(STR_SET_LANG));
    lv_label_set_text(g_sh.set_lbl_accent,       dp_tr(STR_SET_ACCENT));
    lv_label_set_text(g_sh.set_lbl_bright,       dp_tr(STR_SET_BRIGHTNESS));
    lv_label_set_text(g_sh.set_lbl_amb,          dp_tr(STR_SET_AUTO_AMBIENT));
    lv_label_set_text(g_sh.set_lbl_amb_opt[0],   dp_tr(STR_SET_AMB_NEVER));
    lv_label_set_text(g_sh.set_lbl_amb_opt[3],   dp_tr(STR_SET_AMB_NOPC));

    lv_label_set_text(g_sh.set_lbl_sys_hdr,      dp_tr(STR_SET_SYSTEM_HDR));
    lv_label_set_text(g_sh.set_lbl_city,         dp_tr(STR_SET_CITY));
    lv_label_set_text(g_sh.set_lbl_city_web,     dp_tr(STR_OPEN_PC_CFG));
    lv_label_set_text(g_sh.set_lbl_warn,         dp_tr(STR_SET_WARN_TEMP));
    lv_label_set_text(g_sh.set_lbl_intv,         dp_tr(STR_SET_INTERVAL));
    lv_label_set_text(g_sh.set_lbl_pawnio,       dp_tr(STR_SET_PAWNIO));
    lv_label_set_text(g_sh.set_lbl_pawnio_sub,   dp_tr(STR_SET_PAWNIO_NOTE));
    lv_label_set_text(g_sh.set_lbl_user1,        dp_tr(STR_SET_USER1));
    lv_label_set_text(g_sh.set_lbl_user1_opt[0], dp_tr(STR_SET_USER1_MASTER));
    lv_label_set_text(g_sh.set_lbl_user1_opt[1], dp_tr(STR_SET_USER1_MIC));
    lv_label_set_text(g_sh.set_lbl_flip,         dp_tr(STR_SET_FLIP_180));

    if (g_sh.det_back_lbl) {
        set_label_if_diff(g_sh.det_back_lbl, dp_tr(STR_BACK_SHORT));
        set_label_if_diff(g_sh.det_leg_lbl1, dp_tr(STR_DETAIL_LOAD_LEG));
        set_label_if_diff(g_sh.det_leg_lbl2, dp_tr(STR_DETAIL_TEMP_LEG));
        set_label_if_diff(g_sh.det_proc_hdr, dp_tr(STR_DETAIL_PROCS_HDR));
        refresh_detail_view(true);
    }
    if (g_sh.gam_left_card) {
        set_label_if_diff(g_sh.gam_stat_hdr[0], dp_tr(STR_GAMING_LOW1));
        set_label_if_diff(g_sh.gam_stat_hdr[2], dp_tr(STR_GAMING_FRAMETIME));
        set_label_if_diff(g_sh.gam_chart_hdr, dp_tr(STR_GAMING_CHART_HDR));
        refresh_gaming_view(true);
    }
    if (g_sh.gsum_card && !lv_obj_has_flag(g_sh.gsum_card, LV_OBJ_FLAG_HIDDEN)) {
        refresh_gaming_summary_view();
    }
    if (g_sh.ntf_visible && g_sh.ntf_card) {
        refresh_notify_banner_view();
    }

    update_clocks_now();
    if (g_sh.active_screen == DP_SCREEN_HOME) {
        dp_ui_home_update_metrics(&g_sh.last_metrics, home_is_live(), home_is_demo());
    } else {
        update_live_views(&g_sh.last_metrics);
    }
}

static void apply_current_theme(void)
{
    const dp_palette_t *p = dp_theme_palette();
    bool is_ambient = (g_sh.active_screen == DP_SCREEN_AMBIENT);
    dp_theme_mode_t bg_mode = is_ambient ? DP_THEME_DARK : p->mode;

    set_img_if_diff(g_sh.bg_img, dp_theme_bg_image(bg_mode));
    dp_ui_home_apply_theme(p);
    refresh_secondary_views_theme(p);
    refresh_dock_theme(p);
    if (g_sh.gsum_card && !lv_obj_has_flag(g_sh.gsum_card, LV_OBJ_FLAG_HIDDEN)) {
        refresh_gaming_summary_view();
    }
    if (g_sh.ntf_visible && g_sh.ntf_card) {
        refresh_notify_banner_view();
    }
    if (g_sh.active_screen == DP_SCREEN_HOME) {
        dp_ui_home_update_metrics(&g_sh.last_metrics, home_is_live(), home_is_demo());
    } else if (g_sh.active_screen == DP_SCREEN_DETAIL) {
        refresh_detail_view(true);
    } else if (g_sh.active_screen == DP_SCREEN_GAMING) {
        refresh_gaming_view(true);
    } else {
        update_live_views(&g_sh.last_metrics);
    }
}

static void generate_demo_sample(dp_metrics_t *m)
{
    float t = (float)lv_tick_get() * 0.001f;
    memset(m, 0, sizeof(*m));
    m->version           = 1;
    snprintf(m->host, sizeof(m->host), "DEMO");
    m->cpu_load          = 24.0f + 12.0f * sinf(t * 0.9f);
    m->cpu_freq_mhz      = 4150;
    m->cpu_temp          = 54.0f + 4.0f * sinf(t * 0.4f);
    m->has_cpu_freq      = true;
    m->has_cpu_temp      = true;
    m->cpu_core_cnt      = 12;
    for (int i = 0; i < 12; i++) {
        float c = 18.0f + 26.0f * (0.5f + 0.5f * sinf(t * (0.7f + 0.12f * (float)i) + (float)i));
        if (i == 2) c += 36.0f; /* Simula thread principale di gioco piu' carico */
        if (c > 98.0f) c = 98.0f;
        m->cpu_cores[i] = (uint8_t)(c + 0.5f);
    }

    m->ram_used_gb       = 10.4f;
    m->ram_total_gb      = 16.0f;
    m->ram_used_pct      = 65.0f;

    m->has_gpu           = true;
    snprintf(m->gpu_name, sizeof(m->gpu_name), "NVIDIA GeForce RTX 2070");
    m->gpu_load          = 42.0f + 18.0f * cosf(t * 0.7f);
    m->gpu_temp          = 61.0f + 3.0f * sinf(t * 0.5f);
    m->gpu_vram_used_mb  = 3120;
    m->gpu_vram_total_mb = 8192;
    m->gpu_power_w       = 118.0f + 15.0f * sinf(t * 0.8f);
    m->gpu_fan_pct       = 44;
    m->gpu_clock_mhz     = 1815;
    m->has_gpu_temp      = true;
    m->has_gpu_power     = true;
    m->has_gpu_fan       = true;
    m->has_gpu_clock     = true;

    m->net_down_kbps     = 3400.0f + 900.0f * sinf(t * 1.1f);
    m->net_up_kbps       = 145.0f + 40.0f * cosf(t * 1.3f);
    m->has_net_ping      = true;
    m->net_ping_ms       = 19 + (int)(3.0f * sinf(t * 0.6f));
    m->net_ping_loss     = false;

    m->has_media         = true;
    snprintf(m->media_app, sizeof(m->media_app), "Spotify");
    snprintf(m->media_title, sizeof(m->media_title), "Midnight City");
    snprintf(m->media_artist, sizeof(m->media_artist), "M83 · Hurry Up, We're Dreaming");
    m->media_playing     = true;
    m->media_pos_s       = 114 + ((int)t % 60);
    m->media_dur_s       = 243;
    m->media_art_id      = 0;
    m->has_media_art_rgb = true;
    m->media_art_rgb[0]  = 168;
    m->media_art_rgb[1]  = 78;
    m->media_art_rgb[2]  = 226;
    m->has_media_vol     = true;
    snprintf(m->media_vol_id, sizeof(m->media_vol_id), "spotify");
    snprintf(m->media_vol_name, sizeof(m->media_vol_name), "SPOTIFY");
    m->media_vol         = 78;
    m->media_mute        = false;

    m->disk_sys_used_pct = 37.0f;
    m->has_disk_sys      = true;

    m->has_weather       = true;
    snprintf(m->weather_city, sizeof(m->weather_city), "%s",
             dp_settings_city_name(dp_settings_get()->city_idx));
    m->weather_temp      = 18.0f;
    m->weather_feels     = 17.0f;
    m->has_weather_feels = true;
    m->weather_code      = 2;
    m->weather_is_night  = false;
    m->weather_hum       = 62;
    m->weather_wind_kmh  = 12.0f;
    snprintf(m->weather_wind_dir, sizeof(m->weather_wind_dir), "NE");
    m->weather_precip_pct = 10;
    snprintf(m->weather_sunrise, sizeof(m->weather_sunrise), "07:01");
    snprintf(m->weather_sunset, sizeof(m->weather_sunset), "16:45");
    m->weather_hi        = 19.0f;
    m->weather_lo        = 11.0f;
    static const int demo_hr_h[7] = {21, 0, 3, 6, 9, 12, 15};
    static const int demo_hr_t[7] = {18, 15, 13, 12, 14, 18, 19};
    static const int demo_hr_c[7] = {2, 1, 3, 3, 0, 0, 2};
    static const bool demo_hr_n[7] = {true, true, true, false, false, false, false};
    m->weather_hours_cnt = 7;
    for (int i = 0; i < 7; i++) {
        m->weather_hours[i].hour  = demo_hr_h[i];
        m->weather_hours[i].temp  = demo_hr_t[i];
        m->weather_hours[i].code  = demo_hr_c[i];
        m->weather_hours[i].night = demo_hr_n[i];
    }
    static const int demo_d_w[5] = {4, 5, 6, 0, 1};
    static const int demo_d_c[5] = {0, 3, 61, 61, 2};
    static const int demo_d_l[5] = {11, 10, 12, 11, 9};
    static const int demo_d_h[5] = {19, 18, 17, 16, 17};
    static const int demo_d_p[5] = {0, 15, 70, 55, 0};
    m->weather_days_cnt = 5;
    for (int i = 0; i < 5; i++) {
        m->weather_d_wday[i] = demo_d_w[i];
        m->weather_d_code[i] = demo_d_c[i];
        m->weather_d_lo[i]   = demo_d_l[i];
        m->weather_d_hi[i]   = demo_d_h[i];
        m->weather_d_pop[i]  = demo_d_p[i];
    }

    m->audio_cnt = 5;
    static const char *const demo_aid[5]  = {"master", "spotify", "chrome", "discord", "system"};
    static const char *const demo_anam[5] = {"Master", "Spotify", "Chrome", "Discord", "Sistema"};
    static const int demo_avol[5]         = {62, 80, 45, 70, 55};
    for (int i = 0; i < 5; i++) {
        snprintf(m->audio_ch[i].id, sizeof(m->audio_ch[i].id), "%s", demo_aid[i]);
        snprintf(m->audio_ch[i].name, sizeof(m->audio_ch[i].name), "%s", demo_anam[i]);
        m->audio_ch[i].vol  = demo_avol[i];
        m->audio_ch[i].mute = (i == 4);
    }

    m->gaming.valid     = true;
    m->gaming.active    = true;
    m->gaming.rtss      = true;
    snprintf(m->gaming.name, sizeof(m->gaming.name), "Cyberpunk 2077");
    m->gaming.session_s = 4320;
    m->gaming.fps       = 144 + (int)(4.0f * sinf(t * 1.4f));
    m->gaming.fps_avg   = 139;
    m->gaming.fps_low1  = 118;
    m->gaming.ft_tenths = 69 + (int)(6.0f * cosf(t * 1.7f));
    m->gaming.fps_win   = dp_settings_get()->gaming_fps_window;

    static const char *const demo_cproc[5] = {"Cyberpunk2077", "Discord", "chrome", "Spotify", "desk_panel"};
    static const int demo_cpct[5] = {184, 32, 24, 11, 4};
    m->cpu_proc_cnt = 5;
    for (int i = 0; i < 5; i++) {
        snprintf(m->cpu_procs[i].name, sizeof(m->cpu_procs[i].name), "%s", demo_cproc[i]);
        m->cpu_procs[i].val_x10 = demo_cpct[i];
    }

    static const char *const demo_gproc[5] = {"Cyberpunk2077", "dwm", "chrome", "Discord", "Spotify"};
    static const int demo_gmb[5] = {2410, 340, 210, 96, 64};
    m->gpu_proc_cnt = 5;
    for (int i = 0; i < 5; i++) {
        snprintf(m->gpu_procs[i].name, sizeof(m->gpu_procs[i].name), "%s", demo_gproc[i]);
        m->gpu_procs[i].mb = demo_gmb[i];
    }

    m->valid             = true;
}

static void check_auto_ambient(void)
{
    const dp_settings_t *cfg = dp_settings_get();
    int eff_mode = cfg->auto_ambient;
    if (eff_mode == DP_AUTO_AMB_NEVER && is_night_active()) {
        eff_mode = DP_AUTO_AMB_5M;
    }
    if (eff_mode == DP_AUTO_AMB_NEVER) {
        return;
    }

    uint32_t idle_ms = lv_display_get_inactive_time(NULL);

    if (eff_mode == DP_AUTO_AMB_5M || eff_mode == DP_AUTO_AMB_15M) {
        uint32_t limit_ms = (eff_mode == DP_AUTO_AMB_5M) ? (5u * 60000u) : (15u * 60000u);
        if (idle_ms >= limit_ms && g_sh.active_screen != DP_SCREEN_AMBIENT) {
            g_sh.prev_non_ambient = g_sh.active_screen;
            g_sh.auto_entered_ambient = true;
            dp_ui_shell_show_screen(DP_SCREEN_AMBIENT);
        } else if (idle_ms < 1000u && g_sh.auto_entered_ambient && g_sh.active_screen == DP_SCREEN_AMBIENT) {
            g_sh.auto_entered_ambient = false;
            dp_ui_shell_show_screen(g_sh.prev_non_ambient);
        }
    } else if (eff_mode == DP_AUTO_AMB_NO_PC) {
        if (!g_sh.connected && (lv_tick_get() - g_sh.start_tick_ms) > 8000u && idle_ms > 5000u &&
            g_sh.active_screen != DP_SCREEN_AMBIENT) {
            g_sh.prev_non_ambient = g_sh.active_screen;
            g_sh.auto_entered_ambient = true;
            dp_ui_shell_show_screen(DP_SCREEN_AMBIENT);
        } else if (g_sh.connected && g_sh.auto_entered_ambient && g_sh.active_screen == DP_SCREEN_AMBIENT) {
            g_sh.auto_entered_ambient = false;
            dp_ui_shell_show_screen(g_sh.prev_non_ambient);
        }
    }
}

static void handle_system_power_action(int action)
{
#ifndef _WIN32
    if (action == 3) {
        fprintf(stderr, "[power_ctl] riavvio pannello richiesto dal PC\n");
        dp_net_rx_stop();
        exit(0);
    } else if (action == 4) {
        fprintf(stderr, "[power_ctl] riavvio board richiesto dal PC\n");
        dp_net_rx_stop();
        int rc = system("sync && (systemctl reboot || /sbin/reboot)");
        (void)rc;
        exit(0);
    }
#else
    (void)action;
#endif
}

static void apply_remote_board_cfg(const dp_board_cfg_cmd_t *c)
{
    dp_settings_t *cfg = dp_settings_get();
    if (c->has_theme) {
        cfg->theme_mode = c->theme_mode;
        dp_theme_set_mode(resolve_effective_theme_mode());
    }
    if (c->has_accent) {
        cfg->accent = c->accent;
        dp_theme_set_accent((dp_accent_id_t)c->accent);
    }
    if (c->has_lang) {
        cfg->lang = c->lang;
    }
    if (c->has_brightness) {
        cfg->brightness = c->brightness;
        if (g_sh.set_slider_bright) {
            lv_slider_set_value(g_sh.set_slider_bright, cfg->brightness, LV_ANIM_OFF);
            char bbuf[16];
            snprintf(bbuf, sizeof(bbuf), "%d%%", cfg->brightness);
            lv_label_set_text(g_sh.set_lbl_bright_val, bbuf);
        }
    }
    if (c->has_auto_ambient) {
        cfg->auto_ambient = c->auto_ambient;
    }
    if (c->has_warn_temp_c) {
        cfg->warn_temp_c = c->warn_temp_c;
    }
    if (c->has_interval_idx) {
        cfg->interval_idx = c->interval_idx;
    }
    if (c->has_cpu_temp_opt) {
        cfg->cpu_temp_opt = c->cpu_temp_opt;
    }
    if (c->has_flip_180 && cfg->flip_180 != c->flip_180) {
        dp_settings_apply_rotation(c->flip_180);
    }
    if (c->has_user1_mic) {
        cfg->user1_mic = c->user1_mic;
    }
    if (c->has_night_enabled) {
        cfg->night_enabled = c->night_enabled;
    }
    if (c->has_night_start_min) {
        cfg->night_start_min = c->night_start_min;
    }
    if (c->has_night_end_min) {
        cfg->night_end_min = c->night_end_min;
    }
    if (c->has_night_brightness) {
        cfg->night_brightness = c->night_brightness;
    }
    if (c->has_gaming_auto_open) {
        cfg->gaming_auto_open = c->gaming_auto_open;
    }
    if (c->has_gaming_full_bright) {
        cfg->gaming_full_bright = c->gaming_full_bright;
    }
    if (c->has_gaming_fps_window) {
        cfg->gaming_fps_window = c->gaming_fps_window;
    }
    if (c->has_gaming_summary) {
        cfg->gaming_summary = c->gaming_summary;
        if (!cfg->gaming_summary) {
            hide_gaming_summary();
        }
    }
    if (c->has_lan_token) {
        snprintf(cfg->lan_token, sizeof(cfg->lan_token), "%s", c->lan_token);
        dp_net_rx_set_token(cfg->lan_token);
    }
    if (c->has_primary_pc) {
        snprintf(cfg->primary_pc, sizeof(cfg->primary_pc), "%s", c->primary_pc);
        dp_net_rx_set_primary_pc(cfg->primary_pc);
        dp_net_rx_poll_multi(&g_sh.multi_state);
    }
    if (c->has_power_cmd) {
        if (c->power_cmd == 0) {
            /* Wake: risveglia da buio/StandBy e torna alla schermata attiva */
            g_sh.screen_blackout = false;
            if (g_sh.active_screen == DP_SCREEN_AMBIENT) {
                g_sh.auto_entered_ambient = false;
                dp_ui_shell_show_screen(g_sh.prev_non_ambient);
            }
        } else if (c->power_cmd == 1) {
            /* Ambient StandBy: orologio notturno attenuato */
            g_sh.screen_blackout = false;
            if (g_sh.active_screen != DP_SCREEN_AMBIENT) {
                g_sh.prev_non_ambient = g_sh.active_screen;
                g_sh.auto_entered_ambient = true;
                dp_ui_shell_show_screen(DP_SCREEN_AMBIENT);
            }
        } else if (c->power_cmd == 2) {
            /* Blackout totale (0% retroilluminazione) */
            if (g_sh.active_screen != DP_SCREEN_AMBIENT) {
                g_sh.prev_non_ambient = g_sh.active_screen;
                g_sh.auto_entered_ambient = true;
                dp_ui_shell_show_screen(DP_SCREEN_AMBIENT);
            }
            if (g_sh.osd_pill) {
                lv_obj_add_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN);
            }
            g_sh.screen_blackout = true;
        } else if (c->power_cmd == 3 || c->power_cmd == 4) {
            dp_settings_save();
            handle_system_power_action(c->power_cmd);
            return;
        }
    }

    dp_settings_save();
    update_effective_brightness();
    refresh_all_i18n();
    apply_current_theme();
    sync_agent_params();
}

static void sync_pc_clock(const dp_metrics_t *m, uint32_t now_ms)
{
    if (!m || m->ts < 1700000000.0) {
        return;
    }
    if (m->has_tz_off) {
        g_sh.clock_sync_utc     = (int64_t)m->ts;
        g_sh.clock_sync_tz_off  = m->tz_off;
        g_sh.clock_sync_tick_ms = now_ms;
        g_sh.clock_sync_valid   = true;
    }
#ifndef _WIN32
    if (!g_sh.rtc_kernel_set) {
        time_t cur = time(NULL);
        time_t pc_utc = (time_t)m->ts;
        if (labs((long)(cur - pc_utc)) > 10) {
            struct timespec ts;
            ts.tv_sec  = pc_utc;
            ts.tv_nsec = 0;
            clock_settime(CLOCK_REALTIME, &ts);
        }
        g_sh.rtc_kernel_set = true;
    }
#endif
}

static void ui_tick_timer_cb(lv_timer_t *timer)
{
    (void)timer;
    uint32_t now_ms = lv_tick_get();

    if (dp_fw_ota_take_pending_restart() != 0) {
        lv_delay_ms(250);
        handle_system_power_action(3);
    }

    if (g_sh.osd_pill && !lv_obj_has_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN) &&
        now_ms >= g_sh.osd_hide_ms) {
        lv_obj_add_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN);
    }
    if (g_sh.gsum_card && !lv_obj_has_flag(g_sh.gsum_card, LV_OBJ_FLAG_HIDDEN) &&
        now_ms >= g_sh.gsum_hide_ms) {
        hide_gaming_summary();
    }
    if (g_sh.ntf_visible && now_ms >= g_sh.ntf_hide_ms) {
        dismiss_notify_banner(true);
    }

    dp_board_cfg_cmd_t rcfg;
    if (dp_net_rx_poll_cfg_cmd(&rcfg)) {
        apply_remote_board_cfg(&rcfg);
    }

    dp_net_rx_poll_multi(&g_sh.multi_state);
    if (g_sh.multi_state.connected_count > 0) {
        dp_ui_home_set_pc_count(g_sh.multi_state.connected_count);
    } else if (!g_sh.demo_two_pc) {
        dp_ui_home_set_pc_count(0);
    }

    dp_metrics_t incoming;
    bool conn = false;
    bool just_conn = false;
    bool got = dp_net_rx_poll(&incoming, &conn, &just_conn);

    bool hosts_or_gaming_changed = (g_sh.multi_state.connected_count != g_sh.prev_multi_count);
    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        if (strcmp(g_sh.multi_state.slot_hosts[i], g_sh.prev_slot_hosts[i]) != 0 ||
            g_sh.multi_state.slot_gaming[i] != g_sh.prev_slot_gaming[i]) {
            hosts_or_gaming_changed = true;
        }
        snprintf(g_sh.prev_slot_hosts[i], sizeof(g_sh.prev_slot_hosts[i]),
                 "%s", g_sh.multi_state.slot_hosts[i]);
        g_sh.prev_slot_gaming[i] = g_sh.multi_state.slot_gaming[i];
    }
    g_sh.prev_multi_count = g_sh.multi_state.connected_count;

    bool any_conn_event = just_conn ||
                          g_sh.multi_state.slot_just_connected[0] ||
                          g_sh.multi_state.slot_just_connected[1] ||
                          g_sh.multi_state.active_changed;
    if (any_conn_event || hosts_or_gaming_changed) {
        sync_agent_params();
    }
    if (any_conn_event) {
        send_board_diag_now();
        g_sh.last_diag_tx_ms = now_ms;
        if (g_sh.multi_state.active_changed) {
            sync_detail_slots_if_open();
        } else if (g_sh.active_screen == DP_SCREEN_DETAIL) {
            send_detail_cmd(true, g_sh.det_is_gpu);
        }
    }

    if (got) {
        sync_pc_clock(&incoming, now_ms);
        g_sh.last_metrics = incoming;
        g_sh.connected    = conn;
        if (incoming.audio_cnt > 0 && strcmp(incoming.audio_ch[0].id, "master") == 0) {
            g_sh.local_master_muted = incoming.audio_ch[0].mute;
        }

        /* Apertura / chiusura automatica della schermata Gaming (C1) */
        bool cur_gam = incoming.gaming.valid && incoming.gaming.active;
        if (cur_gam && !g_sh.prev_gaming_active && dp_settings_get()->gaming_auto_open) {
            if (g_sh.active_screen != DP_SCREEN_GAMING) {
                g_sh.prev_before_gaming = (g_sh.active_screen == DP_SCREEN_AMBIENT)
                                          ? g_sh.prev_non_ambient
                                          : g_sh.active_screen;
                g_sh.auto_entered_gaming = true;
                g_sh.auto_entered_ambient = false;
                dp_ui_shell_show_screen(DP_SCREEN_GAMING);
            }
        } else if (!cur_gam && g_sh.prev_gaming_active) {
            if (g_sh.auto_entered_gaming && g_sh.active_screen == DP_SCREEN_GAMING) {
                g_sh.auto_entered_gaming = false;
                dp_ui_shell_show_screen(g_sh.prev_before_gaming);
            }
        }
        if (cur_gam != g_sh.prev_gaming_active) {
            g_sh.prev_gaming_active = cur_gam;
            update_effective_brightness();
        }
        int prev_sum_id = (strcmp(g_sh.last_summary_host, incoming.host) == 0) ? g_sh.last_summary_id : 0;
        if (dp_gaming_summary_should_show(prev_sum_id, &incoming.gaming_summary,
                                          dp_settings_get()->gaming_summary)) {
            g_sh.last_summary_id = incoming.gaming_summary.id;
            snprintf(g_sh.last_summary_host, sizeof(g_sh.last_summary_host), "%s", incoming.host);
            if (!g_sh.screen_blackout && g_sh.active_screen != DP_SCREEN_AMBIENT) {
                show_gaming_summary(&incoming.gaming_summary);
            }
        }
        if (incoming.notify.valid && !g_sh.screen_blackout) {
            if (dp_notify_queue_push(&g_sh.notify_q, &incoming.notify) && !g_sh.ntf_visible) {
                show_next_notify();
            } else if (g_sh.ntf_visible) {
                refresh_notify_banner_view();
            }
        }

        dp_cover_sync_ui(incoming.has_media ? incoming.media_art_id : 0, false);
        push_history_sample(&g_sh.last_metrics);
        if (g_sh.active_screen == DP_SCREEN_HOME) {
            dp_ui_home_update_metrics(&g_sh.last_metrics, true, false);
        } else if (g_sh.active_screen == DP_SCREEN_DETAIL) {
            refresh_detail_view(false);
        } else if (g_sh.active_screen == DP_SCREEN_GAMING) {
            refresh_gaming_view(false);
        } else {
            update_live_views(&g_sh.last_metrics);
        }
    } else if (conn != g_sh.connected) {
        g_sh.connected = conn;
        g_sh.prev_gaming_active = false;
        dp_cover_sync_ui(0, g_sh.demo_mode && !conn);
        if (g_sh.active_screen == DP_SCREEN_HOME) {
            dp_ui_home_update_metrics(&g_sh.last_metrics, home_is_live(), home_is_demo());
        } else if (g_sh.active_screen == DP_SCREEN_SETTINGS) {
            refresh_diagnostics_labels();
        } else {
            update_live_views(&g_sh.last_metrics);
        }
    } else if (!conn && g_sh.demo_mode) {
        static uint32_t last_demo_ms = 0;
        if (now_ms - last_demo_ms >= 500) {
            last_demo_ms = now_ms;
            generate_demo_sample(&g_sh.last_metrics);
            if (g_sh.demo_two_pc) {
                snprintf(g_sh.last_metrics.host, sizeof(g_sh.last_metrics.host), "DESKTOP-PRO");
            }
            dp_cover_sync_ui(0, true);
            push_history_sample(&g_sh.last_metrics);
            if (g_sh.active_screen == DP_SCREEN_HOME) {
                dp_ui_home_update_metrics(&g_sh.last_metrics, home_is_live(), home_is_demo());
            } else if (g_sh.active_screen == DP_SCREEN_DETAIL) {
                refresh_detail_view(false);
            } else if (g_sh.active_screen == DP_SCREEN_GAMING) {
                refresh_gaming_view(false);
            } else {
                update_live_views(&g_sh.last_metrics);
            }
        }
    }

    if (g_sh.active_screen == DP_SCREEN_SETTINGS && (now_ms - g_sh.last_diag_ui_ms) >= 2000u) {
        g_sh.last_diag_ui_ms = now_ms;
        refresh_diagnostics_labels();
    }

    if (g_sh.connected && (now_ms - g_sh.last_diag_tx_ms) >= 5000u) {
        g_sh.last_diag_tx_ms = now_ms;
        send_board_diag_now();
    }

    /* Controllo periodico tema Automatico e luminosita' Modalita' Notte */
    static uint32_t last_night_chk_ms = 0;
    if (now_ms - last_night_chk_ms >= 2000u) {
        last_night_chk_ms = now_ms;
        if (dp_settings_get()->theme_mode == 2) {
            dp_theme_mode_t eff = resolve_effective_theme_mode();
            if (eff != dp_theme_get_mode()) {
                dp_theme_set_mode(eff);
                apply_current_theme();
            }
        }
        update_effective_brightness();
    }

    check_auto_ambient();
    update_clocks_now();
}

static bool any_slider_pressed(void)
{
    if (g_sh.music_bar && lv_obj_has_state(g_sh.music_bar, LV_STATE_PRESSED)) {
        return true;
    }
    if (g_sh.music_vol_slider && lv_obj_has_state(g_sh.music_vol_slider, LV_STATE_PRESSED)) {
        return true;
    }
    if (g_sh.set_slider_bright && lv_obj_has_state(g_sh.set_slider_bright, LV_STATE_PRESSED)) {
        return true;
    }
    for (int i = 0; i < DP_AUDIO_MAX_CH; i++) {
        if (g_sh.audio_sliders[i] && lv_obj_has_state(g_sh.audio_sliders[i], LV_STATE_PRESSED)) {
            return true;
        }
    }
    return false;
}

/* Navigazione touch con swipe orizzontale sinistra/destra tra le schermate */
static void on_screen_gesture_cb(lv_event_t *e)
{
    (void)e;
    if (dp_ui_shell_wake_if_blackout()) {
        lv_indev_t *indev = lv_indev_active();
        if (indev) lv_indev_wait_release(indev);
        return;
    }
    if (any_slider_pressed()) {
        return;
    }

    lv_indev_t *indev = lv_indev_active();
    if (!indev) {
        return;
    }
    lv_dir_t dir = lv_indev_get_gesture_dir(indev);
    if (g_sh.ntf_visible && dir == LV_DIR_TOP) {
        lv_indev_wait_release(indev);
        dismiss_notify_banner(true);
        return;
    }
    if (g_sh.gsum_card && !lv_obj_has_flag(g_sh.gsum_card, LV_OBJ_FLAG_HIDDEN)) {
        lv_indev_wait_release(indev);
        hide_gaming_summary();
        return;
    }
    if (dir != LV_DIR_LEFT && dir != LV_DIR_RIGHT) {
        return;
    }

    if (g_sh.active_screen == DP_SCREEN_DETAIL || g_sh.active_screen == DP_SCREEN_SETTINGS) {
        if (dir == LV_DIR_RIGHT) {
            lv_indev_wait_release(indev);
            dp_ui_shell_show_screen(DP_SCREEN_HOME);
        }
        return;
    }

    /* Ciclo sulle 7 schermate della dock (Home, Musica, Meteo, Shortcuts, Audio, Gaming, Ambient) */
    int pos = -1;
    for (int i = 0; i < DP_DOCK_COUNT; i++) {
        if (g_sh.active_screen == k_dock_screens[i]) {
            pos = i;
            break;
        }
    }
    if (pos >= 0) {
        int next = (dir == LV_DIR_LEFT)
                       ? ((pos + 1) % DP_DOCK_COUNT)
                       : ((pos + DP_DOCK_COUNT - 1) % DP_DOCK_COUNT);
        g_sh.auto_entered_ambient = false;
        g_sh.auto_entered_gaming  = false;
        lv_indev_wait_release(indev);
        dp_ui_shell_show_screen(k_dock_screens[next]);
    }
}

void dp_ui_shell_init(bool start_demo_mode)
{
    memset(&g_sh, 0, sizeof(g_sh));
    g_sh.last_hw_bright_pct = -1;
    g_sh.last_dim_hidden    = -1;
    g_sh.last_dim_clickable = -1;
    g_sh.last_dim_opa       = -1;
    reset_shell_view_caches();
    for (int i = 0; i < DP_HIST_LEN; i++) {
        g_sh.hist_cpu_load[i]  = -1;
        g_sh.hist_cpu_temp[i]  = -1;
        g_sh.hist_gpu_load[i]  = -1;
        g_sh.hist_gpu_temp[i]  = -1;
        g_sh.hist_ft_tenths[i] = -1;
    }
    dp_cover_init();
    dp_notify_queue_init(&g_sh.notify_q);
    g_sh.demo_mode          = start_demo_mode;
    g_sh.active_screen      = DP_SCREEN_HOME;
    g_sh.prev_non_ambient   = DP_SCREEN_HOME;
    g_sh.prev_before_gaming = DP_SCREEN_HOME;
    g_sh.start_tick_ms      = lv_tick_get();

    dp_theme_set_mode(resolve_effective_theme_mode());

    lv_obj_t *scr = lv_screen_active();
    lv_obj_remove_flag(scr, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_event_cb(scr, on_screen_gesture_cb, LV_EVENT_GESTURE, NULL);

    g_sh.bg_img = lv_image_create(scr);
    lv_obj_set_pos(g_sh.bg_img, 0, 0);
    lv_image_set_src(g_sh.bg_img, dp_theme_bg_image(dp_theme_get_mode()));

    g_sh.views[DP_SCREEN_HOME] = dp_ui_home_create(
        scr, on_home_nav, on_open_settings_clicked, send_media_cmd);
    dp_ui_home_set_pc_switch_cb(on_home_pc_switch);
    build_music_view(scr);
    build_weather_view(scr);
    build_shortcuts_view(scr);
    build_audio_view(scr);
    build_ambient_view(scr);
    build_settings_view(scr);
    build_detail_view(scr);
    build_gaming_view(scr);

    build_dock(scr);

    build_gaming_summary_overlay(scr);
    build_notify_banner(scr);

    /* Pillola OSD flottante per tasti fisici USER1 / USER2 (figlia di scr per rispettare luminosita' e snapshot) */
    g_sh.osd_pill = lv_obj_create(scr);
    lv_obj_set_size(g_sh.osd_pill, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_remove_flag(g_sh.osd_pill, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN);
    g_sh.osd_lbl = lv_label_create(g_sh.osd_pill);
    lv_obj_set_style_text_font(g_sh.osd_lbl, dp_theme_fonts()->med_14, 0);

    g_sh.dim_overlay = lv_obj_create(lv_layer_top());
    lv_obj_remove_style_all(g_sh.dim_overlay);
    lv_obj_set_size(g_sh.dim_overlay, DP_SCREEN_W, DP_SCREEN_H);
    lv_obj_set_style_bg_color(g_sh.dim_overlay, lv_color_make(0, 0, 0), 0);
    lv_obj_remove_flag(g_sh.dim_overlay, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_remove_flag(g_sh.dim_overlay, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_event_cb(g_sh.dim_overlay, on_blackout_wake_cb, LV_EVENT_CLICKED, NULL);
    update_effective_brightness();

    if (g_sh.demo_mode) {
        /* Pre-popola 60 campioni demo cosi' i grafici 60s (CPU/GPU e Gaming) sono subito visibili */
        for (int k = 0; k < 60; k++) {
            generate_demo_sample(&g_sh.last_metrics);
            g_sh.last_metrics.cpu_load = 22.0f + 14.0f * sinf((float)k * 0.25f);
            g_sh.last_metrics.gpu_load = 40.0f + 20.0f * cosf((float)k * 0.21f);
            g_sh.last_metrics.gaming.ft_tenths = 69 + (int)(12.0f * sinf((float)k * 0.31f)) + ((k == 42) ? 45 : 0);
            push_history_sample(&g_sh.last_metrics);
        }
        dp_cover_sync_ui(0, true);
    }

    dp_ui_shell_show_screen(DP_SCREEN_HOME);
    refresh_all_i18n();
    apply_current_theme();

    lv_timer_create(ui_tick_timer_cb, 100, NULL);
}

void dp_ui_shell_show_screen(dp_screen_id_t id)
{
    if (id < 0 || id >= DP_SCREEN_COUNT) {
        return;
    }
    bool was_detail = (g_sh.active_screen == DP_SCREEN_DETAIL);
    if (was_detail && id != DP_SCREEN_DETAIL) {
        send_detail_cmd(false, false);
    }
    if (g_sh.active_screen == DP_SCREEN_GAMING && id != DP_SCREEN_GAMING) {
        g_sh.auto_entered_gaming = false;
    }

    g_sh.screen_blackout = false;
    g_sh.active_screen = id;
    if (id != DP_SCREEN_AMBIENT) {
        g_sh.prev_non_ambient = id;
    }

    for (int i = 0; i < DP_SCREEN_COUNT; i++) {
        set_flag_if_diff(g_sh.views[i], LV_OBJ_FLAG_HIDDEN, ((int)id != i));
    }

    if (id == DP_SCREEN_AMBIENT) {
        set_flag_if_diff(g_sh.dock, LV_OBJ_FLAG_HIDDEN, true);
        set_img_if_diff(g_sh.bg_img, dp_theme_bg_image(DP_THEME_DARK));
    } else {
        set_flag_if_diff(g_sh.dock, LV_OBJ_FLAG_HIDDEN, false);
        set_img_if_diff(g_sh.bg_img, dp_theme_bg_image(dp_theme_get_mode()));
    }

    if (id == DP_SCREEN_HOME) {
        dp_ui_home_update_metrics(&g_sh.last_metrics, home_is_live(), home_is_demo());
    } else if (id == DP_SCREEN_SETTINGS) {
        g_sh.last_diag_ui_ms = lv_tick_get();
        refresh_diagnostics_labels();
        update_live_views(&g_sh.last_metrics);
    } else if (id == DP_SCREEN_DETAIL) {
        refresh_detail_view(true);
    } else if (id == DP_SCREEN_GAMING) {
        refresh_gaming_view(true);
    } else {
        update_live_views(&g_sh.last_metrics);
    }

    update_effective_brightness();
    refresh_dock_theme(dp_theme_palette());
}

void dp_ui_shell_open_detail(bool is_gpu)
{
    g_sh.det_is_gpu = is_gpu;
    send_detail_cmd(true, is_gpu);
    dp_ui_shell_show_screen(DP_SCREEN_DETAIL);
}

bool dp_ui_shell_wake_if_blackout(void)
{
    if (!g_sh.screen_blackout) {
        return false;
    }
    g_sh.screen_blackout = false;
    update_effective_brightness();
    return true;
}

void dp_ui_shell_hw_button(int button_id)
{
    if (dp_ui_shell_wake_if_blackout()) {
        return;
    }

    if (button_id == 1) {
        if (dp_settings_get()->user1_mic) {
            g_sh.local_mic_muted = !g_sh.local_mic_muted;
            send_audio_mute_cmd("mic");
            show_osd_toast(dp_tr(g_sh.local_mic_muted ? STR_OSD_MIC_ON : STR_OSD_MIC_OFF));
        } else {
            g_sh.local_master_muted = !g_sh.local_master_muted;
            send_audio_mute_cmd("master");
            show_osd_toast(dp_tr(g_sh.local_master_muted ? STR_OSD_MUTE_ON : STR_OSD_MUTE_OFF));
        }
    } else if (button_id == 2) {
        /* USER2: 1° pressione -> Orologio Ambient attenuato; 2° pressione -> Buio totale (0% backlight) */
        if (g_sh.active_screen != DP_SCREEN_AMBIENT) {
            g_sh.auto_entered_ambient = false;
            dp_ui_shell_show_screen(DP_SCREEN_AMBIENT);
            show_osd_toast(dp_tr(STR_OSD_AMBIENT));
        } else {
            if (g_sh.osd_pill) {
                lv_obj_add_flag(g_sh.osd_pill, LV_OBJ_FLAG_HIDDEN);
            }
            g_sh.screen_blackout = true;
            update_effective_brightness();
        }
    }
}

dp_screen_id_t dp_ui_shell_current_screen(void)
{
    return g_sh.active_screen;
}

void dp_ui_shell_set_theme(dp_theme_mode_t mode)
{
    dp_settings_get()->theme_mode = (int)mode;
    dp_theme_set_mode(mode);
    apply_current_theme();
}

void dp_ui_shell_set_accent(dp_accent_id_t accent)
{
    dp_settings_get()->accent = (int)accent;
    dp_theme_set_accent(accent);
    apply_current_theme();
}

void dp_ui_shell_toggle_theme(void)
{
    dp_theme_mode_t next = (dp_theme_get_mode() == DP_THEME_LIGHT) ? DP_THEME_DARK : DP_THEME_LIGHT;
    dp_settings_get()->theme_mode = (int)next;
    dp_settings_save();
    dp_ui_shell_set_theme(next);
}

void dp_ui_shell_handle_key(uint32_t key)
{
    if (dp_ui_shell_wake_if_blackout()) {
        return;
    }
    if (key == 't' || key == 'T') {
        dp_ui_shell_toggle_theme();
    } else if (key == 's' || key == 'S') {
        on_open_settings_clicked();
    } else if (key == 'm' || key == 'M') {
        dp_ui_shell_hw_button(1);
    } else if (key == 'b' || key == 'B') {
        dp_ui_shell_hw_button(2);
    } else if (key == 'c' || key == 'C') {
        dp_ui_shell_open_detail(false);
    } else if (key == 'g' || key == 'G') {
        dp_ui_shell_open_detail(true);
    } else if (key == 'f' || key == 'F') {
        dp_ui_shell_show_screen(DP_SCREEN_GAMING);
    } else if (key == LV_KEY_ESC) {
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
    } else if (key == 'd' || key == 'D') {
        g_sh.demo_mode = !g_sh.demo_mode;
        if (g_sh.demo_mode && !g_sh.connected) {
            generate_demo_sample(&g_sh.last_metrics);
            dp_cover_sync_ui(0, true);
            push_history_sample(&g_sh.last_metrics);
        }
        dp_ui_home_update_metrics(&g_sh.last_metrics, g_sh.connected, g_sh.demo_mode && !g_sh.connected);
        update_live_views(&g_sh.last_metrics);
    } else if (key >= '1' && key <= '7') {
        dp_ui_shell_show_screen(k_dock_screens[key - '1']);
    }
}
