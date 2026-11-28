#ifndef DP_SETTINGS_H
#define DP_SETTINGS_H

#include <stdbool.h>
#include <stdint.h>

typedef enum {
    DP_ACCENT_ICE      = 0,
    DP_ACCENT_SAGE     = 1,
    DP_ACCENT_AMBER    = 2,
    DP_ACCENT_LAVENDER = 3,
    DP_ACCENT_GRAPHITE = 4,
    DP_ACCENT_BURGUNDY = 5,
    DP_ACCENT_COUNT    = 6,
} dp_accent_id_t;

typedef enum {
    DP_LANG_IT = 0,
    DP_LANG_EN = 1,
} dp_lang_t;

typedef enum {
    DP_AUTO_AMB_NEVER = 0,
    DP_AUTO_AMB_5M    = 1,
    DP_AUTO_AMB_15M   = 2,
    DP_AUTO_AMB_NO_PC = 3,
} dp_auto_ambient_t;

#define DP_CITY_PRESET_COUNT 10

typedef void (*dp_rotation_cb_t)(bool flip_180);

typedef struct {
    int  theme_mode;    /* 0=Chiaro, 1=Scuro */
    int  accent;        /* dp_accent_id_t 0..5 */
    int  lang;          /* dp_lang_t 0=IT, 1=EN */
    int  brightness;    /* 20..100 (%) */
    int  auto_ambient;  /* dp_auto_ambient_t 0..3 */
    int  warn_temp_c;   /* 75, 80, 85 (°C) */
    int  interval_idx;  /* 0=0.5s, 1=1.0s, 2=2.0s */
    bool cpu_temp_opt;  /* PawnIO ON/OFF */
    int  city_idx;      /* Indice citta' predefinita (0 = Catania) */
    bool flip_180;      /* Ruota di 180° l'orientamento orizzontale sulla MP157 (90° vs 270°) */
    char lan_token[24]; /* Token opzionale di sicurezza LAN (vuoto = accesso libero sulla rete di casa) */
} dp_settings_t;

void dp_settings_init(void);
dp_settings_t *dp_settings_get(void);
void dp_settings_save(void);

const char *dp_settings_city_name(int idx);
float dp_settings_interval_sec(int idx);

void dp_settings_apply_hw_backlight(int pct);
void dp_settings_set_rotation_cb(dp_rotation_cb_t cb);
void dp_settings_apply_rotation(bool flip_180);

float dp_read_board_soc_temp_c(void);

#endif /* DP_SETTINGS_H */
