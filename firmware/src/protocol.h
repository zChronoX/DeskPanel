#ifndef DP_PROTOCOL_H
#define DP_PROTOCOL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define DP_WEATHER_MAX_DAYS  5
#define DP_WEATHER_MAX_HOURS 7
#define DP_AUDIO_MAX_CH      6
#define DP_SHORTCUT_MAX      8
#define DP_CPU_MAX_CORES     32
#define DP_PROC_MAX          5

typedef struct {
    int  hour;
    int  temp;
    int  code;
    bool night;
} dp_weather_hour_t;

typedef struct {
    char id[24];
    char name[24];
    int  vol;
    bool mute;
} dp_audio_ch_t;

typedef struct {
    char id[16];
    char title[32];
    char sub[24];
    char icon[16];
    bool active;
} dp_shortcut_t;

typedef struct {
    bool valid;
    bool active;
    bool rtss;
    char name[40];
    int  session_s;
    int  fps;
    int  fps_avg;
    int  fps_low1;
    int  ft_tenths; /* frametime in decimi di ms (es. 69 = 6,9 ms) */
    int  fps_win;   /* 0=5s, 1=30s, 2=Sessione */
} dp_gaming_t;

typedef struct {
    bool  valid;
    int   id;
    char  name[40];
    int   duration_s;
    bool  rtss;
    int   fps_avg;
    int   fps_low1;
    int   ft_avg_tenths;
    bool  has_cpu_temp_max;
    float cpu_temp_max;
    bool  has_gpu_temp_max;
    float gpu_temp_max;
    bool  has_gpu_load_avg;
    int   gpu_load_avg;
} dp_gaming_summary_t;

typedef struct {
    bool    valid;
    int64_t id;
    char    app[32];
    char    title[64];
    char    body[128];
    int     kind; /* 0 = other, 1 = message, 2 = call */
} dp_notify_t;

typedef struct {
    char name[24];
    int  val_x10;
    int  mb;
} dp_proc_item_t;

typedef struct {
    int version;
    char host[48];
    double ts;
    bool has_tz_off;
    int tz_off;
    bool has_idle_s;
    uint32_t idle_s;
    char token[24];

    /* CPU */
    float cpu_load;
    int cpu_freq_mhz;
    float cpu_temp;
    float cpu_power_w;
    bool has_cpu_freq;
    bool has_cpu_temp;
    bool has_cpu_power;
    int cpu_core_cnt;
    uint8_t cpu_cores[DP_CPU_MAX_CORES];

    /* RAM */
    float ram_used_pct;
    float ram_used_gb;
    float ram_total_gb;

    /* GPU */
    bool has_gpu;
    char gpu_name[64];
    float gpu_load;
    float gpu_temp;
    int gpu_vram_used_mb;
    int gpu_vram_total_mb;
    float gpu_power_w;
    int gpu_fan_pct;
    int gpu_clock_mhz;
    bool has_gpu_temp;
    bool has_gpu_power;
    bool has_gpu_fan;
    bool has_gpu_clock;

    /* Rete */
    float net_up_kbps;
    float net_down_kbps;
    bool has_net_ping;
    int net_ping_ms;
    bool net_ping_loss;

    /* Disco */
    float disk_read_mbps;
    float disk_write_mbps;
    float disk_sys_used_pct;
    bool has_disk_rw;
    bool has_disk_sys;

    /* Batteria */
    bool has_battery;
    int battery_pct;
    bool battery_plugged;

    /* Sessione multimediale + volume associato */
    bool has_media;
    char media_app[32];
    char media_title[96];
    char media_artist[72];
    bool media_playing;
    int media_pos_s;
    int media_dur_s;
    int media_art_id;
    bool has_media_art_rgb;
    uint8_t media_art_rgb[3];
    bool has_media_vol;
    char media_vol_id[24];
    char media_vol_name[24];
    int media_vol;
    bool media_mute;

    /* Meteo Open-Meteo */
    bool has_weather;
    char weather_city[40];
    float weather_temp;
    float weather_feels;
    bool has_weather_feels;
    int weather_code;
    bool weather_is_night;
    int weather_hum;
    float weather_wind_kmh;
    char weather_wind_dir[8];
    int weather_precip_pct;
    char weather_sunrise[8];
    char weather_sunset[8];
    float weather_hi;
    float weather_lo;
    int weather_hours_cnt;
    dp_weather_hour_t weather_hours[DP_WEATHER_MAX_HOURS];
    int weather_days_cnt;
    int weather_d_wday[DP_WEATHER_MAX_DAYS];
    int weather_d_code[DP_WEATHER_MAX_DAYS];
    int weather_d_hi[DP_WEATHER_MAX_DAYS];
    int weather_d_lo[DP_WEATHER_MAX_DAYS];
    int weather_d_pop[DP_WEATHER_MAX_DAYS];

    /* Mixer Audio per-app (Master + fino a 5 app) */
    int audio_cnt;
    dp_audio_ch_t audio_ch[DP_AUDIO_MAX_CH];

    /* Shortcuts configurati sul PC */
    int shortcut_cnt;
    dp_shortcut_t shortcuts[DP_SHORTCUT_MAX];

    /* Gaming + Processi su richiesta (Lotto C + Riepilogo J1 + Notifiche J3) */
    dp_gaming_t         gaming;
    dp_gaming_summary_t gaming_summary;
    dp_notify_t         notify;
    int                 cpu_proc_cnt;
    dp_proc_item_t cpu_procs[DP_PROC_MAX];
    int            gpu_proc_cnt;
    dp_proc_item_t gpu_procs[DP_PROC_MAX];

    /* Stato ricezione */
    bool valid;
    uint32_t rx_tick_ms;
} dp_metrics_t;

