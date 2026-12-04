#ifndef DP_UI_THEME_H
#define DP_UI_THEME_H

#include "lvgl.h"
#include "settings.h"
#include <stdbool.h>

#define DP_SCREEN_W 800
#define DP_SCREEN_H 480

typedef enum {
    DP_THEME_LIGHT = 0,
    DP_THEME_DARK  = 1,
} dp_theme_mode_t;

typedef struct {
    dp_theme_mode_t mode;
    dp_accent_id_t  accent_id;

    lv_color_t ink;
    lv_color_t mute;

    lv_color_t glass_color;
    lv_opa_t   glass_opa;

    lv_color_t edge_color;
    lv_opa_t   edge_opa;

    lv_color_t line_color;
    lv_opa_t   line_opa;

    lv_color_t acc;
    lv_color_t acc_soft;
    lv_opa_t   acc_soft_opa;

    lv_color_t warm;
    lv_color_t ok;
    lv_color_t on_acc;

    lv_color_t shadow_color;
    lv_opa_t   shadow_opa;
    int32_t    shadow_width;
    int32_t    shadow_ofs_y;
} dp_palette_t;

typedef struct {
    lv_font_t *label_11;
    lv_font_t *reg_12;
    lv_font_t *reg_13;
    lv_font_t *med_14;
    lv_font_t *num_18;
    lv_font_t *num_24;
    lv_font_t *num_30;
    lv_font_t *num_32;
    lv_font_t *num_46;
    lv_font_t *num_64;
    lv_font_t *num_96;
    lv_font_t *clock_168;
} dp_fonts_t;

void dp_theme_init(dp_theme_mode_t initial_mode, dp_accent_id_t initial_accent);
void dp_theme_set_mode(dp_theme_mode_t mode);
dp_theme_mode_t dp_theme_get_mode(void);

void dp_theme_set_accent(dp_accent_id_t accent);
dp_accent_id_t dp_theme_get_accent(void);
lv_color_t dp_theme_swatch_color(dp_accent_id_t accent, dp_theme_mode_t mode);

const dp_palette_t *dp_theme_palette(void);
const dp_palette_t *dp_theme_palette_for(dp_theme_mode_t mode);
const dp_fonts_t *dp_theme_fonts(void);

const lv_image_dsc_t *dp_theme_bg_image(dp_theme_mode_t mode);

void dp_style_glass_panel(lv_obj_t *obj, const dp_palette_t *p, int32_t radius);
void dp_style_section_label(lv_obj_t *lbl, const dp_palette_t *p);

#endif /* DP_UI_THEME_H */
