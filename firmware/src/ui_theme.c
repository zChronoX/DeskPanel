#include "ui_theme.h"
#include "assets/inter_fonts_data.h"

#include <string.h>

typedef struct {
    uint8_t acc[3];
    uint8_t on_acc[3];
    uint8_t ink[3];
    uint8_t mute[3];
    uint8_t g0[3];
    uint8_t g1[3];
    uint8_t r1[3];
    uint8_t r2[3];
} accent_spec_t;

/* 6 palette "Liquid Glass" curate (Chiaro / Scuro):
 * 0 Ghiaccio, 1 Salvia, 2 Ambra, 3 Lavanda, 4 Grafite, 5 Borgogna */
static const accent_spec_t k_accents[DP_ACCENT_COUNT][2] = {
    /* 0: DP_ACCENT_ICE (Ghiaccio — originale sezione 11.2, scuro calibrato blu notte profondo) */
    {
        { {0x0A,0x6C,0xF0}, {0xFF,0xFF,0xFF}, {0x0E,0x22,0x36}, {0x52,0x64,0x79},
          {0xED,0xF5,0xFC}, {0xDD,0xEB,0xF8}, {0xCD,0xE5,0xFA}, {0xBC,0xD9,0xF5} },
        { {0x4C,0x9B,0xFF}, {0x06,0x12,0x1F}, {0xEA,0xF2,0xFB}, {0x97,0xA9,0xBF},
          {0x08,0x11,0x1F}, {0x0B,0x19,0x2C}, {0x13,0x2F,0x52}, {0x0E,0x25,0x40} },
    },
    /* 1: DP_ACCENT_SAGE (Salvia / Smeraldo morbido) */
    {
        { {0x0E,0x7C,0x5B}, {0xFF,0xFF,0xFF}, {0x0E,0x26,0x20}, {0x4F,0x69,0x61},
          {0xEE,0xF7,0xF4}, {0xDF,0xEF,0xE9}, {0xCB,0xEC,0xE0}, {0xBC,0xE3,0xD5} },
        { {0x48,0xCC,0x9F}, {0x05,0x1A,0x13}, {0xE9,0xF7,0xF2}, {0x93,0xB0,0xA6},
          {0x07,0x13,0x10}, {0x0B,0x1D,0x18}, {0x14,0x3F,0x34}, {0x0F,0x32,0x29} },
    },
    /* 2: DP_ACCENT_AMBER (Ambra / Rame caldo) */
    {
        { {0xB8,0x5A,0x08}, {0xFF,0xFF,0xFF}, {0x2B,0x1B,0x0E}, {0x6E,0x5B,0x4B},
          {0xFA,0xF4,0xEE}, {0xF2,0xE7,0xDB}, {0xF7,0xE0,0xC4}, {0xEE,0xD3,0xB2} },
        { {0xF5,0xA0,0x46}, {0x1C,0x0F,0x04}, {0xFA,0xF1,0xE8}, {0xB8,0xA4,0x91},
          {0x14,0x0E,0x08}, {0x1E,0x15,0x0C}, {0x46,0x2B,0x12}, {0x36,0x20,0x0D} },
    },
    /* 3: DP_ACCENT_LAVENDER (Lavanda / Indaco) */
    {
        { {0x58,0x42,0xE3}, {0xFF,0xFF,0xFF}, {0x1A,0x16,0x36}, {0x5D,0x58,0x7A},
          {0xF2,0xF0,0xFC}, {0xE6,0xE2,0xF8}, {0xDD,0xD8,0xFA}, {0xCE,0xC7,0xF5} },
        { {0x9D,0x8E,0xFF}, {0x0E,0x0A,0x24}, {0xEF,0xED,0xFC}, {0xA3,0x9E,0xC4},
          {0x0B,0x0A,0x1A}, {0x13,0x10,0x29}, {0x2A,0x22,0x5E}, {0x1F,0x19,0x48} },
    },
    /* 4: DP_ACCENT_GRAPHITE (Grafite monocromo) */
    {
        { {0x2B,0x39,0x4A}, {0xFF,0xFF,0xFF}, {0x14,0x1C,0x24}, {0x5A,0x65,0x72},
          {0xF1,0xF4,0xF8}, {0xE4,0xE9,0xF0}, {0xDA,0xE1,0xEB}, {0xCD,0xD6,0xE2} },
        { {0xC4,0xD2,0xE3}, {0x0A,0x0E,0x14}, {0xEC,0xF1,0xF6}, {0x95,0xA1,0xB0},
          {0x0A,0x0D,0x12}, {0x11,0x16,0x1F}, {0x23,0x2D,0x3D}, {0x1A,0x23,0x30} },
    },
    /* 5: DP_ACCENT_BURGUNDY (Borgogna / Bordeaux) */
    {
        { {0x8C,0x1D,0x45}, {0xFF,0xFF,0xFF}, {0x2B,0x10,0x1B}, {0x6E,0x4E,0x5B},
          {0xFA,0xF0,0xF4}, {0xF2,0xE1,0xE8}, {0xF3,0xD1,0xDE}, {0xEA,0xC0,0xD0} },
        { {0xE8,0x6B,0x94}, {0x1F,0x06,0x10}, {0xFB,0xEC,0xF1}, {0xBD,0x99,0xA6},
          {0x15,0x08,0x0E}, {0x20,0x0C,0x15}, {0x4C,0x17,0x2C}, {0x3A,0x11,0x22} },
    },
};

