#include "protocol.h"
#include "ui_cover.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const char *skip_ws(const char *p, const char *end)
{
    while (p < end && (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n')) {
        p++;
    }
    return p;
}

static const char *find_key_value(const char *start, const char *end, const char *key)
{
    size_t klen = strlen(key);
    int depth = 0;
    bool in_str = false;

    for (const char *p = start; p < end; p++) {
        char c = *p;
        if (in_str) {
            if (c == '\\' && (p + 1) < end) {
                p++;
            } else if (c == '"') {
                in_str = false;
            }
            continue;
        }
        if (c == '"') {
            if (depth == 1 && (size_t)(end - (p + 1)) > klen &&
                memcmp(p + 1, key, klen) == 0 && p[1 + klen] == '"') {
                const char *after = skip_ws(p + 2 + klen, end);
                if (after < end && *after == ':') {
                    return skip_ws(after + 1, end);
                }
            }
            in_str = true;
        } else if (c == '{' || c == '[') {
            depth++;
        } else if (c == '}' || c == ']') {
            depth--;
        }
    }
    return NULL;
}

static bool extract_matching_brace(const char *v, const char *end, char open_ch, char close_ch,
                                   const char **sub_start, const char **sub_end)
{
    if (!v || v >= end || *v != open_ch) {
        return false;
    }
    int depth = 0;
    bool in_str = false;
    for (const char *p = v; p < end; p++) {
        char c = *p;
        if (in_str) {
            if (c == '\\' && (p + 1) < end) {
                p++;
            } else if (c == '"') {
                in_str = false;
            }
            continue;
        }
        if (c == '"') {
            in_str = true;
        } else if (c == open_ch) {
            depth++;
        } else if (c == close_ch) {
            depth--;
            if (depth == 0) {
                *sub_start = v;
                *sub_end = p + 1;
                return true;
            }
        }
    }
    return false;
}

static bool extract_subobject(const char *start, const char *end, const char *key,
                              const char **sub_start, const char **sub_end)
{
    const char *v = find_key_value(start, end, key);
    return extract_matching_brace(v, end, '{', '}', sub_start, sub_end);
}

static bool extract_subarray(const char *start, const char *end, const char *key,
                             const char **arr_start, const char **arr_end)
{
    const char *v = find_key_value(start, end, key);
    return extract_matching_brace(v, end, '[', ']', arr_start, arr_end);
}

/* Estrae il prossimo oggetto `{...}` al primo livello di un array JSON */
static bool next_object_in_array(const char **cursor, const char *arr_end,
                                 const char **obj_start, const char **obj_end)
{
    const char *p = *cursor;
    while (p < arr_end && *p != '{' && *p != ']') {
        p++;
    }
    if (p >= arr_end || *p != '{') {
        return false;
    }
    if (!extract_matching_brace(p, arr_end, '{', '}', obj_start, obj_end)) {
        return false;
    }
    *cursor = *obj_end;
    return true;
}

static bool read_double_field(const char *start, const char *end, const char *key, double *out)
{
    const char *v = find_key_value(start, end, key);
    if (!v || v >= end) {
        return false;
    }
    if ((end - v) >= 4 && memcmp(v, "null", 4) == 0) {
        return false;
    }
    char *endptr = NULL;
    double val = strtod(v, &endptr);
    if (endptr == v) {
        return false;
    }
    *out = val;
    return true;
}

static bool read_float_field(const char *start, const char *end, const char *key, float *out)
{
    double tmp = 0.0;
    if (!read_double_field(start, end, key, &tmp)) {
        return false;
    }
    *out = (float)tmp;
    return true;
}

static bool read_int_field(const char *start, const char *end, const char *key, int *out)
{
    double tmp = 0.0;
    if (!read_double_field(start, end, key, &tmp)) {
        return false;
    }
    *out = (int)(tmp >= 0.0 ? (tmp + 0.5) : (tmp - 0.5));
    return true;
}

static bool read_i64_field(const char *start, const char *end, const char *key, int64_t *out)
{
    const char *v = find_key_value(start, end, key);
    if (!v || v >= end) {
        return false;
    }
    if ((end - v) >= 4 && memcmp(v, "null", 4) == 0) {
        return false;
    }
    char *endptr = NULL;
    long long val = strtoll(v, &endptr, 10);
    if (endptr == v) {
        return false;
    }
    *out = (int64_t)val;
    return true;
}

static bool read_bool_field(const char *start, const char *end, const char *key, bool *out)
{
    const char *v = find_key_value(start, end, key);
    if (!v || v >= end) {
        return false;
    }
    if ((end - v) >= 4 && memcmp(v, "true", 4) == 0) {
        *out = true;
        return true;
    }
    if ((end - v) >= 5 && memcmp(v, "false", 5) == 0) {
        *out = false;
        return true;
    }
    return false;
}

static int hex_nibble(char c)
{
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return 10 + (c - 'a');
    if (c >= 'A' && c <= 'F') return 10 + (c - 'A');
    return -1;
}

static size_t encode_utf8(uint32_t cp, char *dst, size_t rem)
{
    if (cp < 0x80) {
        if (rem < 1) return 0;
        dst[0] = (char)cp;
        return 1;
    } else if (cp < 0x800) {
        if (rem < 2) return 0;
        dst[0] = (char)(0xC0 | (cp >> 6));
        dst[1] = (char)(0x80 | (cp & 0x3F));
        return 2;
    } else {
        if (rem < 3) return 0;
        dst[0] = (char)(0xE0 | (cp >> 12));
        dst[1] = (char)(0x80 | ((cp >> 6) & 0x3F));
        dst[2] = (char)(0x80 | (cp & 0x3F));
        return 3;
    }
}

static bool read_string_field(const char *start, const char *end, const char *key, char *buf, size_t cap)
{
    if (cap == 0) {
        return false;
    }
    const char *v = find_key_value(start, end, key);
    if (!v || v >= end || *v != '"') {
        return false;
    }
    v++;
    size_t i = 0;
    while (v < end && *v != '"') {
        if (*v == '\\' && (v + 1) < end) {
            v++;
            if (*v == 'u' && (v + 4) < end) {
                int h0 = hex_nibble(v[1]);
                int h1 = hex_nibble(v[2]);
                int h2 = hex_nibble(v[3]);
                int h3 = hex_nibble(v[4]);
                if (h0 >= 0 && h1 >= 0 && h2 >= 0 && h3 >= 0) {
                    uint32_t cp = (uint32_t)((h0 << 12) | (h1 << 8) | (h2 << 4) | h3);
                    i += encode_utf8(cp, buf + i, cap - 1 - i);
                    v += 5;
                    continue;
                }
            }
            char esc = *v;
            if (esc == 'n' || esc == 't') esc = ' ';
            if (i + 1 < cap) {
                buf[i++] = esc;
            }
            v++;
            continue;
        }
        if (i + 1 < cap) {
            buf[i++] = *v;
        }
        v++;
    }
    buf[i] = '\0';
    return (v < end && *v == '"');
}

static int read_int_array(const char *start, const char *end, const char *key, int *arr, int max_cnt)
{
    const char *v = find_key_value(start, end, key);
    if (!v || v >= end || *v != '[') {
        return 0;
    }
    v++;
    int cnt = 0;
    while (v < end && *v != ']' && cnt < max_cnt) {
        v = skip_ws(v, end);
        if (v >= end || *v == ']') {
            break;
        }
        char *endptr = NULL;
        double val = strtod(v, &endptr);
        if (endptr == v) {
            break;
        }
        arr[cnt++] = (int)(val >= 0.0 ? (val + 0.5) : (val - 0.5));
        v = skip_ws(endptr, end);
        if (v < end && *v == ',') {
            v++;
        }
    }
    return cnt;
}

bool dp_parse_metrics_json(const char *line, dp_metrics_t *out)
{
    if (!line || !out) {
        return false;
    }
    size_t len = strlen(line);
    const char *start = skip_ws(line, line + len);
    const char *end = line + len;
    if (start >= end || *start != '{') {
        return false;
    }

    dp_metrics_t m;
    memset(&m, 0, sizeof(m));

    if (!read_int_field(start, end, "v", &m.version)) {
        return false;
    }
    read_string_field(start, end, "host", m.host, sizeof(m.host));
    read_double_field(start, end, "ts", &m.ts);
    m.has_tz_off = read_int_field(start, end, "tz_off", &m.tz_off);
    {
        int idle_val = 0;
        if (read_int_field(start, end, "idle_s", &idle_val) && idle_val >= 0) {
            m.has_idle_s = true;
            m.idle_s     = (uint32_t)idle_val;
        }
    }
    read_string_field(start, end, "token", m.token, sizeof(m.token));

    const char *s0 = NULL;
    const char *s1 = NULL;

    if (extract_subobject(start, end, "cpu", &s0, &s1)) {
        read_float_field(s0, s1, "load", &m.cpu_load);
        m.has_cpu_freq = read_int_field(s0, s1, "freq_mhz", &m.cpu_freq_mhz) ||
                         read_int_field(s0, s1, "clk_mhz", &m.cpu_freq_mhz);
        m.has_cpu_temp = read_float_field(s0, s1, "temp", &m.cpu_temp);
        float cpu_pw = 0.0f;
        if (read_float_field(s0, s1, "power_w", &cpu_pw) && cpu_pw > 0.0f && cpu_pw <= 500.0f) {
            m.cpu_power_w   = cpu_pw;
            m.has_cpu_power = true;
        }

        int raw_cores[DP_CPU_MAX_CORES];
        int nc = read_int_array(s0, s1, "cores", raw_cores, DP_CPU_MAX_CORES);
        m.cpu_core_cnt = nc;
        for (int i = 0; i < nc; i++) {
            int c = raw_cores[i];
            if (c < 0) c = 0;
            if (c > 100) c = 100;
            m.cpu_cores[i] = (uint8_t)c;
        }
    }

    if (extract_subobject(start, end, "ram", &s0, &s1)) {
        read_float_field(s0, s1, "used_pct", &m.ram_used_pct);
        read_float_field(s0, s1, "used_gb", &m.ram_used_gb);
        read_float_field(s0, s1, "total_gb", &m.ram_total_gb);
    }

    if (extract_subobject(start, end, "gpu", &s0, &s1)) {
        m.has_gpu = true;
        read_string_field(s0, s1, "name", m.gpu_name, sizeof(m.gpu_name));
        read_float_field(s0, s1, "load", &m.gpu_load);
        m.has_gpu_temp = read_float_field(s0, s1, "temp", &m.gpu_temp);
        read_int_field(s0, s1, "vram_used_mb", &m.gpu_vram_used_mb);
        read_int_field(s0, s1, "vram_total_mb", &m.gpu_vram_total_mb);
        m.has_gpu_power = read_float_field(s0, s1, "power_w", &m.gpu_power_w);
        m.has_gpu_fan = read_int_field(s0, s1, "fan_pct", &m.gpu_fan_pct);
        m.has_gpu_clock = read_int_field(s0, s1, "clock_mhz", &m.gpu_clock_mhz);
    }

    if (extract_subobject(start, end, "net", &s0, &s1)) {
        read_float_field(s0, s1, "up_kbps", &m.net_up_kbps);
        read_float_field(s0, s1, "down_kbps", &m.net_down_kbps);
        m.has_net_ping = read_int_field(s0, s1, "ping_ms", &m.net_ping_ms);
        read_bool_field(s0, s1, "ping_loss", &m.net_ping_loss);
    }

    if (extract_subobject(start, end, "disk", &s0, &s1)) {
        bool r = read_float_field(s0, s1, "read_mbps", &m.disk_read_mbps);
        bool w = read_float_field(s0, s1, "write_mbps", &m.disk_write_mbps);
        m.has_disk_rw = (r && w);
        m.has_disk_sys = read_float_field(s0, s1, "sys_used_pct", &m.disk_sys_used_pct);
    }

    if (extract_subobject(start, end, "battery", &s0, &s1)) {
        m.has_battery = read_int_field(s0, s1, "pct", &m.battery_pct);
        read_bool_field(s0, s1, "plugged", &m.battery_plugged);
    }

    if (extract_subobject(start, end, "media", &s0, &s1)) {
        read_string_field(s0, s1, "title", m.media_title, sizeof(m.media_title));
        read_string_field(s0, s1, "artist", m.media_artist, sizeof(m.media_artist));
        read_string_field(s0, s1, "app", m.media_app, sizeof(m.media_app));
        read_bool_field(s0, s1, "playing", &m.media_playing);
        read_int_field(s0, s1, "pos_s", &m.media_pos_s);
        read_int_field(s0, s1, "dur_s", &m.media_dur_s);
        m.has_media = (m.media_title[0] != '\0');

        read_int_field(s0, s1, "art_id", &m.media_art_id);
        int rgb[3];
        if (read_int_array(s0, s1, "art_rgb", rgb, 3) == 3) {
            for (int i = 0; i < 3; i++) {
                int v = rgb[i];
                if (v < 0) v = 0;
                if (v > 255) v = 255;
                m.media_art_rgb[i] = (uint8_t)v;
            }
            m.has_media_art_rgb = true;
        }
        if (m.media_art_id > 0) {
            const char *bv = find_key_value(s0, s1, "art_b64");
            if (bv && bv < s1 && *bv == '"') {
                bv++;
                const char *be = bv;
                while (be < s1 && *be != '"') {
                    be++;
                }
                if (be < s1 && *be == '"') {
                    dp_cover_store_jpeg_b64(m.media_art_id, bv, (size_t)(be - bv));
                }
            }
        }

        m.has_media_vol = read_int_field(s0, s1, "vol", &m.media_vol);
        read_string_field(s0, s1, "vol_id", m.media_vol_id, sizeof(m.media_vol_id));
        read_string_field(s0, s1, "vol_name", m.media_vol_name, sizeof(m.media_vol_name));
        read_bool_field(s0, s1, "mute", &m.media_mute);
    }

    if (extract_subobject(start, end, "weather", &s0, &s1)) {
        m.has_weather = read_float_field(s0, s1, "temp", &m.weather_temp);
        read_string_field(s0, s1, "city", m.weather_city, sizeof(m.weather_city));
        m.has_weather_feels = read_float_field(s0, s1, "feels", &m.weather_feels);
        read_int_field(s0, s1, "code", &m.weather_code);
        read_bool_field(s0, s1, "is_night", &m.weather_is_night);
        read_int_field(s0, s1, "hum", &m.weather_hum);
        read_float_field(s0, s1, "wind_kmh", &m.weather_wind_kmh);
        read_string_field(s0, s1, "wind_dir", m.weather_wind_dir, sizeof(m.weather_wind_dir));
        read_int_field(s0, s1, "precip_pct", &m.weather_precip_pct);
        read_string_field(s0, s1, "sunrise", m.weather_sunrise, sizeof(m.weather_sunrise));
        read_string_field(s0, s1, "sunset", m.weather_sunset, sizeof(m.weather_sunset));
        read_float_field(s0, s1, "hi", &m.weather_hi);
        read_float_field(s0, s1, "lo", &m.weather_lo);

        const char *h0 = NULL, *h1 = NULL;
        if (extract_subarray(s0, s1, "hourly", &h0, &h1)) {
            const char *cur = h0 + 1;
            const char *o0 = NULL, *o1 = NULL;
            while (m.weather_hours_cnt < DP_WEATHER_MAX_HOURS && next_object_in_array(&cur, h1, &o0, &o1)) {
                dp_weather_hour_t *hr = &m.weather_hours[m.weather_hours_cnt];
                if (read_int_field(o0, o1, "hour", &hr->hour) &&
                    read_int_field(o0, o1, "temp", &hr->temp)) {
                    read_int_field(o0, o1, "code", &hr->code);
                    read_bool_field(o0, o1, "night", &hr->night);
                    m.weather_hours_cnt++;
                }
            }
        }

        int n_w = read_int_array(s0, s1, "d_wday", m.weather_d_wday, DP_WEATHER_MAX_DAYS);
        int n_c = read_int_array(s0, s1, "d_code", m.weather_d_code, DP_WEATHER_MAX_DAYS);
        int n_h = read_int_array(s0, s1, "d_hi",   m.weather_d_hi,   DP_WEATHER_MAX_DAYS);
        int n_l = read_int_array(s0, s1, "d_lo",   m.weather_d_lo,   DP_WEATHER_MAX_DAYS);
        read_int_array(s0, s1, "d_pop", m.weather_d_pop, DP_WEATHER_MAX_DAYS);
        int cnt = n_w;
        if (n_c < cnt) cnt = n_c;
        if (n_h < cnt) cnt = n_h;
        if (n_l < cnt) cnt = n_l;
        m.weather_days_cnt = cnt;
    }

    if (extract_subarray(start, end, "audio", &s0, &s1)) {
        const char *cur = s0 + 1;
        const char *o0 = NULL, *o1 = NULL;
        while (m.audio_cnt < DP_AUDIO_MAX_CH && next_object_in_array(&cur, s1, &o0, &o1)) {
            dp_audio_ch_t *ch = &m.audio_ch[m.audio_cnt];
            if (read_string_field(o0, o1, "id", ch->id, sizeof(ch->id))) {
                read_string_field(o0, o1, "name", ch->name, sizeof(ch->name));
                read_int_field(o0, o1, "vol", &ch->vol);
                read_bool_field(o0, o1, "mute", &ch->mute);
                m.audio_cnt++;
            }
        }
    }

    if (extract_subarray(start, end, "shortcuts", &s0, &s1)) {
        const char *cur = s0 + 1;
        const char *o0 = NULL, *o1 = NULL;
        while (m.shortcut_cnt < DP_SHORTCUT_MAX && next_object_in_array(&cur, s1, &o0, &o1)) {
            dp_shortcut_t *sc = &m.shortcuts[m.shortcut_cnt];
            if (read_string_field(o0, o1, "id", sc->id, sizeof(sc->id))) {
                read_string_field(o0, o1, "title", sc->title, sizeof(sc->title));
                read_string_field(o0, o1, "sub", sc->sub, sizeof(sc->sub));
                read_string_field(o0, o1, "icon", sc->icon, sizeof(sc->icon));
                read_bool_field(o0, o1, "active", &sc->active);
                m.shortcut_cnt++;
            }
        }
    }

    if (extract_subobject(start, end, "gaming", &s0, &s1)) {
        m.gaming.valid = true;
        read_bool_field(s0, s1, "active", &m.gaming.active);
        read_bool_field(s0, s1, "rtss", &m.gaming.rtss);
        read_string_field(s0, s1, "name", m.gaming.name, sizeof(m.gaming.name));
        read_int_field(s0, s1, "session_s", &m.gaming.session_s);
        read_int_field(s0, s1, "fps", &m.gaming.fps);
        read_int_field(s0, s1, "fps_avg", &m.gaming.fps_avg);
        read_int_field(s0, s1, "fps_low1", &m.gaming.fps_low1);
        float ft_ms = 0.0f;
        if (read_float_field(s0, s1, "frametime_ms", &ft_ms)) {
            m.gaming.ft_tenths = (int)(ft_ms * 10.0f + 0.5f);
        }
        read_int_field(s0, s1, "fps_win", &m.gaming.fps_win);
    }

    if (extract_subobject(start, end, "gaming_summary", &s0, &s1)) {
        dp_gaming_summary_t gs;
        memset(&gs, 0, sizeof(gs));
        int gid = 0, gdur = 0;
        if (read_int_field(s0, s1, "id", &gid) && gid > 0 &&
            read_int_field(s0, s1, "duration_s", &gdur) && gdur >= 60) {
            gs.valid      = true;
            gs.id         = gid;
            gs.duration_s = gdur;
            read_string_field(s0, s1, "name", gs.name, sizeof(gs.name));
            read_bool_field(s0, s1, "rtss", &gs.rtss);
            read_int_field(s0, s1, "fps_avg", &gs.fps_avg);
            read_int_field(s0, s1, "fps_low1", &gs.fps_low1);
            float ft_avg = 0.0f;
            if (read_float_field(s0, s1, "frametime_avg_ms", &ft_avg) && ft_avg > 0.0f) {
                gs.ft_avg_tenths = (int)(ft_avg * 10.0f + 0.5f);
            }
            if (read_float_field(s0, s1, "cpu_temp_max", &gs.cpu_temp_max)) {
                gs.has_cpu_temp_max = true;
            }
            if (read_float_field(s0, s1, "gpu_temp_max", &gs.gpu_temp_max)) {
                gs.has_gpu_temp_max = true;
            }
            if (read_int_field(s0, s1, "gpu_load_avg", &gs.gpu_load_avg)) {
                gs.has_gpu_load_avg = true;
            }
            m.gaming_summary = gs;
        }
    }

    if (extract_subobject(start, end, "notify", &s0, &s1)) {
        dp_notify_t nt;
        memset(&nt, 0, sizeof(nt));
        int64_t nid = 0;
        if (read_i64_field(s0, s1, "id", &nid) && nid > 0 &&
            read_string_field(s0, s1, "app", nt.app, sizeof(nt.app)) &&
            nt.app[0] != '\0') {
            nt.valid = true;
            nt.id = nid;
            read_string_field(s0, s1, "title", nt.title, sizeof(nt.title));
            read_string_field(s0, s1, "body", nt.body, sizeof(nt.body));
            char kind_s[16] = {0};
            if (read_string_field(s0, s1, "kind", kind_s, sizeof(kind_s))) {
                if (strcmp(kind_s, "call") == 0) nt.kind = 2;
                else if (strcmp(kind_s, "message") == 0) nt.kind = 1;
                else nt.kind = 0;
            }
            m.notify = nt;
        }
    }

    if (extract_subarray(start, end, "cpu_procs", &s0, &s1)) {
        const char *cur = s0 + 1;
        const char *o0 = NULL, *o1 = NULL;
        while (m.cpu_proc_cnt < DP_PROC_MAX && next_object_in_array(&cur, s1, &o0, &o1)) {
            dp_proc_item_t *it = &m.cpu_procs[m.cpu_proc_cnt];
            float pct = 0.0f;
            if (read_string_field(o0, o1, "n", it->name, sizeof(it->name)) &&
                read_float_field(o0, o1, "v", &pct)) {
                it->val_x10 = (int)(pct * 10.0f + 0.5f);
                m.cpu_proc_cnt++;
            }
        }
    }

    if (extract_subarray(start, end, "gpu_procs", &s0, &s1)) {
        const char *cur = s0 + 1;
        const char *o0 = NULL, *o1 = NULL;
        while (m.gpu_proc_cnt < DP_PROC_MAX && next_object_in_array(&cur, s1, &o0, &o1)) {
            dp_proc_item_t *it = &m.gpu_procs[m.gpu_proc_cnt];
            if (read_string_field(o0, o1, "n", it->name, sizeof(it->name)) &&
                read_int_field(o0, o1, "mb", &it->mb)) {
                m.gpu_proc_cnt++;
            }
        }
    }

    m.valid = true;
    *out = m;
    return true;
}

bool dp_parse_board_cfg_cmd(const char *line, dp_board_cfg_cmd_t *out)
{
    if (!line || !out) {
        return false;
    }
    size_t len = strlen(line);
    const char *start = skip_ws(line, line + len);
    const char *end = line + len;
    if (start >= end || *start != '{') {
        return false;
    }

    char cmd_name[32];
    if (!read_string_field(start, end, "cmd", cmd_name, sizeof(cmd_name)) ||
        (strcmp(cmd_name, "set_board_cfg") != 0 && strcmp(cmd_name, "power_ctl") != 0)) {
        return false;
    }

    dp_board_cfg_cmd_t c;
    memset(&c, 0, sizeof(c));
    int v = 0;
    bool b = false;

    read_string_field(start, end, "token", c.token, sizeof(c.token));
    read_string_field(start, end, "prev_token", c.prev_token, sizeof(c.prev_token));
    if (read_string_field(start, end, "lan_token", c.lan_token, sizeof(c.lan_token))) {
        c.has_lan_token = true;
    }
    if (find_key_value(start, end, "primary_pc") != NULL) {
        c.has_primary_pc = read_string_field(start, end, "primary_pc", c.primary_pc, sizeof(c.primary_pc));
    }

    char pmode[24];
    if (read_string_field(start, end, "power_mode", pmode, sizeof(pmode))) {
        if (strcmp(pmode, "wake") == 0) {
            c.has_power_cmd = true;
            c.power_cmd = 0;
        } else if (strcmp(pmode, "ambient") == 0) {
            c.has_power_cmd = true;
            c.power_cmd = 1;
        } else if (strcmp(pmode, "blackout") == 0) {
            c.has_power_cmd = true;
            c.power_cmd = 2;
        } else if (strcmp(pmode, "restart_panel") == 0) {
            c.has_power_cmd = true;
            c.power_cmd = 3;
        } else if (strcmp(pmode, "reboot_board") == 0) {
            c.has_power_cmd = true;
            c.power_cmd = 4;
        }
    } else if (read_int_field(start, end, "power_cmd", &v) && v >= 0 && v <= 4) {
        c.has_power_cmd = true;
        c.power_cmd = v;
    }

    if (read_int_field(start, end, "theme", &v) && v >= 0 && v <= 2) {
        c.has_theme = true;
        c.theme_mode = v;
    }
    if (read_int_field(start, end, "accent", &v) && v >= 0 && v < 6) {
        c.has_accent = true;
        c.accent = v;
    }
    if (read_int_field(start, end, "lang", &v) && (v == 0 || v == 1)) {
        c.has_lang = true;
        c.lang = v;
    }
    if (read_int_field(start, end, "brightness", &v) && v >= 20 && v <= 100) {
        c.has_brightness = true;
        c.brightness = v;
    }
    if (read_int_field(start, end, "auto_ambient", &v) && v >= 0 && v <= 3) {
        c.has_auto_ambient = true;
        c.auto_ambient = v;
    }
    if (read_int_field(start, end, "warn_temp_c", &v) && (v == 75 || v == 80 || v == 85)) {
        c.has_warn_temp_c = true;
        c.warn_temp_c = v;
    }
    if (read_int_field(start, end, "interval_idx", &v) && v >= 0 && v <= 2) {
        c.has_interval_idx = true;
        c.interval_idx = v;
    }
    if (read_bool_field(start, end, "flip_180", &b)) {
        c.has_flip_180 = true;
        c.flip_180 = b;
    }
    if (read_bool_field(start, end, "user1_mic", &b)) {
        c.has_user1_mic = true;
        c.user1_mic = b;
    }
    if (read_bool_field(start, end, "night_enabled", &b)) {
        c.has_night_enabled = true;
        c.night_enabled = b;
    }
    if (read_int_field(start, end, "night_start_min", &v) && v >= 0 && v < 1440) {
        c.has_night_start_min = true;
        c.night_start_min = v;
    }
    if (read_int_field(start, end, "night_end_min", &v) && v >= 0 && v < 1440) {
        c.has_night_end_min = true;
        c.night_end_min = v;
    }
    if (read_int_field(start, end, "night_brightness", &v) && v >= 10 && v <= 80) {
        c.has_night_brightness = true;
        c.night_brightness = v;
    }
    if (read_bool_field(start, end, "gaming_auto_open", &b)) {
        c.has_gaming_auto_open = true;
        c.gaming_auto_open = b;
    }
    if (read_bool_field(start, end, "gaming_full_bright", &b)) {
        c.has_gaming_full_bright = true;
        c.gaming_full_bright = b;
    }
    if (read_int_field(start, end, "gaming_fps_window", &v) && v >= 0 && v <= 2) {
        c.has_gaming_fps_window = true;
        c.gaming_fps_window = v;
    }
    if (read_bool_field(start, end, "gaming_summary", &b)) {
        c.has_gaming_summary = true;
        c.gaming_summary = b;
    }

    *out = c;
    return true;
}

const char *dp_json_escape(char *dst, size_t cap, const char *src)
{
    static const char hex[] = "0123456789abcdef";
    if (!dst || cap == 0) {
        return dst;
    }
    size_t o = 0;
    for (const unsigned char *p = (const unsigned char *)(src ? src : ""); *p; p++) {
        char esc[7];
        size_t n;
        if (*p == '"' || *p == '\\') {
            esc[0] = '\\';
            esc[1] = (char)*p;
            n = 2;
        } else if (*p < 0x20) {
            esc[0] = '\\';
            esc[1] = 'u';
            esc[2] = '0';
            esc[3] = '0';
            esc[4] = hex[*p >> 4];
            esc[5] = hex[*p & 0x0F];
            n = 6;
        } else {
            esc[0] = (char)*p;
            n = 1;
        }
        if (o + n >= cap) {
            break;
        }
        memcpy(dst + o, esc, n);
        o += n;
    }
    dst[o] = '\0';
    return dst;
}

bool dp_gaming_summary_should_show(int last_shown_id, const dp_gaming_summary_t *sum, bool enabled)
{
    if (!enabled || !sum || !sum->valid) {
        return false;
    }
    if (sum->id <= 0 || sum->duration_s < 60) {
        return false;
    }
    if (sum->id == last_shown_id) {
        return false;
    }
    return true;
}

void dp_format_cpu_footer(char *buf, size_t cap,
                          bool has_freq, int freq_mhz,
                          bool has_power, float power_w)
{
    if (!buf || cap == 0) {
        return;
    }
    bool freq_ok = has_freq && freq_mhz > 0;
    bool pwr_ok  = has_power && power_w > 0.0f && power_w <= 500.0f;
    if (freq_ok && pwr_ok) {
        snprintf(buf, cap, "%d MHz \xC2\xB7 %.0f W", freq_mhz, power_w);
    } else if (freq_ok) {
        snprintf(buf, cap, "%d MHz", freq_mhz);
    } else if (pwr_ok) {
        snprintf(buf, cap, "%.0f W", power_w);
    } else {
        snprintf(buf, cap, "\xE2\x80\x94 MHz");
    }
}
