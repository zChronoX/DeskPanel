#include "ui_i18n.h"

#include <stdio.h>

static const char *const k_strings[STR_COUNT][2] = {
    [STR_WAITING_AGENT]        = {"ATTESA AGENT :7777",       "WAITING AGENT :7777"},
    [STR_DEMO_MODE]            = {"SIMULAZIONE DEMO",         "DEMO SIMULATION"},
    [STR_LIVE_SUFFIX]          = {"LIVE",                     "LIVE"},
    [STR_WEATHER_HDR_PREFIX]   = {"METEO",                    "WEATHER"},
    [STR_MUSIC_HDR]            = {"MUSICA",                   "NOW PLAYING"},
    [STR_MUSIC_IDLE_TITLE]     = {"Nessun brano attivo",      "Nothing playing"},
    [STR_MUSIC_IDLE_ARTIST]    = {"YouTube · Spotify",        "YouTube · Spotify"},
    [STR_NET_HDR]              = {"RETE",                     "NETWORK"},
    [STR_DISK_HDR]             = {"DISCO C:",                 "DRIVE C:"},
    [STR_OF_GB]                = {"su %.0f GB",               "of %.0f GB"},
    [STR_MUSIC_SESSION_HDR]    = {"SESSIONE MULTIMEDIALE PC", "PC MEDIA SESSION"},
    [STR_VOL_PREFIX]           = {"VOLUME",                   "VOLUME"},
    [STR_WEATHER_CUR_HDR]      = {"METEO ATTUALE",            "CURRENT WEATHER"},
    [STR_WEATHER_FORECAST_HDR] = {"PROSSIMI GIORNI",          "NEXT DAYS"},
    [STR_HUMIDITY]             = {"Umidità",                  "Humidity"},
    [STR_WIND]                 = {"Vento",                    "Wind"},
    [STR_SHORTCUTS_HDR]        = {"SHORTCUTS · AZIONI RAPIDE","SHORTCUTS · QUICK ACTIONS"},
    [STR_PC_WEB_CFG]           = {"Apri Impostazioni su PC",  "Open PC Settings App"},
    [STR_OPEN_PC_CFG]          = {"App PC",                   "PC App"},
    [STR_AUDIO_EMPTY]          = {"LIBERO",                   "EMPTY"},
    [STR_MUTE]                 = {"MUTO",                     "MUTE"},
    [STR_ON]                   = {"ON",                       "ON"},
    [STR_BACK_TO_HOME]         = {"Torna alla Home",          "Back to Home"},

    [STR_SET_APPEARANCE_HDR]   = {"ASPETTO E SCHERMO",        "APPEARANCE & DISPLAY"},
    [STR_SET_THEME]            = {"Tema",                     "Theme"},
    [STR_SET_LIGHT]            = {"Chiaro",                   "Light"},
    [STR_SET_DARK]             = {"Scuro",                    "Dark"},
    [STR_SET_LANG]             = {"Lingua",                   "Language"},
    [STR_SET_ACCENT]           = {"Colore accento",           "Accent color"},
    [STR_SET_BRIGHTNESS]       = {"Luminosità",               "Brightness"},
    [STR_SET_AUTO_AMBIENT]     = {"StandBy auto",             "Auto StandBy"},
    [STR_SET_AMB_NEVER]        = {"Mai",                      "Off"},
    [STR_SET_AMB_NOPC]         = {"No PC",                    "No PC"},
    [STR_SET_SYSTEM_HDR]       = {"SENSORI, METEO E BOARD",   "SENSORS, WEATHER & BOARD"},
    [STR_SET_CITY]             = {"Città meteo",              "Weather city"},
    [STR_SET_WARN_TEMP]        = {"Allerta temp.",            "Temp alert"},
    [STR_SET_INTERVAL]         = {"Campionamento",            "Update rate"},
    [STR_SET_PAWNIO]           = {"Temp. CPU (PawnIO)",       "CPU Temp (PawnIO)"},
    [STR_SET_PAWNIO_NOTE]      = {"OFF per anti-cheat",       "OFF for anti-cheat"},
    [STR_SET_FLIP_180]         = {"Ruota 180°",               "Flip 180°"},

    [STR_ACC_ICE]              = {"Ghiaccio",                 "Ice Blue"},
    [STR_ACC_SAGE]             = {"Salvia",                   "Sage"},
    [STR_ACC_AMBER]            = {"Ambra",                    "Amber"},
    [STR_ACC_LAVENDER]         = {"Lavanda",                  "Lavender"},
    [STR_ACC_GRAPHITE]         = {"Grafite",                  "Graphite"},
    [STR_ACC_BURGUNDY]         = {"Borgogna",                 "Burgundy"},

    [STR_DETAIL_CPU_HDR]       = {"DETTAGLIO CPU · ULTIMI 60S", "CPU DETAIL · LAST 60S"},
    [STR_DETAIL_GPU_HDR]       = {"DETTAGLIO GPU · ULTIMI 60S", "GPU DETAIL · LAST 60S"},
    [STR_DETAIL_THREADS_HDR]   = {"CARICO PER THREAD",          "PER-THREAD LOAD"},
    [STR_DETAIL_GPU_SUB_HDR]   = {"TELEMETRIA GRAFICA",         "GPU TELEMETRY"},
    [STR_DETAIL_LOAD_LEG]      = {"Carico %",                   "Load %"},
    [STR_DETAIL_TEMP_LEG]      = {"Temp °C",                    "Temp °C"},
    [STR_DETAIL_POWER]         = {"Potenza",                    "Power"},
    [STR_DETAIL_CLOCK]         = {"Frequenza Core",             "Core Clock"},
    [STR_DETAIL_FAN]           = {"Ventola GPU",                "GPU Fan"},
    [STR_DETAIL_MIN_MAX]       = {"Min %d%% · Media %d%% · Picco %d%%", "Min %d%% · Avg %d%% · Peak %d%%"},
    [STR_BACK_SHORT]           = {"Home",                       "Home"},
    [STR_OSD_MUTE_ON]          = {"Audio Master · MUTO",        "Master Audio · MUTED"},
    [STR_OSD_MUTE_OFF]         = {"Audio Master · ATTIVO",      "Master Audio · ON"},
    [STR_OSD_AMBIENT]          = {"StandBy attivo · USER2 per buio", "StandBy active · USER2 screen off"},

    [STR_MUSIC_PLAYING_HDR]    = {"IN RIPRODUZIONE",            "NOW PLAYING"},
    [STR_WEATHER_NOW]          = {"ADESSO",                     "NOW"},
    [STR_WEATHER_FEELS]        = {"Percepita",                  "Feels like"},
    [STR_WEATHER_RAIN]         = {"PIOGGIA",                    "RAIN"},
    [STR_WEATHER_SUN]          = {"ALBA · TRAMONTO",            "SUNRISE · SUNSET"},
    [STR_WEATHER_HOURLY_HDR]   = {"PROSSIME ORE",               "NEXT HOURS"},
    [STR_WEATHER_5DAYS_HDR]    = {"PROSSIMI 5 GIORNI",          "NEXT 5 DAYS"},
    [STR_WEATHER_NOW_SLOT]     = {"Ora",                        "Now"},
    [STR_SHORTCUTS_EDIT]       = {"Modifica",                   "Edit"},
    [STR_AUDIO_DECK_HDR]       = {"Audio deck",                 "Audio deck"},
    [STR_AUDIO_MUTE_LBL]       = {"Muto",                       "Muted"},
    [STR_AUDIO_ACTIVE_LBL]     = {"Attivo",                     "Active"},
    [STR_AMBIENT_WEATHER]      = {"METEO",                      "WEATHER"},
    [STR_AMBIENT_PLAYING]      = {"IN ASCOLTO",                 "NOW PLAYING"},
    [STR_AMBIENT_PC]           = {"PC",                         "PC"},

    [STR_SET_AUTO]             = {"Auto",                       "Auto"},
    [STR_SET_USER1]            = {"Tasto USER1",                "USER1 key"},
    [STR_SET_USER1_MASTER]     = {"Master",                     "Master"},
    [STR_SET_USER1_MIC]        = {"Mic.",                       "Mic"},
    [STR_OSD_MIC_ON]           = {"Microfono · MUTO",           "Microphone · MUTED"},
    [STR_OSD_MIC_OFF]          = {"Microfono · ATTIVO",         "Microphone · ON"},
    [STR_GAMING_NO_GAME]       = {"NESSUN GIOCO RILEVATO",      "NO GAME DETECTED"},
    [STR_GAMING_NO_RTSS]       = {"RivaTuner non attivo",       "RivaTuner inactive"},
    [STR_GAMING_LOW1]          = {"1% LOW",                     "1% LOW"},
    [STR_GAMING_AVG5]          = {"MEDIA 5 S",                  "AVG 5 S"},
    [STR_GAMING_AVG30]         = {"MEDIA 30 S",                 "AVG 30 S"},
    [STR_GAMING_AVGSESS]       = {"SESSIONE",                   "SESSION"},
    [STR_GAMING_FRAMETIME]     = {"FRAMETIME",                  "FRAMETIME"},
    [STR_GAMING_CHART_HDR]     = {"Frametime · ultimi 60 s",    "Frametime · last 60 s"},
    [STR_DETAIL_PROCS_HDR]     = {"PROCESSI PRINCIPALI",        "TOP PROCESSES"},
    [STR_DETAIL_PROCS_EMPTY]   = {"In attesa...",               "Waiting..."},
    [STR_GSUM_HDR]             = {"RIEPILOGO PARTITA",          "SESSION SUMMARY"},
    [STR_GSUM_TAP_CLOSE]       = {"Tocca per chiudere",         "Tap to dismiss"},
    [STR_GSUM_AVG_FPS]         = {"MEDIA FPS",                  "AVG FPS"},
    [STR_GSUM_DURATION]        = {"DURATA",                     "DURATION"},
    [STR_GSUM_MAX_CPU]         = {"CPU MAX",                    "MAX CPU"},
    [STR_GSUM_MAX_GPU]         = {"GPU MAX",                    "MAX GPU"},
    [STR_GSUM_GPU_AVG]         = {"GPU MEDIA",                  "GPU AVG"},
    [STR_NOTIFY_NEW]           = {"Nuova notifica",             "New notification"},
    [STR_NOTIFY_MUTE_MIC]      = {"Muto mic",                   "Mute mic"},
};

