#ifndef DP_UI_I18N_H
#define DP_UI_I18N_H

#include "settings.h"
#include <stddef.h>

typedef enum {
    STR_WAITING_AGENT = 0,
    STR_DEMO_MODE,
    STR_LIVE_SUFFIX,
    STR_WEATHER_HDR_PREFIX,
    STR_MUSIC_HDR,
    STR_MUSIC_IDLE_TITLE,
    STR_MUSIC_IDLE_ARTIST,
    STR_NET_HDR,
    STR_DISK_HDR,
    STR_OF_GB,
    STR_MUSIC_SESSION_HDR,
    STR_VOL_PREFIX,
    STR_WEATHER_CUR_HDR,
    STR_WEATHER_FORECAST_HDR,
    STR_HUMIDITY,
    STR_WIND,
    STR_SHORTCUTS_HDR,
    STR_PC_WEB_CFG,
    STR_OPEN_PC_CFG,
    STR_AUDIO_EMPTY,
    STR_MUTE,
    STR_ON,
    STR_BACK_TO_HOME,
    /* Settings */
    STR_SET_APPEARANCE_HDR,
    STR_SET_THEME,
    STR_SET_LIGHT,
    STR_SET_DARK,
    STR_SET_LANG,
    STR_SET_ACCENT,
    STR_SET_BRIGHTNESS,
    STR_SET_AUTO_AMBIENT,
    STR_SET_AMB_NEVER,
    STR_SET_AMB_NOPC,
    STR_SET_SYSTEM_HDR,
    STR_SET_CITY,
    STR_SET_WARN_TEMP,
    STR_SET_INTERVAL,
    STR_SET_PAWNIO,
    STR_SET_PAWNIO_NOTE,
    STR_SET_FLIP_180,
    STR_ACC_ICE,
    STR_ACC_SAGE,
    STR_ACC_AMBER,
    STR_ACC_LAVENDER,
    STR_ACC_GRAPHITE,
    STR_ACC_BURGUNDY,
    /* Punto 4: Dettaglio 60s + OSD */
    STR_DETAIL_CPU_HDR,
    STR_DETAIL_GPU_HDR,
    STR_DETAIL_THREADS_HDR,
    STR_DETAIL_GPU_SUB_HDR,
    STR_DETAIL_LOAD_LEG,
    STR_DETAIL_TEMP_LEG,
    STR_DETAIL_POWER,
    STR_DETAIL_CLOCK,
    STR_DETAIL_FAN,
    STR_DETAIL_MIN_MAX,
    STR_BACK_SHORT,
    STR_OSD_MUTE_ON,
    STR_OSD_MUTE_OFF,
    STR_OSD_AMBIENT,
    /* Lotto B */
    STR_MUSIC_PLAYING_HDR,
    STR_WEATHER_NOW,
    STR_WEATHER_FEELS,
    STR_WEATHER_RAIN,
    STR_WEATHER_SUN,
    STR_WEATHER_HOURLY_HDR,
    STR_WEATHER_5DAYS_HDR,
    STR_WEATHER_NOW_SLOT,
    STR_SHORTCUTS_EDIT,
    STR_AUDIO_DECK_HDR,
    STR_AUDIO_MUTE_LBL,
    STR_AUDIO_ACTIVE_LBL,
    STR_AMBIENT_WEATHER,
    STR_AMBIENT_PLAYING,
    STR_AMBIENT_PC,
    STR_COUNT
} dp_str_id_t;

const char *dp_tr(dp_str_id_t id);
const char *dp_wday_name(int wday);
const char *dp_wday_short(int wday);
const char *dp_wmo_desc(int code);
const char *dp_accent_name(int accent_idx);
void dp_format_date(char *buf, size_t cap, int wday, int mday, int mon);

#endif /* DP_UI_I18N_H */