static dp_theme_mode_t g_mode = DP_THEME_LIGHT;
static dp_accent_id_t  g_accent = DP_ACCENT_ICE;
static dp_palette_t    g_active_palettes[2];
static dp_fonts_t      g_fonts;

static uint32_t       g_bg_pixels[2][DP_SCREEN_W * DP_SCREEN_H];
static lv_image_dsc_t g_bg_dsc[2];
static int            g_bg_cached_accent[2] = {-1, -1};

static const float k_bayer4[4][4] = {
    {-0.46875f,  0.03125f, -0.34375f,  0.15625f},
    { 0.28125f, -0.21875f,  0.40625f, -0.09375f},
    {-0.28125f,  0.21875f, -0.40625f,  0.09375f},
    { 0.46875f, -0.03125f,  0.34375f, -0.15625f},
};

static inline uint8_t clamp_u8(float v)
{
    if (v <= 0.0f) return 0;
    if (v >= 255.0f) return 255;
    return (uint8_t)(v + 0.5f);
}

static inline float smooth_radial(float dx, float dy, float rx, float ry)
{
    float d2 = (dx * dx) / (rx * rx) + (dy * dy) / (ry * ry);
    if (d2 >= 1.0f) return 0.0f;
    float t = 1.0f - d2;
    return t * t;
}

static void rebuild_palettes(void)
{
    for (int m = 0; m < 2; m++) {
        const accent_spec_t *s = &k_accents[g_accent][m];
        dp_palette_t *p = &g_active_palettes[m];

        p->mode      = (m == 0) ? DP_THEME_LIGHT : DP_THEME_DARK;
        p->accent_id = g_accent;
        p->ink       = lv_color_make(s->ink[0], s->ink[1], s->ink[2]);
        p->mute      = lv_color_make(s->mute[0], s->mute[1], s->mute[2]);
        p->acc       = lv_color_make(s->acc[0], s->acc[1], s->acc[2]);
        p->acc_soft  = p->acc;
        p->on_acc    = lv_color_make(s->on_acc[0], s->on_acc[1], s->on_acc[2]);

        if (m == 0) {
            p->glass_color  = lv_color_make(0xFF, 0xFF, 0xFF);
            p->glass_opa    = 148;
            p->edge_color   = lv_color_make(0xFF, 0xFF, 0xFF);
            p->edge_opa     = 230;
            p->line_color   = p->ink;
            p->line_opa     = 23;
            p->acc_soft_opa = 31;
            p->warm         = lv_color_make(0xA8, 0x4A, 0x08);
            p->ok           = lv_color_make(0x16, 0x83, 0x4F);
            p->shadow_color = lv_color_make(0x28, 0x3E, 0x56);
            p->shadow_opa   = 28;
            p->shadow_width = 28;
            p->shadow_ofs_y = 10;
        } else {
            p->glass_color  = lv_color_make(0xFF, 0xFF, 0xFF);
            p->glass_opa    = 18;
            p->edge_color   = lv_color_make(0xFF, 0xFF, 0xFF);
            p->edge_opa     = 33;
            p->line_color   = lv_color_make(0xFF, 0xFF, 0xFF);
            p->line_opa     = 23;
            p->acc_soft_opa = 46;
            p->warm         = lv_color_make(0xFF, 0xA0, 0x4D);
            p->ok           = lv_color_make(0x3D, 0xD6, 0x8C);
            p->shadow_color = lv_color_make(0x00, 0x00, 0x00);
            p->shadow_opa   = 97;
            p->shadow_width = 30;
            p->shadow_ofs_y = 12;
        }
    }
}