static const char *const k_giorni_it[7] = {
    "Domenica", "Lunedì", "Martedì", "Mercoledì", "Giovedì", "Venerdì", "Sabato"
};
static const char *const k_giorni_en[7] = {
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"
};
static const char *const k_giorni_short_it[7] = {
    "Dom", "Lun", "Mar", "Mer", "Gio", "Ven", "Sab"
};
static const char *const k_giorni_short_en[7] = {
    "Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"
};

static const char *const k_mesi_it[12] = {
    "gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno",
    "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"
};
static const char *const k_mesi_en[12] = {
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December"
};

const char *dp_tr(dp_str_id_t id)
{
    if (id < 0 || id >= STR_COUNT) {
        return "";
    }
    int l = (dp_settings_get()->lang == DP_LANG_EN) ? 1 : 0;
    return k_strings[id][l];
}

const char *dp_wday_name(int wday)
{
    if (wday < 0 || wday >= 7) {
        return "";
    }
    return (dp_settings_get()->lang == DP_LANG_EN) ? k_giorni_en[wday] : k_giorni_it[wday];
}

const char *dp_wday_short(int wday)
{
    if (wday < 0 || wday >= 7) {
        return "";
    }
    return (dp_settings_get()->lang == DP_LANG_EN) ? k_giorni_short_en[wday] : k_giorni_short_it[wday];
}

