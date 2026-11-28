#include "settings.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef _WIN32
#include <dirent.h>
#endif

#define SETTINGS_FILE "desk_panel.cfg"

static const char *const k_cities[DP_CITY_PRESET_COUNT] = {
    "Catania", "Milano", "Roma", "Torino", "Napoli",
    "Palermo", "Bologna", "Firenze", "Venezia", "Bari",
};

static const float k_intervals[3] = {0.5f, 1.0f, 2.0f};

static dp_settings_t g_cfg;
static dp_rotation_cb_t g_rot_cb = NULL;

static void set_defaults(void)
{
    g_cfg.theme_mode   = 0;
    g_cfg.accent       = DP_ACCENT_ICE;
    g_cfg.lang         = DP_LANG_IT;
    g_cfg.brightness   = 100;
    g_cfg.auto_ambient = DP_AUTO_AMB_NEVER;
    g_cfg.warn_temp_c  = 80;
    g_cfg.interval_idx = 0;
    g_cfg.cpu_temp_opt = false;
    g_cfg.city_idx     = 0;
    g_cfg.flip_180     = false;
    g_cfg.lan_token[0] = '\0';
}

void dp_settings_init(void)
{
    set_defaults();

    FILE *fp = fopen(SETTINGS_FILE, "r");
    if (!fp) {
        return;
    }

    char line[128];
    while (fgets(line, (int)sizeof(line), fp)) {
        char *eq = strchr(line, '=');
        if (!eq) continue;
        *eq = '\0';
        const char *k = line;
        char *raw_v = eq + 1;
        size_t vlen = strlen(raw_v);
        while (vlen > 0 && (raw_v[vlen - 1] == '\n' || raw_v[vlen - 1] == '\r')) {
            raw_v[--vlen] = '\0';
        }
        int val = atoi(raw_v);

        if (strcmp(k, "theme") == 0 && (val == 0 || val == 1)) g_cfg.theme_mode = val;
        else if (strcmp(k, "accent") == 0 && val >= 0 && val < DP_ACCENT_COUNT) g_cfg.accent = val;
        else if (strcmp(k, "lang") == 0 && (val == 0 || val == 1)) g_cfg.lang = val;
        else if (strcmp(k, "brightness") == 0 && val >= 20 && val <= 100) g_cfg.brightness = val;
        else if (strcmp(k, "auto_ambient") == 0 && val >= 0 && val <= 3) g_cfg.auto_ambient = val;
        else if (strcmp(k, "warn_temp_c") == 0 && (val == 75 || val == 80 || val == 85)) g_cfg.warn_temp_c = val;
        else if (strcmp(k, "interval_idx") == 0 && val >= 0 && val <= 2) g_cfg.interval_idx = val;
        else if (strcmp(k, "cpu_temp_opt") == 0) g_cfg.cpu_temp_opt = (val != 0);
        else if (strcmp(k, "city_idx") == 0 && val >= 0 && val < DP_CITY_PRESET_COUNT) g_cfg.city_idx = val;
        else if (strcmp(k, "flip_180") == 0) g_cfg.flip_180 = (val != 0);
        else if (strcmp(k, "lan_token") == 0) {
            snprintf(g_cfg.lan_token, sizeof(g_cfg.lan_token), "%s", raw_v);
        }
    }
    fclose(fp);
}

dp_settings_t *dp_settings_get(void)
{
    return &g_cfg;
}

void dp_settings_save(void)
{
    FILE *fp = fopen(SETTINGS_FILE, "w");
    if (!fp) {
        return;
    }
    fprintf(fp, "theme=%d\n", g_cfg.theme_mode);
    fprintf(fp, "accent=%d\n", g_cfg.accent);
    fprintf(fp, "lang=%d\n", g_cfg.lang);
    fprintf(fp, "brightness=%d\n", g_cfg.brightness);
    fprintf(fp, "auto_ambient=%d\n", g_cfg.auto_ambient);
    fprintf(fp, "warn_temp_c=%d\n", g_cfg.warn_temp_c);
    fprintf(fp, "interval_idx=%d\n", g_cfg.interval_idx);
    fprintf(fp, "cpu_temp_opt=%d\n", g_cfg.cpu_temp_opt ? 1 : 0);
    fprintf(fp, "city_idx=%d\n", g_cfg.city_idx);
    fprintf(fp, "flip_180=%d\n", g_cfg.flip_180 ? 1 : 0);
    fprintf(fp, "lan_token=%s\n", g_cfg.lan_token);
    fclose(fp);
}

const char *dp_settings_city_name(int idx)
{
    if (idx < 0 || idx >= DP_CITY_PRESET_COUNT) {
        idx = 0;
    }
    return k_cities[idx];
}

float dp_settings_interval_sec(int idx)
{
    if (idx < 0 || idx > 2) {
        idx = 0;
    }
    return k_intervals[idx];
}

void dp_settings_set_rotation_cb(dp_rotation_cb_t cb)
{
    g_rot_cb = cb;
}

void dp_settings_apply_rotation(bool flip_180)
{
    g_cfg.flip_180 = flip_180;
    if (g_rot_cb) {
        g_rot_cb(flip_180);
    }
}

void dp_settings_apply_hw_backlight(int pct)
{
#ifndef _WIN32
    if (pct < 0) pct = 0;
    if (pct > 100) pct = 100;

    if (pct > 0) {
        FILE *ffb = fopen("/sys/class/graphics/fb0/blank", "w");
        if (ffb) {
            fprintf(ffb, "0\n");
            fclose(ffb);
        }
    }

    DIR *dir = opendir("/sys/class/backlight");
    if (!dir) {
        return;
    }

    struct dirent *ent;
    while ((ent = readdir(dir)) != NULL) {
        if (ent->d_name[0] == '.') {
            continue;
        }
        char max_p[320], cur_p[320], pwr_p[320];
        snprintf(max_p, sizeof(max_p), "/sys/class/backlight/%s/max_brightness", ent->d_name);
        snprintf(cur_p, sizeof(cur_p), "/sys/class/backlight/%s/brightness", ent->d_name);
        snprintf(pwr_p, sizeof(pwr_p), "/sys/class/backlight/%s/bl_power", ent->d_name);

        FILE *fmax = fopen(max_p, "r");
        if (!fmax) {
            continue;
        }
        int max_val = 255;
        if (fscanf(fmax, "%d", &max_val) != 1 || max_val <= 0) {
            max_val = 255;
        }
        fclose(fmax);

        FILE *fpwr = fopen(pwr_p, "w");
        if (fpwr) {
            /* FB_BLANK_UNBLANK = 0, FB_BLANK_POWERDOWN = 4 */
            fprintf(fpwr, "%d\n", (pct == 0) ? 4 : 0);
            fclose(fpwr);
        }

        FILE *fcur = fopen(cur_p, "w");
        if (fcur) {
            int target = 0;
            if (pct > 0) {
                target = (max_val * pct) / 100;
                if (target < 1) target = 1;
            }
            fprintf(fcur, "%d\n", target);
            fclose(fcur);
        }
        break;
    }
    closedir(dir);
#else
    (void)pct;
#endif
}

float dp_read_board_soc_temp_c(void)
{
#ifndef _WIN32
    FILE *fp = fopen("/sys/class/thermal/thermal_zone0/temp", "r");
    if (!fp) {
        return -1.0f;
    }
    int millideg = 0;
    if (fscanf(fp, "%d", &millideg) != 1) {
        fclose(fp);
        return -1.0f;
    }
    fclose(fp);
    return (float)millideg / 1000.0f;
#else
    return -1.0f;
#endif
}