static void render_static_bg(dp_theme_mode_t mode)
{
    int idx = (mode == DP_THEME_DARK) ? 1 : 0;
    if (g_bg_cached_accent[idx] == (int)g_accent) {
        return;
    }

    const accent_spec_t *s = &k_accents[g_accent][idx];
    float r1_alpha = (idx == 0) ? 0.78f : 0.36f;
    float r2_alpha = (idx == 0) ? 0.72f : 0.30f;

    const float vx = 0.3420201f;
    const float vy = 0.9396926f;
    const float max_proj = (DP_SCREEN_W * vx) + (DP_SCREEN_H * vy);

    uint32_t *dst = g_bg_pixels[idx];

    for (int y = 0; y < DP_SCREEN_H; y++) {
        for (int x = 0; x < DP_SCREEN_W; x++) {
            float t = ((float)x * vx + (float)y * vy) / max_proj;
            if (t < 0.0f) t = 0.0f;
            if (t > 1.0f) t = 1.0f;

            float r = s->g0[0] + ((float)s->g1[0] - s->g0[0]) * t;
            float g = s->g0[1] + ((float)s->g1[1] - s->g0[1]) * t;
            float b = s->g0[2] + ((float)s->g1[2] - s->g0[2]) * t;

            float w1 = smooth_radial((float)x - 130.0f, (float)y - 75.0f, 440.0f, 340.0f) * r1_alpha;
            r += ((float)s->r1[0] - r) * w1;
            g += ((float)s->r1[1] - g) * w1;
            b += ((float)s->r1[2] - b) * w1;

            float w2 = smooth_radial((float)x - 680.0f, (float)y - 410.0f, 460.0f, 350.0f) * r2_alpha;
            r += ((float)s->r2[0] - r) * w2;
            g += ((float)s->r2[1] - g) * w2;
            b += ((float)s->r2[2] - b) * w2;

            float dither = k_bayer4[y & 3][x & 3];
            uint8_t R = clamp_u8(r + dither);
            uint8_t G = clamp_u8(g + dither);
            uint8_t B = clamp_u8(b + dither);

            dst[y * DP_SCREEN_W + x] = (0xFFu << 24) | ((uint32_t)R << 16) | ((uint32_t)G << 8) | (uint32_t)B;
        }
    }

    g_bg_dsc[idx].header.magic  = LV_IMAGE_HEADER_MAGIC;
    g_bg_dsc[idx].header.cf     = LV_COLOR_FORMAT_XRGB8888;
    g_bg_dsc[idx].header.flags  = 0;
    g_bg_dsc[idx].header.w      = DP_SCREEN_W;
    g_bg_dsc[idx].header.h      = DP_SCREEN_H;
    g_bg_dsc[idx].header.stride = DP_SCREEN_W * 4;
    g_bg_dsc[idx].data_size     = sizeof(g_bg_pixels[idx]);
    g_bg_dsc[idx].data          = (const uint8_t *)g_bg_pixels[idx];
    g_bg_cached_accent[idx]     = (int)g_accent;
}

