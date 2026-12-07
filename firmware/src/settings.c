#ifndef _WIN32
#define _DEFAULT_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif

#include "settings.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef _WIN32
#include <arpa/inet.h>
#include <dirent.h>
#include <ifaddrs.h>
#include <netinet/in.h>
#include <sys/utsname.h>
#include <time.h>
#include <unistd.h>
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
    g_cfg.theme_mode         = 0;
    g_cfg.accent             = DP_ACCENT_ICE;
    g_cfg.lang               = DP_LANG_IT;
    g_cfg.brightness         = 100;
    g_cfg.auto_ambient       = DP_AUTO_AMB_NEVER;
    g_cfg.warn_temp_c        = 80;
    g_cfg.interval_idx       = 0;
    g_cfg.cpu_temp_opt       = false;
    g_cfg.city_idx           = 0;
    g_cfg.flip_180           = false;
    g_cfg.user1_mic          = false;
    g_cfg.night_enabled      = false;
    g_cfg.night_start_min    = 23 * 60;
    g_cfg.night_end_min      = 7 * 60;
    g_cfg.night_brightness   = 20;
    g_cfg.gaming_auto_open   = true;
    g_cfg.gaming_full_bright = false;
    g_cfg.gaming_fps_window  = 1;
    g_cfg.gaming_summary     = true;
    g_cfg.lan_token[0]       = '\0';
    g_cfg.primary_pc[0]      = '\0';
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

        if (strcmp(k, "theme") == 0 && val >= 0 && val <= 2) g_cfg.theme_mode = val;
        else if (strcmp(k, "accent") == 0 && val >= 0 && val < DP_ACCENT_COUNT) g_cfg.accent = val;
        else if (strcmp(k, "lang") == 0 && (val == 0 || val == 1)) g_cfg.lang = val;
        else if (strcmp(k, "brightness") == 0 && val >= 20 && val <= 100) g_cfg.brightness = val;
        else if (strcmp(k, "auto_ambient") == 0 && val >= 0 && val <= 3) g_cfg.auto_ambient = val;
        else if (strcmp(k, "warn_temp_c") == 0 && (val == 75 || val == 80 || val == 85)) g_cfg.warn_temp_c = val;
        else if (strcmp(k, "interval_idx") == 0 && val >= 0 && val <= 2) g_cfg.interval_idx = val;
        else if (strcmp(k, "cpu_temp_opt") == 0) g_cfg.cpu_temp_opt = (val != 0);
        else if (strcmp(k, "city_idx") == 0 && val >= 0 && val < DP_CITY_PRESET_COUNT) g_cfg.city_idx = val;
        else if (strcmp(k, "flip_180") == 0) g_cfg.flip_180 = (val != 0);
        else if (strcmp(k, "user1_mic") == 0) g_cfg.user1_mic = (val != 0);
        else if (strcmp(k, "night_enabled") == 0) g_cfg.night_enabled = (val != 0);
        else if (strcmp(k, "night_start_min") == 0 && val >= 0 && val < 1440) g_cfg.night_start_min = val;
        else if (strcmp(k, "night_end_min") == 0 && val >= 0 && val < 1440) g_cfg.night_end_min = val;
        else if (strcmp(k, "night_brightness") == 0 && val >= 10 && val <= 80) g_cfg.night_brightness = val;
        else if (strcmp(k, "gaming_auto_open") == 0) g_cfg.gaming_auto_open = (val != 0);
        else if (strcmp(k, "gaming_full_bright") == 0) g_cfg.gaming_full_bright = (val != 0);
        else if (strcmp(k, "gaming_fps_window") == 0 && val >= 0 && val <= 2) g_cfg.gaming_fps_window = val;
        else if (strcmp(k, "gaming_summary") == 0) g_cfg.gaming_summary = (val != 0);
        else if (strcmp(k, "lan_token") == 0) {
            snprintf(g_cfg.lan_token, sizeof(g_cfg.lan_token), "%s", raw_v);
        } else if (strcmp(k, "primary_pc") == 0) {
            snprintf(g_cfg.primary_pc, sizeof(g_cfg.primary_pc), "%s", raw_v);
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
    fprintf(fp, "user1_mic=%d\n", g_cfg.user1_mic ? 1 : 0);
    fprintf(fp, "night_enabled=%d\n", g_cfg.night_enabled ? 1 : 0);
    fprintf(fp, "night_start_min=%d\n", g_cfg.night_start_min);
    fprintf(fp, "night_end_min=%d\n", g_cfg.night_end_min);
    fprintf(fp, "night_brightness=%d\n", g_cfg.night_brightness);
    fprintf(fp, "gaming_auto_open=%d\n", g_cfg.gaming_auto_open ? 1 : 0);
    fprintf(fp, "gaming_full_bright=%d\n", g_cfg.gaming_full_bright ? 1 : 0);
    fprintf(fp, "gaming_fps_window=%d\n", g_cfg.gaming_fps_window);
    fprintf(fp, "gaming_summary=%d\n", g_cfg.gaming_summary ? 1 : 0);
    fprintf(fp, "lan_token=%s\n", g_cfg.lan_token);
    fprintf(fp, "primary_pc=%s\n", g_cfg.primary_pc);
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

void dp_read_board_sys_diag(dp_board_sys_diag_t *out)
{
    if (!out) return;
    memset(out, 0, sizeof(*out));
    out->soc_temp = dp_read_board_soc_temp_c();

#ifndef _WIN32
    /* Sistema operativo / kernel */
    bool is_buildroot = false;
    FILE *fos = fopen("/etc/os-release", "r");
    if (fos) {
        char oline[128];
        while (fgets(oline, (int)sizeof(oline), fos)) {
            if (strstr(oline, "Buildroot") || strstr(oline, "buildroot")) {
                is_buildroot = true;
                break;
            }
        }
        fclose(fos);
    }
    const char *os_prefix = is_buildroot ? "Buildroot" : "OpenSTLinux";
    struct utsname uts;
    if (uname(&uts) == 0) {
        char kver[sizeof(uts.release)];
        snprintf(kver, sizeof(kver), "%s", uts.release);
        char *dash = strchr(kver, '-');
        if (dash) *dash = '\0';
        snprintf(out->os_name, sizeof(out->os_name), "%s %.32s", os_prefix, kver);
    } else {
        snprintf(out->os_name, sizeof(out->os_name), "%s", os_prefix);
    }

    /* CPU del processo desk_panel da /proc/self/stat */
    static uint64_t s_prev_ticks = 0;
    static uint64_t s_prev_ns = 0;
    FILE *fstat = fopen("/proc/self/stat", "r");
    if (fstat) {
        char sbuf[512];
        if (fgets(sbuf, (int)sizeof(sbuf), fstat)) {
            char *rp = strrchr(sbuf, ')');
            if (rp) {
                unsigned long utime = 0, stime = 0;
                int field = 3;
                char *tok = rp + 2;
                char *save = NULL;
                for (char *p = strtok_r(tok, " ", &save); p; p = strtok_r(NULL, " ", &save), field++) {
                    if (field == 14) utime = strtoul(p, NULL, 10);
                    else if (field == 15) { stime = strtoul(p, NULL, 10); break; }
                }
                struct timespec ts;
                clock_gettime(CLOCK_MONOTONIC, &ts);
                uint64_t now_ns = (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
                uint64_t cur_ticks = (uint64_t)(utime + stime);
                long hz = sysconf(_SC_CLK_TCK);
                if (hz <= 0) hz = 100;
                if (s_prev_ns > 0 && now_ns > s_prev_ns && cur_ticks >= s_prev_ticks) {
                    double dt = (double)(now_ns - s_prev_ns) / 1e9;
                    double cpu_s = (double)(cur_ticks - s_prev_ticks) / (double)hz;
                    int pct = (int)((cpu_s / dt) * 100.0 + 0.5);
                    if (pct < 0) pct = 0;
                    if (pct > 200) pct = 200;
                    out->cpu_pct = pct;
                }
                s_prev_ticks = cur_ticks;
                s_prev_ns = now_ns;
            }
        }
        fclose(fstat);
    }

    /* RAM da /proc/meminfo */
    FILE *fmem = fopen("/proc/meminfo", "r");
    if (fmem) {
        long tot_kb = 0, avail_kb = 0;
        char mbuf[128];
        while (fgets(mbuf, (int)sizeof(mbuf), fmem)) {
            long v = 0;
            if (sscanf(mbuf, "MemTotal: %ld kB", &v) == 1) tot_kb = v;
            else if (sscanf(mbuf, "MemAvailable: %ld kB", &v) == 1) avail_kb = v;
        }
        fclose(fmem);
        if (tot_kb > 0) {
            out->ram_total_mb = (int)(tot_kb / 1024);
            long used_kb = (avail_kb > 0 && avail_kb <= tot_kb) ? (tot_kb - avail_kb) : 0;
            out->ram_used_mb = (int)(used_kb / 1024);
        }
    }

    /* Uptime della board */
    FILE *fup = fopen("/proc/uptime", "r");
    if (fup) {
        double up = 0.0;
        if (fscanf(fup, "%lf", &up) == 1 && up >= 0.0) {
            out->uptime_s = (uint64_t)up;
        }
        fclose(fup);
    }

    /* Segnale Wi-Fi da /proc/net/wireless */
    FILE *fwl = fopen("/proc/net/wireless", "r");
    if (fwl) {
        char wbuf[256];
        int line_no = 0;
        while (fgets(wbuf, (int)sizeof(wbuf), fwl)) {
            line_no++;
            if (line_no <= 2) continue;
            char ifc[32] = "";
            int st = 0;
            double link = 0, level = 0, noise = 0;
            if (sscanf(wbuf, " %31[^:]: %d %lf %lf %lf", ifc, &st, &link, &level, &noise) >= 4) {
                int dbm = (int)(level > 0.0 ? (level - 256.0) : level);
                if (dbm < -10 && dbm > -110) {
                    out->wifi_dbm = dbm;
                    break;
                }
            }
        }
        fclose(fwl);
    }

    /* Indirizzo IPv4 attuale di wlan0 (vuoto se Wi-Fi non collegato) */
    struct ifaddrs *iflist = NULL;
    if (getifaddrs(&iflist) == 0) {
        for (struct ifaddrs *it = iflist; it; it = it->ifa_next) {
            if (!it->ifa_name || strcmp(it->ifa_name, "wlan0") != 0) continue;
            if (!it->ifa_addr || it->ifa_addr->sa_family != AF_INET) continue;
            const struct sockaddr_in *sin = (const struct sockaddr_in *)(const void *)it->ifa_addr;
            uint32_t hip = ntohl(sin->sin_addr.s_addr);
            if (hip == 0 || (hip >> 16) == 0xA9FEu) continue;
            inet_ntop(AF_INET, &sin->sin_addr, out->wifi_ip, (socklen_t)sizeof(out->wifi_ip));
            break;
        }
        freeifaddrs(iflist);
    }

    /* Stato SSH: su Buildroot controlla il flag /etc/desk_panel/ssh_enabled, su OpenSTLinux attivo */
    out->ssh_enabled = is_buildroot ? (access("/etc/desk_panel/ssh_enabled", F_OK) == 0) : true;
#else
    snprintf(out->os_name, sizeof(out->os_name), "Win32 Simulator");
    out->cpu_pct      = 6;
    out->soc_temp     = 41.2f;
    out->ram_used_mb  = 118;
    out->ram_total_mb = 385;
    out->uptime_s     = 4820;
    out->wifi_dbm     = -49;
    snprintf(out->wifi_ip, sizeof(out->wifi_ip), "192.168.1.135");
    out->ssh_enabled  = false;
#endif
}