const char *dp_accent_name(int accent_idx)
{
    if (accent_idx < 0 || accent_idx >= DP_ACCENT_COUNT) {
        accent_idx = 0;
    }
    return dp_tr((dp_str_id_t)(STR_ACC_ICE + accent_idx));
}

void dp_format_date(char *buf, size_t cap, int wday, int mday, int mon)
{
    if (wday < 0 || wday >= 7 || mon < 0 || mon >= 12) {
        snprintf(buf, cap, "--");
        return;
    }
    if (dp_settings_get()->lang == DP_LANG_EN) {
        snprintf(buf, cap, "%s, %s %d", k_giorni_en[wday], k_mesi_en[mon], mday);
    } else {
        snprintf(buf, cap, "%s %d %s", k_giorni_it[wday], mday, k_mesi_it[mon]);
    }
}

const char *dp_wmo_desc(int code)
{
    bool en = (dp_settings_get()->lang == DP_LANG_EN);
    if (code == 0) return en ? "Clear sky" : "Sereno";
    if (code == 1) return en ? "Mostly clear" : "Preval. sereno";
    if (code == 2) return en ? "Partly cloudy" : "Poco nuvoloso";
    if (code == 3) return en ? "Overcast" : "Nuvoloso";
    if (code == 45 || code == 48) return en ? "Fog" : "Nebbia";
    if (code >= 51 && code <= 57) return en ? "Drizzle" : "Pioviggine";
    if (code >= 61 && code <= 67) return en ? "Rain" : "Pioggia";
    if (code >= 71 && code <= 77) return en ? "Snow" : "Neve";
    if (code >= 80 && code <= 82) return en ? "Rain showers" : "Rovesci";
    if (code >= 95) return en ? "Thunderstorm" : "Temporale";
    return en ? "Cloudy" : "Variabile";
}
