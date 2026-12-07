#include "ui_home.h"
#include "assets/icons_data.h"
#include "settings.h"
#include "ui_cover.h"
#include "ui_i18n.h"

#include <ctype.h>
#include <stdio.h>
#include <string.h>

typedef struct {
    lv_obj_t *root;

    /* Card 1: Ora & Data + Pulsante Settings */
    lv_obj_t *card_clock;
    lv_obj_t *status_dot;
    lv_obj_t *lbl_status;
    lv_obj_t *btn_pc_switch;
    lv_obj_t *pill_two_pc;
    lv_obj_t *lbl_two_pc;
    lv_obj_t *btn_settings;
    lv_obj_t *btn_settings_bg;
    lv_obj_t *img_settings;
    lv_obj_t *lbl_time;
    lv_obj_t *lbl_date;
    int       last_wday, last_mday, last_mon;

    /* Card 2: Meteo sintetico */
    lv_obj_t *card_weather;
    lv_obj_t *lbl_weather_hdr;
    lv_obj_t *weather_badge;
    lv_obj_t *img_weather;
    lv_obj_t *lbl_weather_temp;
    lv_obj_t *lbl_weather_cond;
    lv_obj_t *lbl_weather_hi_lo;

    /* Card 3: Mini-player Musica */
    lv_obj_t *card_music;
    lv_obj_t *lbl_music_hdr;
    lv_obj_t *music_cover;
    lv_obj_t *img_music_cover;
    lv_obj_t *lbl_track;
    lv_obj_t *lbl_artist;
    lv_obj_t *bar_music;
    lv_obj_t *img_prev;
    lv_obj_t *img_play;
    lv_obj_t *img_next;
    bool      playing;

    /* Card 4: CPU Gauge */
    lv_obj_t *card_cpu;
    lv_obj_t *lbl_cpu_hdr;
    lv_obj_t *lbl_cpu_temp;
    lv_obj_t *arc_cpu;
    lv_obj_t *lbl_cpu_val;
    lv_obj_t *lbl_cpu_unit;
    lv_obj_t *lbl_cpu_foot;

    /* Card 5: GPU Gauge */
    lv_obj_t *card_gpu;
    lv_obj_t *lbl_gpu_hdr;
    lv_obj_t *lbl_gpu_temp;
    lv_obj_t *arc_gpu;
    lv_obj_t *lbl_gpu_val;
    lv_obj_t *lbl_gpu_unit;
    lv_obj_t *lbl_gpu_foot;

    /* Card 6: RAM & VRAM */
    lv_obj_t *card_mem;
    lv_obj_t *mem_divider;
    lv_obj_t *lbl_ram_hdr;
    lv_obj_t *lbl_ram_pct;
    lv_obj_t *lbl_ram_val;
    lv_obj_t *lbl_ram_unit;
    lv_obj_t *lbl_ram_sub;
    lv_obj_t *bar_ram;

    lv_obj_t *lbl_vram_hdr;
    lv_obj_t *lbl_vram_pct;
    lv_obj_t *lbl_vram_val;
    lv_obj_t *lbl_vram_unit;
    lv_obj_t *lbl_vram_sub;
    lv_obj_t *bar_vram;

    /* Card 7: Rete & Disco */
    lv_obj_t *card_net;
    lv_obj_t *lbl_net_hdr;
    lv_obj_t *ping_dot;
    lv_obj_t *lbl_ping;
    lv_obj_t *lbl_down_val;
    lv_obj_t *lbl_down_unit;
    lv_obj_t *img_down_arrow;
    lv_obj_t *img_up_arrow;
    lv_obj_t *lbl_up_val;
    lv_obj_t *lbl_up_unit;
    lv_obj_t *net_divider;
    lv_obj_t *lbl_disk_hdr;
    lv_obj_t *lbl_disk_val;

    bool cpu_warm;
    bool gpu_warm;
    bool is_live;

    /* Cache stati stilistici per evitare invalidazioni LVGL inutili */
    int         last_status_state;
    int         last_cpu_temp_style;
    int         last_gpu_temp_style;
    int         last_ping_style;
    int         last_music_cov_mode;
    const void *last_music_cov_src;
    uint32_t    last_music_acc_u32;
    bool        last_music_acc_valid;

    int                        pc_count;
    dp_home_nav_cb_t           on_nav;
    dp_home_open_settings_cb_t on_open_settings;
    dp_home_media_cmd_cb_t     on_media_cmd;
    dp_home_pc_switch_cb_t     on_pc_switch;
} home_ctx_t;

static home_ctx_t g_home;

static void reset_home_style_caches(void)
{
    g_home.last_status_state    = -1;
    g_home.last_cpu_temp_style  = -1;
    g_home.last_gpu_temp_style  = -1;
    g_home.last_ping_style      = -1;
    g_home.last_music_cov_mode  = -1;
    g_home.last_music_cov_src   = NULL;
    g_home.last_music_acc_u32   = 0;
    g_home.last_music_acc_valid = false;
}

static uint32_t color_to_u32(lv_color_t c)
{
    return ((uint32_t)c.red << 16) | ((uint32_t)c.green << 8) | (uint32_t)c.blue;
}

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