void dp_theme_init(dp_theme_mode_t initial_mode, dp_accent_id_t initial_accent)
{
    g_mode   = (initial_mode == DP_THEME_DARK) ? DP_THEME_DARK : DP_THEME_LIGHT;
    g_accent = (initial_accent >= 0 && initial_accent < DP_ACCENT_COUNT) ? initial_accent : DP_ACCENT_ICE;

    g_fonts.label_11  = lv_tiny_ttf_create_data(inter_medium_ttf,  inter_medium_ttf_size,  11);
    g_fonts.reg_12    = lv_tiny_ttf_create_data(inter_regular_ttf, inter_regular_ttf_size, 12);
    g_fonts.reg_13    = lv_tiny_ttf_create_data(inter_regular_ttf, inter_regular_ttf_size, 13);
    g_fonts.med_14    = lv_tiny_ttf_create_data(inter_medium_ttf,  inter_medium_ttf_size,  14);
    g_fonts.num_18    = lv_tiny_ttf_create_data(inter_light_ttf,   inter_light_ttf_size,   18);
    g_fonts.num_24    = lv_tiny_ttf_create_data(inter_light_ttf,   inter_light_ttf_size,   24);
    g_fonts.num_30    = lv_tiny_ttf_create_data(inter_light_ttf,   inter_light_ttf_size,   30);
    g_fonts.num_32    = lv_tiny_ttf_create_data(inter_light_ttf,   inter_light_ttf_size,   32);
    g_fonts.num_46    = lv_tiny_ttf_create_data(inter_light_ttf,   inter_light_ttf_size,   46);
    g_fonts.num_64    = lv_tiny_ttf_create_data(inter_light_ttf,   inter_light_ttf_size,   64);
    g_fonts.num_96    = lv_tiny_ttf_create_data_ex(inter_light_ttf, inter_light_ttf_size,  96,
                                                   LV_FONT_KERNING_NONE, 24);
    g_fonts.clock_168 = lv_tiny_ttf_create_data_ex(inter_light_ttf, inter_light_ttf_size, 168,
                                                   LV_FONT_KERNING_NONE, 32);

    rebuild_palettes();
    render_static_bg(DP_THEME_LIGHT);
    render_static_bg(DP_THEME_DARK);
}

void dp_theme_set_mode(dp_theme_mode_t mode)
{
    g_mode = (mode == DP_THEME_DARK) ? DP_THEME_DARK : DP_THEME_LIGHT;
}

dp_theme_mode_t dp_theme_get_mode(void)
{
    return g_mode;
}

void dp_theme_set_accent(dp_accent_id_t accent)
{
    if (accent < 0 || accent >= DP_ACCENT_COUNT) {
        return;
    }
    g_accent = accent;
    rebuild_palettes();
}

dp_accent_id_t dp_theme_get_accent(void)
{
    return g_accent;
}

lv_color_t dp_theme_swatch_color(dp_accent_id_t accent, dp_theme_mode_t mode)
{
    if (accent < 0 || accent >= DP_ACCENT_COUNT) {
        accent = DP_ACCENT_ICE;
    }
    int m = (mode == DP_THEME_DARK) ? 1 : 0;
    const uint8_t *c = k_accents[accent][m].acc;
    return lv_color_make(c[0], c[1], c[2]);
}

const dp_palette_t *dp_theme_palette(void)
{
    return &g_active_palettes[g_mode == DP_THEME_DARK ? 1 : 0];
}

const dp_palette_t *dp_theme_palette_for(dp_theme_mode_t mode)
{
    return &g_active_palettes[mode == DP_THEME_DARK ? 1 : 0];
}

const dp_fonts_t *dp_theme_fonts(void)
{
    return &g_fonts;
}

const lv_image_dsc_t *dp_theme_bg_image(dp_theme_mode_t mode)
{
    int idx = (mode == DP_THEME_DARK) ? 1 : 0;
    render_static_bg(mode);
    return &g_bg_dsc[idx];
}

void dp_style_glass_panel(lv_obj_t *obj, const dp_palette_t *p, int32_t radius)
{
    lv_obj_remove_flag(obj, LV_OBJ_FLAG_SCROLLABLE);
    lv_obj_set_style_radius(obj, radius, 0);
    lv_obj_set_style_bg_color(obj, p->glass_color, 0);
    lv_obj_set_style_bg_opa(obj, p->glass_opa, 0);
    lv_obj_set_style_border_width(obj, 1, 0);
    lv_obj_set_style_border_color(obj, p->edge_color, 0);
    lv_obj_set_style_border_opa(obj, p->edge_opa, 0);
    lv_obj_set_style_shadow_color(obj, p->shadow_color, 0);
    lv_obj_set_style_shadow_opa(obj, p->shadow_opa, 0);
    lv_obj_set_style_shadow_width(obj, p->shadow_width, 0);
    lv_obj_set_style_shadow_ofs_x(obj, 0, 0);
    lv_obj_set_style_shadow_ofs_y(obj, p->shadow_ofs_y, 0);
    lv_obj_set_style_pad_all(obj, 0, 0);
}

void dp_style_section_label(lv_obj_t *lbl, const dp_palette_t *p)
{
    lv_obj_set_style_text_font(lbl, g_fonts.label_11, 0);
    lv_obj_set_style_text_color(lbl, p->mute, 0);
    lv_obj_set_style_text_letter_space(lbl, 1, 0);
}