typedef struct {
    bool has_theme;
    int  theme_mode;
    bool has_accent;
    int  accent;
    bool has_lang;
    int  lang;
    bool has_brightness;
    int  brightness;
    bool has_auto_ambient;
    int  auto_ambient;
    bool has_warn_temp_c;
    int  warn_temp_c;
    bool has_interval_idx;
    int  interval_idx;
    bool has_flip_180;
    bool flip_180;
    bool has_user1_mic;
    bool user1_mic;
    bool has_night_enabled;
    bool night_enabled;
    bool has_night_start_min;
    int  night_start_min;
    bool has_night_end_min;
    int  night_end_min;
    bool has_night_brightness;
    int  night_brightness;
    bool has_gaming_auto_open;
    bool gaming_auto_open;
    bool has_gaming_full_bright;
    bool gaming_full_bright;
    bool has_gaming_fps_window;
    int  gaming_fps_window;
    bool has_gaming_summary;
    bool gaming_summary;
    bool has_power_cmd;
    int  power_cmd; /* 0 = wake, 1 = ambient, 2 = blackout, 3 = restart_panel, 4 = reboot_board */
    bool has_lan_token;
    char lan_token[24];
    bool has_primary_pc;
    char primary_pc[48];
    char prev_token[24];
    char token[24];
} dp_board_cfg_cmd_t;

bool dp_parse_metrics_json(const char *line, dp_metrics_t *out);

/**
 * Copia src in dst con l'escape JSON (virgolette, backslash, caratteri di controllo), senza
 * virgolette esterne. Tronca senza spezzare una sequenza di escape. Restituisce dst.
 */
const char *dp_json_escape(char *dst, size_t cap, const char *src);
bool dp_parse_board_cfg_cmd(const char *line, dp_board_cfg_cmd_t *out);
bool dp_gaming_summary_should_show(int last_shown_id, const dp_gaming_summary_t *sum, bool enabled);
void dp_format_cpu_footer(char *buf, size_t cap,
                          bool has_freq, int freq_mhz,
                          bool has_power, float power_w);

#endif /* DP_PROTOCOL_H */