static void set_arc_if_diff(lv_obj_t *arc, int32_t val)
{
    if (!arc) {
        return;
    }
    if (lv_arc_get_value(arc) != val) {
        lv_arc_set_value(arc, val);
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

static void to_upper_ascii(const char *src, char *dst, size_t cap)
{
    size_t i = 0;
    for (; src[i] && i + 1 < cap; i++) {
        unsigned char c = (unsigned char)src[i];
        dst[i] = (c < 128) ? (char)toupper(c) : (char)c;
    }
    dst[i] = '\0';
}

static void tint_icon(lv_obj_t *img, lv_color_t c)
{
    lv_obj_set_style_image_recolor(img, c, 0);
    lv_obj_set_style_image_recolor_opa(img, LV_OPA_COVER, 0);
}

static void style_bar_6px(lv_obj_t *bar, const dp_palette_t *p)
{
    lv_obj_set_style_bg_color(bar, p->line_color, LV_PART_MAIN);
    lv_obj_set_style_bg_opa(bar, p->line_opa, LV_PART_MAIN);
    lv_obj_set_style_radius(bar, LV_RADIUS_CIRCLE, LV_PART_MAIN);
    lv_obj_set_style_border_width(bar, 0, LV_PART_MAIN);

    lv_obj_set_style_bg_color(bar, p->acc, LV_PART_INDICATOR);
    lv_obj_set_style_bg_opa(bar, LV_OPA_COVER, LV_PART_INDICATOR);
    lv_obj_set_style_radius(bar, LV_RADIUS_CIRCLE, LV_PART_INDICATOR);
}

static void style_arc_120(lv_obj_t *arc, const dp_palette_t *p, bool warm_state)
{
    lv_obj_set_style_bg_opa(arc, LV_OPA_TRANSP, 0);
    lv_obj_set_style_border_width(arc, 0, 0);
    lv_obj_set_style_pad_all(arc, 0, 0);

    lv_obj_set_style_arc_width(arc, 9, LV_PART_MAIN);
    lv_obj_set_style_arc_rounded(arc, true, LV_PART_MAIN);
    lv_obj_set_style_arc_color(arc, p->line_color, LV_PART_MAIN);
    lv_obj_set_style_arc_opa(arc, p->line_opa, LV_PART_MAIN);

    lv_obj_set_style_arc_width(arc, 9, LV_PART_INDICATOR);
    lv_obj_set_style_arc_rounded(arc, true, LV_PART_INDICATOR);
    lv_obj_set_style_arc_color(arc, warm_state ? p->warm : p->acc, LV_PART_INDICATOR);
    lv_obj_set_style_arc_opa(arc, LV_OPA_COVER, LV_PART_INDICATOR);
}

static void on_settings_clicked(lv_event_t *e)
{
    (void)e;
    if (g_home.on_open_settings) {
        g_home.on_open_settings();
    }
}

static void on_pc_switch_clicked(lv_event_t *e)
{
    (void)e;
    if (g_home.pc_count >= 2 && g_home.on_pc_switch) {
        g_home.on_pc_switch();
    }
}

static void on_weather_clicked(lv_event_t *e)
{
    (void)e;
    if (g_home.on_nav) {
        g_home.on_nav(2);
    }
}

static void on_music_card_clicked(lv_event_t *e)
{
    (void)e;
    if (g_home.on_nav) {
        g_home.on_nav(1);
    }
}

static void on_cpu_card_clicked(lv_event_t *e)
{
    (void)e;
    if (g_home.on_nav) {
        g_home.on_nav(DP_HOME_OPEN_CPU_DETAIL);
    }
}

static void on_gpu_card_clicked(lv_event_t *e)
{
    (void)e;
    if (g_home.on_nav) {
        g_home.on_nav(DP_HOME_OPEN_GPU_DETAIL);
    }
}

static void on_prev_clicked(lv_event_t *e)
{
    lv_event_stop_bubbling(e);
    if (g_home.on_media_cmd) {
        g_home.on_media_cmd("prev");
    }
}

static void on_play_clicked(lv_event_t *e)
{
    lv_event_stop_bubbling(e);
    g_home.playing = !g_home.playing;
    lv_image_set_src(g_home.img_play, g_home.playing ? &ic_media_pause : &ic_media_play);
    if (g_home.on_media_cmd) {
        g_home.on_media_cmd("play_pause");
    }
}

static void on_next_clicked(lv_event_t *e)
{
    lv_event_stop_bubbling(e);
    if (g_home.on_media_cmd) {
        g_home.on_media_cmd("next");
    }
}

static lv_obj_t *make_touch_icon_btn(lv_obj_t *parent, int32_t x, int32_t y, int32_t w, int32_t h,
                                     const lv_image_dsc_t *src, lv_event_cb_t cb, lv_obj_t **img_out)
{
    lv_obj_t *btn = lv_obj_create(parent);
    lv_obj_remove_style_all(btn);
    lv_obj_set_pos(btn, x, y);
    lv_obj_set_size(btn, w, h);
    lv_obj_add_flag(btn, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_remove_flag(btn, LV_OBJ_FLAG_SCROLLABLE);
    if (cb) {
        lv_obj_add_event_cb(btn, cb, LV_EVENT_CLICKED, NULL);
    }

    lv_obj_t *img = lv_image_create(btn);
    lv_image_set_src(img, src);
    lv_obj_center(img);
    if (img_out) {
        *img_out = img;
    }
    return btn;
}

static void build_gauge_card(lv_obj_t *parent, int32_t x, int32_t y, const char *title,
                             lv_obj_t **card_out, lv_obj_t **hdr_out, lv_obj_t **temp_out,
                             lv_obj_t **arc_out, lv_obj_t **val_out, lv_obj_t **unit_out,
                             lv_obj_t **foot_out)
{
    const dp_fonts_t *f = dp_theme_fonts();

    lv_obj_t *card = lv_obj_create(parent);
    lv_obj_set_pos(card, x, y);
    lv_obj_set_size(card, 232, 228);

    lv_obj_t *hdr = lv_label_create(card);
    lv_label_set_text(hdr, title);
    lv_obj_set_pos(hdr, 18, 15);

    lv_obj_t *temp = lv_label_create(card);
    lv_label_set_text(temp, "— °C");
    lv_obj_set_style_text_font(temp, f->reg_13, 0);
    lv_obj_set_width(temp, 90);
    lv_obj_set_style_text_align(temp, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(temp, 124, 14);

    lv_obj_t *arc = lv_arc_create(card);
    lv_obj_set_size(arc, 120, 120);
    lv_obj_set_pos(arc, 56, 46);
    lv_arc_set_rotation(arc, 0);
    lv_arc_set_bg_angles(arc, 135, 45);
    lv_arc_set_range(arc, 0, 100);
    lv_arc_set_value(arc, 0);
    lv_obj_remove_style(arc, NULL, LV_PART_KNOB);
    lv_obj_remove_flag(arc, LV_OBJ_FLAG_CLICKABLE);

    lv_obj_t *center_row = lv_obj_create(arc);
    lv_obj_remove_style_all(center_row);
    lv_obj_set_size(center_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(center_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(center_row, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_END, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(center_row, 2, 0);
    lv_obj_align(center_row, LV_ALIGN_CENTER, 2, 0);

    lv_obj_t *val = lv_label_create(center_row);
    lv_label_set_text(val, "0");
    lv_obj_set_style_text_font(val, f->num_32, 0);
    lv_obj_set_style_text_letter_space(val, -1, 0);

    lv_obj_t *unit = lv_label_create(center_row);
    lv_label_set_text(unit, "%");
    lv_obj_set_style_text_font(unit, f->reg_13, 0);
    lv_obj_set_style_pad_bottom(unit, 5, 0);

    lv_obj_t *foot = lv_label_create(card);
    lv_label_set_text(foot, "— MHz");
    lv_obj_set_style_text_font(foot, f->reg_13, 0);
    lv_obj_set_width(foot, 196);
    lv_obj_set_style_text_align(foot, LV_TEXT_ALIGN_CENTER, 0);
    lv_obj_set_pos(foot, 18, 192);

    *card_out = card;
    *hdr_out  = hdr;
    *temp_out = temp;
    *arc_out  = arc;
    *val_out  = val;
    *unit_out = unit;
    *foot_out = foot;
}

lv_obj_t *dp_ui_home_create(lv_obj_t *parent,
                            dp_home_nav_cb_t on_nav,
                            dp_home_open_settings_cb_t on_open_settings,
                            dp_home_media_cmd_cb_t on_media_cmd)
{
    memset(&g_home, 0, sizeof(g_home));
    reset_home_style_caches();
    g_home.on_nav           = on_nav;
    g_home.on_open_settings = on_open_settings;
    g_home.on_media_cmd     = on_media_cmd;
    g_home.last_wday        = -1;

    const dp_fonts_t *f = dp_theme_fonts();

    lv_obj_t *root = lv_obj_create(parent);
    lv_obj_remove_style_all(root);
    lv_obj_set_size(root, DP_SCREEN_W, 408);
    lv_obj_set_pos(root, 0, 0);
    lv_obj_remove_flag(root, LV_OBJ_FLAG_SCROLLABLE);
    g_home.root = root;

    /* 1. Card Ora, Data & Impostazioni (276 x 124) */
    g_home.card_clock = lv_obj_create(root);
    lv_obj_set_pos(g_home.card_clock, 18, 16);
    lv_obj_set_size(g_home.card_clock, 276, 124);

    g_home.status_dot = lv_obj_create(g_home.card_clock);
    lv_obj_remove_style_all(g_home.status_dot);
    lv_obj_set_size(g_home.status_dot, 7, 7);
    lv_obj_set_pos(g_home.status_dot, 18, 17);
    lv_obj_set_style_radius(g_home.status_dot, LV_RADIUS_CIRCLE, 0);
    lv_obj_set_style_bg_opa(g_home.status_dot, LV_OPA_COVER, 0);

    g_home.lbl_status = lv_label_create(g_home.card_clock);
    lv_label_set_text(g_home.lbl_status, dp_tr(STR_WAITING_AGENT));
    lv_label_set_long_mode(g_home.lbl_status, LV_LABEL_LONG_DOT);
    lv_obj_set_width(g_home.lbl_status, 188);
    lv_obj_set_pos(g_home.lbl_status, 31, 14);

    /* Indicatore discreto "2 PC" + area tocco sul nome del PC per passare all'altro PC */
    g_home.pill_two_pc = lv_obj_create(g_home.card_clock);
    lv_obj_remove_style_all(g_home.pill_two_pc);
    lv_obj_set_pos(g_home.pill_two_pc, 176, 11);
    lv_obj_set_size(g_home.pill_two_pc, 42, 18);
    lv_obj_set_style_radius(g_home.pill_two_pc, LV_RADIUS_CIRCLE, 0);
    lv_obj_remove_flag(g_home.pill_two_pc, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_remove_flag(g_home.pill_two_pc, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_flag(g_home.pill_two_pc, LV_OBJ_FLAG_HIDDEN);

    g_home.lbl_two_pc = lv_label_create(g_home.pill_two_pc);
    lv_label_set_text(g_home.lbl_two_pc, "2 PC");
    lv_obj_set_style_text_font(g_home.lbl_two_pc, f->label_11, 0);
    lv_obj_center(g_home.lbl_two_pc);

    g_home.btn_pc_switch = lv_obj_create(g_home.card_clock);
    lv_obj_remove_style_all(g_home.btn_pc_switch);
    lv_obj_set_pos(g_home.btn_pc_switch, 8, 4);
    lv_obj_set_size(g_home.btn_pc_switch, 212, 34);
    lv_obj_add_flag(g_home.btn_pc_switch, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_remove_flag(g_home.btn_pc_switch, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_add_event_cb(g_home.btn_pc_switch, on_pc_switch_clicked, LV_EVENT_CLICKED, NULL);

    /* Pulsante Impostazioni (ingranaggio, touch target 44x44 px) */
    g_home.btn_settings = lv_obj_create(g_home.card_clock);
    lv_obj_remove_style_all(g_home.btn_settings);
    lv_obj_set_pos(g_home.btn_settings, 224, 6);
    lv_obj_set_size(g_home.btn_settings, 44, 44);
    lv_obj_add_flag(g_home.btn_settings, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_home.btn_settings, on_settings_clicked, LV_EVENT_CLICKED, NULL);

    g_home.btn_settings_bg = lv_obj_create(g_home.btn_settings);
    lv_obj_remove_style_all(g_home.btn_settings_bg);
    lv_obj_set_size(g_home.btn_settings_bg, 32, 32);
    lv_obj_set_style_radius(g_home.btn_settings_bg, LV_RADIUS_CIRCLE, 0);
    lv_obj_remove_flag(g_home.btn_settings_bg, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_center(g_home.btn_settings_bg);

    g_home.img_settings = lv_image_create(g_home.btn_settings_bg);
    lv_image_set_src(g_home.img_settings, &ic_settings_gear);
    lv_obj_center(g_home.img_settings);

    g_home.lbl_time = lv_label_create(g_home.card_clock);
    lv_label_set_text(g_home.lbl_time, "11:35");
    lv_obj_set_style_text_font(g_home.lbl_time, f->num_46, 0);
    lv_obj_set_style_text_letter_space(g_home.lbl_time, -2, 0);
    lv_obj_set_pos(g_home.lbl_time, 17, 36);

    g_home.lbl_date = lv_label_create(g_home.card_clock);
    lv_label_set_text(g_home.lbl_date, "—");
    lv_obj_set_style_text_font(g_home.lbl_date, f->reg_13, 0);
    lv_obj_set_pos(g_home.lbl_date, 19, 94);

    /* 2. Card Meteo sintetico (276 x 112) */
    g_home.card_weather = lv_obj_create(root);
    lv_obj_set_pos(g_home.card_weather, 18, 152);
    lv_obj_set_size(g_home.card_weather, 276, 112);
    lv_obj_add_flag(g_home.card_weather, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_home.card_weather, on_weather_clicked, LV_EVENT_CLICKED, NULL);

    g_home.lbl_weather_hdr = lv_label_create(g_home.card_weather);
    lv_label_set_text(g_home.lbl_weather_hdr, "METEO · CATANIA");
    lv_obj_set_pos(g_home.lbl_weather_hdr, 18, 14);

    g_home.weather_badge = lv_obj_create(g_home.card_weather);
    lv_obj_remove_style_all(g_home.weather_badge);
    lv_obj_set_pos(g_home.weather_badge, 18, 42);
    lv_obj_set_size(g_home.weather_badge, 46, 46);
    lv_obj_set_style_radius(g_home.weather_badge, 14, 0);
    lv_obj_remove_flag(g_home.weather_badge, LV_OBJ_FLAG_CLICKABLE);

    g_home.img_weather = lv_image_create(g_home.weather_badge);
    lv_image_set_src(g_home.img_weather, &ic_dock_weather);
    lv_obj_center(g_home.img_weather);

    g_home.lbl_weather_temp = lv_label_create(g_home.card_weather);
    lv_label_set_text(g_home.lbl_weather_temp, "—°");
    lv_obj_set_style_text_font(g_home.lbl_weather_temp, f->num_30, 0);
    lv_obj_set_style_text_letter_space(g_home.lbl_weather_temp, -1, 0);
    lv_obj_set_pos(g_home.lbl_weather_temp, 74, 45);

    g_home.lbl_weather_cond = lv_label_create(g_home.card_weather);
    lv_label_set_text(g_home.lbl_weather_cond, "—");
    lv_label_set_long_mode(g_home.lbl_weather_cond, LV_LABEL_LONG_DOT);
    lv_obj_set_width(g_home.lbl_weather_cond, 128);
    lv_obj_set_style_text_font(g_home.lbl_weather_cond, f->med_14, 0);
    lv_obj_set_pos(g_home.lbl_weather_cond, 132, 44);

    g_home.lbl_weather_hi_lo = lv_label_create(g_home.card_weather);
    lv_label_set_text(g_home.lbl_weather_hi_lo, "Open-Meteo");
    lv_obj_set_style_text_font(g_home.lbl_weather_hi_lo, f->reg_12, 0);
    lv_obj_set_pos(g_home.lbl_weather_hi_lo, 132, 66);

    /* 3. Card Mini-player Musica (276 x 122) */
    g_home.card_music = lv_obj_create(root);
    lv_obj_set_pos(g_home.card_music, 18, 276);
    lv_obj_set_size(g_home.card_music, 276, 122);
    lv_obj_add_flag(g_home.card_music, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_home.card_music, on_music_card_clicked, LV_EVENT_CLICKED, NULL);

    g_home.lbl_music_hdr = lv_label_create(g_home.card_music);
    lv_label_set_text(g_home.lbl_music_hdr, dp_tr(STR_MUSIC_HDR));
    lv_obj_set_pos(g_home.lbl_music_hdr, 18, 13);

    g_home.music_cover = lv_obj_create(g_home.card_music);
    lv_obj_remove_style_all(g_home.music_cover);
    lv_obj_set_pos(g_home.music_cover, 18, 36);
    lv_obj_set_size(g_home.music_cover, 42, 42);
    lv_obj_set_style_radius(g_home.music_cover, 12, 0);
    lv_obj_remove_flag(g_home.music_cover, LV_OBJ_FLAG_CLICKABLE);

    g_home.img_music_cover = lv_image_create(g_home.music_cover);
    lv_image_set_src(g_home.img_music_cover, &ic_dock_music);
    lv_obj_center(g_home.img_music_cover);

    g_home.lbl_track = lv_label_create(g_home.card_music);
    lv_label_set_text(g_home.lbl_track, dp_tr(STR_MUSIC_IDLE_TITLE));
    lv_label_set_long_mode(g_home.lbl_track, LV_LABEL_LONG_DOT);
    lv_obj_set_width(g_home.lbl_track, 188);
    lv_obj_set_style_text_font(g_home.lbl_track, f->med_14, 0);
    lv_obj_set_pos(g_home.lbl_track, 70, 37);

    g_home.lbl_artist = lv_label_create(g_home.card_music);
    lv_label_set_text(g_home.lbl_artist, dp_tr(STR_MUSIC_IDLE_ARTIST));
    lv_label_set_long_mode(g_home.lbl_artist, LV_LABEL_LONG_DOT);
    lv_obj_set_width(g_home.lbl_artist, 188);
    lv_obj_set_style_text_font(g_home.lbl_artist, f->reg_12, 0);
    lv_obj_set_pos(g_home.lbl_artist, 70, 58);

    g_home.bar_music = lv_bar_create(g_home.card_music);
    lv_obj_set_pos(g_home.bar_music, 18, 96);
    lv_obj_set_size(g_home.bar_music, 118, 4);
    lv_bar_set_range(g_home.bar_music, 0, 100);
    lv_bar_set_value(g_home.bar_music, 0, LV_ANIM_OFF);

    make_touch_icon_btn(g_home.card_music, 144, 76, 40, 44, &ic_media_prev, on_prev_clicked, &g_home.img_prev);
    make_touch_icon_btn(g_home.card_music, 184, 76, 42, 44, &ic_media_play, on_play_clicked, &g_home.img_play);
    make_touch_icon_btn(g_home.card_music, 226, 76, 40, 44, &ic_media_next, on_next_clicked, &g_home.img_next);

    /* 4 & 5. Gauge CPU e GPU (cliccabili per aprire il Dettaglio 60s) */
    build_gauge_card(root, 306, 16, "CPU",
                     &g_home.card_cpu, &g_home.lbl_cpu_hdr, &g_home.lbl_cpu_temp,
                     &g_home.arc_cpu, &g_home.lbl_cpu_val, &g_home.lbl_cpu_unit,
                     &g_home.lbl_cpu_foot);
    lv_obj_add_flag(g_home.card_cpu, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_home.card_cpu, on_cpu_card_clicked, LV_EVENT_CLICKED, NULL);

    build_gauge_card(root, 550, 16, "GPU",
                     &g_home.card_gpu, &g_home.lbl_gpu_hdr, &g_home.lbl_gpu_temp,
                     &g_home.arc_gpu, &g_home.lbl_gpu_val, &g_home.lbl_gpu_unit,
                     &g_home.lbl_gpu_foot);
    lv_obj_add_flag(g_home.card_gpu, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(g_home.card_gpu, on_gpu_card_clicked, LV_EVENT_CLICKED, NULL);

    /* 6. Card RAM & VRAM (304 x 142) */
    g_home.card_mem = lv_obj_create(root);
    lv_obj_set_pos(g_home.card_mem, 306, 256);
    lv_obj_set_size(g_home.card_mem, 304, 142);

    g_home.lbl_ram_hdr = lv_label_create(g_home.card_mem);
    lv_label_set_text(g_home.lbl_ram_hdr, "RAM");
    lv_obj_set_pos(g_home.lbl_ram_hdr, 18, 16);

    g_home.lbl_ram_pct = lv_label_create(g_home.card_mem);
    lv_label_set_text(g_home.lbl_ram_pct, "0%");
    lv_obj_set_style_text_font(g_home.lbl_ram_pct, f->reg_12, 0);
    lv_obj_set_width(g_home.lbl_ram_pct, 52);
    lv_obj_set_style_text_align(g_home.lbl_ram_pct, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_home.lbl_ram_pct, 82, 15);

    lv_obj_t *ram_val_row = lv_obj_create(g_home.card_mem);
    lv_obj_remove_style_all(ram_val_row);
    lv_obj_set_size(ram_val_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(ram_val_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(ram_val_row, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_END, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(ram_val_row, 4, 0);
    lv_obj_set_pos(ram_val_row, 18, 42);

    g_home.lbl_ram_val = lv_label_create(ram_val_row);
    lv_label_set_text(g_home.lbl_ram_val, "0.0");
    lv_obj_set_style_text_font(g_home.lbl_ram_val, f->num_24, 0);
    lv_obj_set_style_text_letter_space(g_home.lbl_ram_val, -1, 0);

    g_home.lbl_ram_unit = lv_label_create(ram_val_row);
    lv_label_set_text(g_home.lbl_ram_unit, "GB");
    lv_obj_set_style_text_font(g_home.lbl_ram_unit, f->reg_12, 0);
    lv_obj_set_style_pad_bottom(g_home.lbl_ram_unit, 3, 0);

    g_home.lbl_ram_sub = lv_label_create(g_home.card_mem);
    lv_label_set_text(g_home.lbl_ram_sub, "—");
    lv_obj_set_style_text_font(g_home.lbl_ram_sub, f->reg_12, 0);
    lv_obj_set_pos(g_home.lbl_ram_sub, 18, 78);

    g_home.bar_ram = lv_bar_create(g_home.card_mem);
    lv_obj_set_pos(g_home.bar_ram, 18, 112);
    lv_obj_set_size(g_home.bar_ram, 116, 6);
    lv_bar_set_range(g_home.bar_ram, 0, 1000);
    lv_bar_set_value(g_home.bar_ram, 0, LV_ANIM_OFF);

    g_home.mem_divider = lv_obj_create(g_home.card_mem);
    lv_obj_remove_style_all(g_home.mem_divider);
    lv_obj_set_pos(g_home.mem_divider, 151, 18);
    lv_obj_set_size(g_home.mem_divider, 1, 106);

    g_home.lbl_vram_hdr = lv_label_create(g_home.card_mem);
    lv_label_set_text(g_home.lbl_vram_hdr, "VRAM");
    lv_obj_set_pos(g_home.lbl_vram_hdr, 169, 16);

    g_home.lbl_vram_pct = lv_label_create(g_home.card_mem);
    lv_label_set_text(g_home.lbl_vram_pct, "0%");
    lv_obj_set_style_text_font(g_home.lbl_vram_pct, f->reg_12, 0);
    lv_obj_set_width(g_home.lbl_vram_pct, 52);
    lv_obj_set_style_text_align(g_home.lbl_vram_pct, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_home.lbl_vram_pct, 234, 15);

    lv_obj_t *vram_val_row = lv_obj_create(g_home.card_mem);
    lv_obj_remove_style_all(vram_val_row);
    lv_obj_set_size(vram_val_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(vram_val_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(vram_val_row, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_END, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(vram_val_row, 4, 0);
    lv_obj_set_pos(vram_val_row, 169, 42);

    g_home.lbl_vram_val = lv_label_create(vram_val_row);
    lv_label_set_text(g_home.lbl_vram_val, "0.0");
    lv_obj_set_style_text_font(g_home.lbl_vram_val, f->num_24, 0);
    lv_obj_set_style_text_letter_space(g_home.lbl_vram_val, -1, 0);

    g_home.lbl_vram_unit = lv_label_create(vram_val_row);
    lv_label_set_text(g_home.lbl_vram_unit, "GB");
    lv_obj_set_style_text_font(g_home.lbl_vram_unit, f->reg_12, 0);
    lv_obj_set_style_pad_bottom(g_home.lbl_vram_unit, 3, 0);

    g_home.lbl_vram_sub = lv_label_create(g_home.card_mem);
    lv_label_set_text(g_home.lbl_vram_sub, "—");
    lv_obj_set_style_text_font(g_home.lbl_vram_sub, f->reg_12, 0);
    lv_obj_set_pos(g_home.lbl_vram_sub, 169, 78);

    g_home.bar_vram = lv_bar_create(g_home.card_mem);
    lv_obj_set_pos(g_home.bar_vram, 169, 112);
    lv_obj_set_size(g_home.bar_vram, 117, 6);
    lv_bar_set_range(g_home.bar_vram, 0, 1000);
    lv_bar_set_value(g_home.bar_vram, 0, LV_ANIM_OFF);

    /* 7. Card Rete & Disco (160 x 142) */
    g_home.card_net = lv_obj_create(root);
    lv_obj_set_pos(g_home.card_net, 622, 256);
    lv_obj_set_size(g_home.card_net, 160, 142);

    g_home.lbl_net_hdr = lv_label_create(g_home.card_net);
    lv_label_set_text(g_home.lbl_net_hdr, dp_tr(STR_NET_HDR));
    lv_obj_set_pos(g_home.lbl_net_hdr, 16, 16);

    lv_obj_t *ping_row = lv_obj_create(g_home.card_net);
    lv_obj_remove_style_all(ping_row);
    lv_obj_set_size(ping_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(ping_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(ping_row, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(ping_row, 5, 0);
    lv_obj_align(ping_row, LV_ALIGN_TOP_RIGHT, -14, 14);

    g_home.ping_dot = lv_obj_create(ping_row);
    lv_obj_remove_style_all(g_home.ping_dot);
    lv_obj_set_size(g_home.ping_dot, 7, 7);
    lv_obj_set_style_radius(g_home.ping_dot, LV_RADIUS_CIRCLE, 0);
    lv_obj_set_style_bg_opa(g_home.ping_dot, LV_OPA_COVER, 0);

    g_home.lbl_ping = lv_label_create(ping_row);
    lv_label_set_text(g_home.lbl_ping, "— ms");
    lv_obj_set_style_text_font(g_home.lbl_ping, f->reg_12, 0);

    lv_obj_t *down_row = lv_obj_create(g_home.card_net);
    lv_obj_remove_style_all(down_row);
    lv_obj_set_size(down_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(down_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(down_row, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(down_row, 5, 0);
    lv_obj_set_pos(down_row, 16, 40);

    g_home.img_down_arrow = lv_image_create(down_row);
    lv_image_set_src(g_home.img_down_arrow, &ic_arrow_down);

    g_home.lbl_down_val = lv_label_create(down_row);
    lv_label_set_text(g_home.lbl_down_val, "0.0");
    lv_obj_set_style_text_font(g_home.lbl_down_val, f->num_18, 0);

    g_home.lbl_down_unit = lv_label_create(down_row);
    lv_label_set_text(g_home.lbl_down_unit, "kbps");
    lv_obj_set_style_text_font(g_home.lbl_down_unit, f->reg_12, 0);
    lv_obj_set_style_pad_top(g_home.lbl_down_unit, 3, 0);

    lv_obj_t *up_row = lv_obj_create(g_home.card_net);
    lv_obj_remove_style_all(up_row);
    lv_obj_set_size(up_row, LV_SIZE_CONTENT, LV_SIZE_CONTENT);
    lv_obj_set_flex_flow(up_row, LV_FLEX_FLOW_ROW);
    lv_obj_set_flex_align(up_row, LV_FLEX_ALIGN_START, LV_FLEX_ALIGN_CENTER, LV_FLEX_ALIGN_CENTER);
    lv_obj_set_style_pad_column(up_row, 5, 0);
    lv_obj_set_pos(up_row, 16, 70);

    g_home.img_up_arrow = lv_image_create(up_row);
    lv_image_set_src(g_home.img_up_arrow, &ic_arrow_up);

    g_home.lbl_up_val = lv_label_create(up_row);
    lv_label_set_text(g_home.lbl_up_val, "0.0");
    lv_obj_set_style_text_font(g_home.lbl_up_val, f->num_18, 0);

    g_home.lbl_up_unit = lv_label_create(up_row);
    lv_label_set_text(g_home.lbl_up_unit, "kbps");
    lv_obj_set_style_text_font(g_home.lbl_up_unit, f->reg_12, 0);
    lv_obj_set_style_pad_top(g_home.lbl_up_unit, 3, 0);

    g_home.net_divider = lv_obj_create(g_home.card_net);
    lv_obj_remove_style_all(g_home.net_divider);
    lv_obj_set_pos(g_home.net_divider, 16, 102);
    lv_obj_set_size(g_home.net_divider, 128, 1);

    g_home.lbl_disk_hdr = lv_label_create(g_home.card_net);
    lv_label_set_text(g_home.lbl_disk_hdr, dp_tr(STR_DISK_HDR));
    lv_obj_set_pos(g_home.lbl_disk_hdr, 16, 113);

    g_home.lbl_disk_val = lv_label_create(g_home.card_net);
    lv_label_set_text(g_home.lbl_disk_val, "—%");
    lv_obj_set_style_text_font(g_home.lbl_disk_val, f->reg_12, 0);
    lv_obj_set_width(g_home.lbl_disk_val, 60);
    lv_obj_set_style_text_align(g_home.lbl_disk_val, LV_TEXT_ALIGN_RIGHT, 0);
    lv_obj_set_pos(g_home.lbl_disk_val, 84, 112);

    dp_ui_home_apply_theme(dp_theme_palette());
    return root;
}

void dp_ui_home_apply_theme(const dp_palette_t *p)
{
    if (!g_home.root) {
        return;
    }

    dp_style_glass_panel(g_home.card_clock,   p, 22);
    dp_style_glass_panel(g_home.card_weather, p, 22);
    dp_style_glass_panel(g_home.card_music,   p, 22);
    dp_style_glass_panel(g_home.card_cpu,     p, 22);
    dp_style_glass_panel(g_home.card_gpu,     p, 22);
    lv_obj_set_style_border_color(g_home.card_cpu, p->acc, LV_STATE_PRESSED);
    lv_obj_set_style_border_width(g_home.card_cpu, 2, LV_STATE_PRESSED);
    lv_obj_set_style_border_color(g_home.card_gpu, p->acc, LV_STATE_PRESSED);
    lv_obj_set_style_border_width(g_home.card_gpu, 2, LV_STATE_PRESSED);
    dp_style_glass_panel(g_home.card_mem,     p, 22);
    dp_style_glass_panel(g_home.card_net,     p, 22);

    dp_style_section_label(g_home.lbl_status,      p);
    dp_style_section_label(g_home.lbl_weather_hdr, p);
    dp_style_section_label(g_home.lbl_music_hdr,   p);
    dp_style_section_label(g_home.lbl_cpu_hdr,     p);
    dp_style_section_label(g_home.lbl_gpu_hdr,     p);
    dp_style_section_label(g_home.lbl_ram_hdr,     p);
    dp_style_section_label(g_home.lbl_vram_hdr,    p);
    dp_style_section_label(g_home.lbl_net_hdr,     p);
    dp_style_section_label(g_home.lbl_disk_hdr,    p);

    lv_obj_set_style_bg_color(g_home.status_dot, g_home.is_live ? p->ok : p->mute, 0);
    lv_obj_set_style_bg_color(g_home.pill_two_pc, p->acc_soft, 0);
    lv_obj_set_style_bg_opa(g_home.pill_two_pc, p->acc_soft_opa, 0);
    lv_obj_set_style_text_color(g_home.lbl_two_pc, p->acc, 0);
    lv_obj_set_style_bg_color(g_home.btn_settings_bg, p->acc_soft, 0);
    lv_obj_set_style_bg_opa(g_home.btn_settings_bg, p->acc_soft_opa, 0);
    tint_icon(g_home.img_settings, p->acc);

    lv_obj_set_style_text_color(g_home.lbl_time, p->ink, 0);
    lv_obj_set_style_text_color(g_home.lbl_date, p->mute, 0);

    lv_obj_set_style_bg_color(g_home.weather_badge, p->acc_soft, 0);
    lv_obj_set_style_bg_opa(g_home.weather_badge, p->acc_soft_opa, 0);
    tint_icon(g_home.img_weather, p->acc);
    lv_obj_set_style_text_color(g_home.lbl_weather_temp,  p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_weather_cond,  p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_weather_hi_lo, p->mute, 0);

    lv_obj_set_style_bg_color(g_home.music_cover, p->acc_soft, 0);
    lv_obj_set_style_bg_opa(g_home.music_cover, p->acc_soft_opa, 0);
    tint_icon(g_home.img_music_cover, p->acc);
    lv_obj_set_style_text_color(g_home.lbl_track,  p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_artist, p->mute, 0);
    style_bar_6px(g_home.bar_music, p);
    tint_icon(g_home.img_prev, p->mute);
    tint_icon(g_home.img_play, p->ink);
    tint_icon(g_home.img_next, p->mute);

    style_arc_120(g_home.arc_cpu, p, g_home.cpu_warm);
    style_arc_120(g_home.arc_gpu, p, g_home.gpu_warm);
    lv_obj_set_style_text_color(g_home.lbl_cpu_val,  p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_cpu_unit, p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_cpu_temp, g_home.cpu_warm ? p->warm : p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_cpu_foot, p->mute, 0);

    lv_obj_set_style_text_color(g_home.lbl_gpu_val,  p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_gpu_unit, p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_gpu_temp, g_home.gpu_warm ? p->warm : p->ink, 0);
    lv_obj_set_style_text_color(g_home.lbl_gpu_foot, p->mute, 0);

    lv_obj_set_style_bg_color(g_home.mem_divider, p->line_color, 0);
    lv_obj_set_style_bg_opa(g_home.mem_divider, p->line_opa, 0);
    lv_obj_set_style_text_color(g_home.lbl_ram_pct,  p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_ram_val,  p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_ram_unit, p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_ram_sub,  p->mute, 0);
    style_bar_6px(g_home.bar_ram, p);

    lv_obj_set_style_text_color(g_home.lbl_vram_pct,  p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_vram_val,  p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_vram_unit, p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_vram_sub,  p->mute, 0);
    style_bar_6px(g_home.bar_vram, p);

    tint_icon(g_home.img_down_arrow, p->acc);
    lv_obj_set_style_bg_color(g_home.ping_dot,         p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_ping,       p->mute, 0);
    lv_obj_set_style_text_color(g_home.lbl_down_val,   p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_down_unit,  p->mute, 0);
    tint_icon(g_home.img_up_arrow, p->mute);
    lv_obj_set_style_text_color(g_home.lbl_up_val,     p->ink,  0);
    lv_obj_set_style_text_color(g_home.lbl_up_unit,    p->mute, 0);
    lv_obj_set_style_bg_color(g_home.net_divider, p->line_color, 0);
    lv_obj_set_style_bg_opa(g_home.net_divider, p->line_opa, 0);
    lv_obj_set_style_text_color(g_home.lbl_disk_val, p->ink, 0);

    reset_home_style_caches();
}

void dp_ui_home_refresh_i18n(void)
{
    if (!g_home.root) {
        return;
    }
    set_label_if_diff(g_home.lbl_net_hdr,  dp_tr(STR_NET_HDR));
    set_label_if_diff(g_home.lbl_disk_hdr, dp_tr(STR_DISK_HDR));

    if (g_home.last_wday >= 0) {
        char buf[64];
        dp_format_date(buf, sizeof(buf), g_home.last_wday, g_home.last_mday, g_home.last_mon);
        set_label_if_diff(g_home.lbl_date, buf);
    }
}

void dp_ui_home_update_clock(int hour, int min, int wday, int mday, int mon)
{
    if (!g_home.root) {
        return;
    }
    char buf[64];
    snprintf(buf, sizeof(buf), "%02d:%02d", hour, min);
    set_label_if_diff(g_home.lbl_time, buf);

    g_home.last_wday = wday;
    g_home.last_mday = mday;
    g_home.last_mon  = mon;
    dp_format_date(buf, sizeof(buf), wday, mday, mon);
    set_label_if_diff(g_home.lbl_date, buf);
}

void dp_ui_home_set_pc_switch_cb(dp_home_pc_switch_cb_t cb)
{
    g_home.on_pc_switch = cb;
}

void dp_ui_home_set_pc_count(int count)
{
    if (!g_home.root) {
        return;
    }
    int c = (count >= 2) ? 2 : count;
    if (g_home.pc_count == c) {
        return;
    }
    g_home.pc_count = c;
    if (c >= 2) {
        lv_obj_set_width(g_home.lbl_status, 140);
        if (g_home.pill_two_pc) {
            lv_obj_remove_flag(g_home.pill_two_pc, LV_OBJ_FLAG_HIDDEN);
        }
    } else {
        lv_obj_set_width(g_home.lbl_status, 188);
        if (g_home.pill_two_pc) {
            lv_obj_add_flag(g_home.pill_two_pc, LV_OBJ_FLAG_HIDDEN);
        }
    }
}

static void format_net_rate(float kbps, char *val_buf, size_t val_cap, const char **unit_out)
{
    if (kbps >= 1000.0f) {
        float mbps = kbps / 1000.0f;
        if (mbps >= 100.0f) snprintf(val_buf, val_cap, "%.0f", mbps);
        else snprintf(val_buf, val_cap, "%.1f", mbps);
        *unit_out = "Mbps";
    } else {
        if (kbps >= 100.0f) snprintf(val_buf, val_cap, "%.0f", kbps);
        else snprintf(val_buf, val_cap, "%.1f", kbps);
        *unit_out = "kbps";
    }
}

void dp_ui_home_update_metrics(const dp_metrics_t *m, bool connected, bool demo_mode)
{
    if (!g_home.root) {
        return;
    }

    const dp_palette_t *p = dp_theme_palette();
    const dp_settings_t *cfg = dp_settings_get();
    float warn_t = (float)cfg->warn_temp_c;
    char buf[128];

    g_home.is_live = connected;
    int status_st = connected ? 2 : (demo_mode ? 1 : 0);
    if (g_home.last_status_state != status_st) {
        g_home.last_status_state = status_st;
        lv_obj_set_style_bg_color(g_home.status_dot,
                                  connected ? p->ok : (demo_mode ? p->acc : p->mute), 0);
    }

    if (connected && m && m->host[0]) {
        char up_host[32];
        to_upper_ascii(m->host, up_host, sizeof(up_host));
        snprintf(buf, sizeof(buf), "%s · %s", up_host, dp_tr(STR_LIVE_SUFFIX));
    } else if (demo_mode) {
        snprintf(buf, sizeof(buf), "%s", dp_tr(STR_DEMO_MODE));
    } else {
        snprintf(buf, sizeof(buf), "%s", dp_tr(STR_WAITING_AGENT));
    }
    set_label_if_diff(g_home.lbl_status, buf);

    /* Intestazione meteo predefinita con citta' configurata */
    const char *city_src = (m && m->has_weather && m->weather_city[0])
                             ? m->weather_city
                             : dp_settings_city_name(cfg->city_idx);
    char up_city[40];
    to_upper_ascii(city_src, up_city, sizeof(up_city));
    snprintf(buf, sizeof(buf), "%s · %s", dp_tr(STR_WEATHER_HDR_PREFIX), up_city);
    set_label_if_diff(g_home.lbl_weather_hdr, buf);

    if (!m || !m->valid) {
        return;
    }

    /* Meteo */
    if (m->has_weather) {
        snprintf(buf, sizeof(buf), "%.0f°", m->weather_temp);
        set_label_if_diff(g_home.lbl_weather_temp, buf);
        set_label_if_diff(g_home.lbl_weather_cond, dp_wmo_desc(m->weather_code));
        if (cfg->lang == DP_LANG_EN) {
            snprintf(buf, sizeof(buf), "H %.0f° · L %.0f°", m->weather_hi, m->weather_lo);
        } else {
            snprintf(buf, sizeof(buf), "Max %.0f° · Min %.0f°", m->weather_hi, m->weather_lo);
        }
        set_label_if_diff(g_home.lbl_weather_hi_lo, buf);
    }

    /* Musica + mini-cover reale e tinta adattiva */
    const lv_image_dsc_t *mini_cov = dp_cover_get_mini_dsc(
        m->has_media ? m->media_art_id : 0, demo_mode && !connected);

    lv_color_t m_acc = p->acc;
    if (m->has_media) {
        if (m->media_app[0]) {
            char up_app[32];
            to_upper_ascii(m->media_app, up_app, sizeof(up_app));
            snprintf(buf, sizeof(buf), "%s · %s", dp_tr(STR_MUSIC_HDR), up_app);
        } else {
            snprintf(buf, sizeof(buf), "%s", dp_tr(STR_MUSIC_HDR));
        }
        set_label_if_diff(g_home.lbl_music_hdr, buf);
        set_label_if_diff(g_home.lbl_track, m->media_title[0] ? m->media_title : dp_tr(STR_MUSIC_IDLE_TITLE));
        set_label_if_diff(g_home.lbl_artist, m->media_artist[0] ? m->media_artist : "—");
        g_home.playing = m->media_playing;
        set_img_if_diff(g_home.img_play, m->media_playing ? &ic_media_pause : &ic_media_play);
        int pct = (m->media_dur_s > 0) ? (m->media_pos_s * 100 / m->media_dur_s) : 0;
        if (pct < 0) pct = 0;
        if (pct > 100) pct = 100;
        set_bar_if_diff(g_home.bar_music, pct);

        m_acc = m->has_media_art_rgb
                    ? dp_cover_adaptive_accent(m->media_art_rgb, p->mode)
                    : p->acc;
    } else {
        set_label_if_diff(g_home.lbl_music_hdr, dp_tr(STR_MUSIC_HDR));
        set_label_if_diff(g_home.lbl_track, dp_tr(STR_MUSIC_IDLE_TITLE));
        set_label_if_diff(g_home.lbl_artist, dp_tr(STR_MUSIC_IDLE_ARTIST));
        g_home.playing = false;
        set_img_if_diff(g_home.img_play, &ic_media_play);
        set_bar_if_diff(g_home.bar_music, 0);
    }

    uint32_t m_acc_u32 = color_to_u32(m_acc);
    bool acc_changed = !g_home.last_music_acc_valid || (g_home.last_music_acc_u32 != m_acc_u32);
    if (acc_changed) {
        lv_obj_set_style_bg_color(g_home.bar_music, m_acc, LV_PART_INDICATOR);
    }

    if (m->has_media && mini_cov) {
        if (g_home.last_music_cov_mode != 1 || g_home.last_music_cov_src != mini_cov) {
            lv_obj_set_style_bg_opa(g_home.music_cover, LV_OPA_TRANSP, 0);
            set_img_if_diff(g_home.img_music_cover, mini_cov);
            lv_obj_set_style_image_recolor_opa(g_home.img_music_cover, LV_OPA_TRANSP, 0);
            g_home.last_music_cov_mode = 1;
            g_home.last_music_cov_src  = mini_cov;
        }
    } else {
        if (g_home.last_music_cov_mode != 0 || acc_changed) {
            lv_obj_set_style_bg_color(g_home.music_cover, p->acc_soft, 0);
            lv_obj_set_style_bg_opa(g_home.music_cover, p->acc_soft_opa, 0);
            set_img_if_diff(g_home.img_music_cover, &ic_dock_music);
            tint_icon(g_home.img_music_cover, m_acc);
            g_home.last_music_cov_mode = 0;
            g_home.last_music_cov_src  = &ic_dock_music;
        }
    }
    g_home.last_music_acc_valid = true;
    g_home.last_music_acc_u32   = m_acc_u32;

    /* CPU */
    int cpu_pct = (int)(m->cpu_load + 0.5f);
    if (cpu_pct < 0) cpu_pct = 0;
    if (cpu_pct > 100) cpu_pct = 100;
    set_arc_if_diff(g_home.arc_cpu, cpu_pct);
    snprintf(buf, sizeof(buf), "%d", cpu_pct);
    set_label_if_diff(g_home.lbl_cpu_val, buf);

    bool cpu_warm = (m->has_cpu_temp && m->cpu_temp >= warn_t) || (cpu_pct >= 92);
    int cpu_tstyle = !m->has_cpu_temp ? 0 : (cpu_warm ? 2 : 1);
    if (m->has_cpu_temp) {
        snprintf(buf, sizeof(buf), "%.0f°C", m->cpu_temp);
    } else {
        snprintf(buf, sizeof(buf), "— °C");
    }
    if (g_home.last_cpu_temp_style != cpu_tstyle) {
        g_home.last_cpu_temp_style = cpu_tstyle;
        lv_obj_set_style_text_color(g_home.lbl_cpu_temp,
                                    (cpu_tstyle == 2) ? p->warm : ((cpu_tstyle == 1) ? p->ink : p->mute), 0);
    }
    set_label_if_diff(g_home.lbl_cpu_temp, buf);

    if (cpu_warm != g_home.cpu_warm) {
        g_home.cpu_warm = cpu_warm;
        style_arc_120(g_home.arc_cpu, p, cpu_warm);
    }

    if (m->has_cpu_freq && m->cpu_freq_mhz > 0) {
        snprintf(buf, sizeof(buf), "%d MHz", m->cpu_freq_mhz);
    } else {
        snprintf(buf, sizeof(buf), "— MHz");
    }
    set_label_if_diff(g_home.lbl_cpu_foot, buf);

    /* GPU */
    if (m->has_gpu) {
        int gpu_pct = (int)(m->gpu_load + 0.5f);
        if (gpu_pct < 0) gpu_pct = 0;
        if (gpu_pct > 100) gpu_pct = 100;
        set_arc_if_diff(g_home.arc_gpu, gpu_pct);
        snprintf(buf, sizeof(buf), "%d", gpu_pct);
        set_label_if_diff(g_home.lbl_gpu_val, buf);

        bool gpu_warm = (m->has_gpu_temp && m->gpu_temp >= warn_t) || (gpu_pct >= 95);
        int gpu_tstyle = !m->has_gpu_temp ? 0 : (gpu_warm ? 2 : 1);
        if (m->has_gpu_temp) {
            snprintf(buf, sizeof(buf), "%.0f°C", m->gpu_temp);
        } else {
            snprintf(buf, sizeof(buf), "— °C");
        }
        if (g_home.last_gpu_temp_style != gpu_tstyle) {
            g_home.last_gpu_temp_style = gpu_tstyle;
            lv_obj_set_style_text_color(g_home.lbl_gpu_temp,
                                        (gpu_tstyle == 2) ? p->warm : ((gpu_tstyle == 1) ? p->ink : p->mute), 0);
        }
        set_label_if_diff(g_home.lbl_gpu_temp, buf);

        if (gpu_warm != g_home.gpu_warm) {
            g_home.gpu_warm = gpu_warm;
            style_arc_120(g_home.arc_gpu, p, gpu_warm);
        }

        if (m->has_gpu_clock && m->has_gpu_power) {
            snprintf(buf, sizeof(buf), "%d MHz · %.0f W", m->gpu_clock_mhz, m->gpu_power_w);
        } else if (m->has_gpu_clock) {
            snprintf(buf, sizeof(buf), "%d MHz", m->gpu_clock_mhz);
        } else if (m->has_gpu_power) {
            snprintf(buf, sizeof(buf), "%.0f W", m->gpu_power_w);
        } else {
            snprintf(buf, sizeof(buf), "—");
        }
        set_label_if_diff(g_home.lbl_gpu_foot, buf);

        float vram_used_gb  = (float)m->gpu_vram_used_mb / 1024.0f;
        float vram_total_gb = (float)m->gpu_vram_total_mb / 1024.0f;
        int vram_permille   = (m->gpu_vram_total_mb > 0)
                                ? (m->gpu_vram_used_mb * 1000 / m->gpu_vram_total_mb)
                                : 0;
        snprintf(buf, sizeof(buf), "%.1f", vram_used_gb);
        set_label_if_diff(g_home.lbl_vram_val, buf);
        snprintf(buf, sizeof(buf), dp_tr(STR_OF_GB), vram_total_gb);
        set_label_if_diff(g_home.lbl_vram_sub, buf);
        int vram_pct_vis = (vram_permille + 5) / 10;
        snprintf(buf, sizeof(buf), "%d%%", vram_pct_vis);
        set_label_if_diff(g_home.lbl_vram_pct, buf);
        set_bar_if_diff(g_home.bar_vram, vram_pct_vis * 10);
    }

    /* RAM */
    snprintf(buf, sizeof(buf), "%.1f", m->ram_used_gb);
    set_label_if_diff(g_home.lbl_ram_val, buf);
    snprintf(buf, sizeof(buf), dp_tr(STR_OF_GB), m->ram_total_gb);
    set_label_if_diff(g_home.lbl_ram_sub, buf);
    int ram_pct_vis = (int)(m->ram_used_pct + 0.5f);
    if (ram_pct_vis < 0) ram_pct_vis = 0;
    if (ram_pct_vis > 100) ram_pct_vis = 100;
    snprintf(buf, sizeof(buf), "%d%%", ram_pct_vis);
    set_label_if_diff(g_home.lbl_ram_pct, buf);
    set_bar_if_diff(g_home.bar_ram, ram_pct_vis * 10);

    /* Rete + Ping RTT */
    int ping_style = 0;
    if (m->net_ping_loss) {
        ping_style = 3;
        snprintf(buf, sizeof(buf), "LOSS");
    } else if (m->has_net_ping && m->net_ping_ms > 0) {
        snprintf(buf, sizeof(buf), "%d ms", m->net_ping_ms);
        if (m->net_ping_ms >= 110) {
            ping_style = 3;
        } else if (m->net_ping_ms >= 65) {
            ping_style = 2;
        } else {
            ping_style = 1;
        }
    } else {
        ping_style = 0;
        snprintf(buf, sizeof(buf), "— ms");
    }
    if (g_home.last_ping_style != ping_style) {
        g_home.last_ping_style = ping_style;
        if (ping_style == 3) {
            lv_obj_set_style_bg_color(g_home.ping_dot, p->warm, 0);
            lv_obj_set_style_text_color(g_home.lbl_ping, p->warm, 0);
        } else if (ping_style == 2) {
            lv_obj_set_style_bg_color(g_home.ping_dot, p->acc, 0);
            lv_obj_set_style_text_color(g_home.lbl_ping, p->ink, 0);
        } else if (ping_style == 1) {
            lv_obj_set_style_bg_color(g_home.ping_dot, p->ok, 0);
            lv_obj_set_style_text_color(g_home.lbl_ping, p->mute, 0);
        } else {
            lv_obj_set_style_bg_color(g_home.ping_dot, p->mute, 0);
            lv_obj_set_style_text_color(g_home.lbl_ping, p->mute, 0);
        }
    }
    set_label_if_diff(g_home.lbl_ping, buf);

    const char *unit = "kbps";
    format_net_rate(m->net_down_kbps, buf, sizeof(buf), &unit);
    set_label_if_diff(g_home.lbl_down_val, buf);
    set_label_if_diff(g_home.lbl_down_unit, unit);

    format_net_rate(m->net_up_kbps, buf, sizeof(buf), &unit);
    set_label_if_diff(g_home.lbl_up_val, buf);
    set_label_if_diff(g_home.lbl_up_unit, unit);

    /* Disco */
    if (m->has_disk_sys) {
        snprintf(buf, sizeof(buf), "%.0f%%", m->disk_sys_used_pct);
        set_label_if_diff(g_home.lbl_disk_val, buf);
    }
}
