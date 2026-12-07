/**
 * Desk Panel MP157 — Applicazione LVGL v9 (800x480 orizzontale)
 *
 * - Su Windows: backend nativo Win32 (simulatore 800x480).
 * - Su Linux (STM32MP157F-DK2): backend DRM/KMS (/dev/dri/card0) o, se presente, fbdev
 *   (/dev/fb0); pannello 480x800 nativo ruotato a 800x480 (90° o 270°) + auto-rilevamento
 *   e calibrazione del touch capacitivo su /dev/input/eventX.
 */
#include "lvgl.h"
#ifndef _WIN32
#include "drm_disp.h"
#endif
#include "net_rx.h"
#include "perf_diag.h"
#include "settings.h"
#include "ui_shell.h"
#include "ui_theme.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
    #include <windows.h>
#else
    #include <errno.h>
    #include <fcntl.h>
    #include <linux/input.h>
    #include <signal.h>
    #include <sys/ioctl.h>
    #include <time.h>
    #include <unistd.h>
#endif

static bool save_snapshot_bmp(const char *path)
{
    lv_draw_buf_t *snap = lv_snapshot_take(lv_screen_active(), LV_COLOR_FORMAT_XRGB8888);
    if (!snap) {
        return false;
    }

    int32_t w = (int32_t)snap->header.w;
    int32_t h = (int32_t)snap->header.h;
    uint32_t row_bytes = ((uint32_t)w * 3u + 3u) & ~3u;
    uint32_t img_bytes = row_bytes * (uint32_t)h;
    uint32_t file_size = 54u + img_bytes;

    FILE *fp = fopen(path, "wb");
    if (!fp) {
        lv_draw_buf_destroy(snap);
        return false;
    }

    uint8_t hdr[54];
    memset(hdr, 0, sizeof(hdr));
    hdr[0] = 'B';
    hdr[1] = 'M';
    hdr[2] = (uint8_t)(file_size);
    hdr[3] = (uint8_t)(file_size >> 8);
    hdr[4] = (uint8_t)(file_size >> 16);
    hdr[5] = (uint8_t)(file_size >> 24);
    hdr[10] = 54;
    hdr[14] = 40;
    hdr[18] = (uint8_t)(w);
    hdr[19] = (uint8_t)(w >> 8);
    hdr[20] = (uint8_t)(w >> 16);
    hdr[21] = (uint8_t)(w >> 24);
    hdr[22] = (uint8_t)(h);
    hdr[23] = (uint8_t)(h >> 8);
    hdr[24] = (uint8_t)(h >> 16);
    hdr[25] = (uint8_t)(h >> 24);
    hdr[26] = 1;
    hdr[28] = 24;
    hdr[34] = (uint8_t)(img_bytes);
    hdr[35] = (uint8_t)(img_bytes >> 8);
    hdr[36] = (uint8_t)(img_bytes >> 16);
    hdr[37] = (uint8_t)(img_bytes >> 24);

    fwrite(hdr, 1, sizeof(hdr), fp);

    uint8_t *row_buf = (uint8_t *)calloc(1, row_bytes);
    for (int32_t y = h - 1; y >= 0; y--) {
        const uint8_t *src = snap->data + (size_t)y * snap->header.stride;
        for (int32_t x = 0; x < w; x++) {
            row_buf[x * 3 + 0] = src[x * 4 + 0];
            row_buf[x * 3 + 1] = src[x * 4 + 1];
            row_buf[x * 3 + 2] = src[x * 4 + 2];
        }
        fwrite(row_buf, 1, row_bytes, fp);
    }
    free(row_buf);
    fclose(fp);
    lv_draw_buf_destroy(snap);
    return true;
}

#ifdef _WIN32
static void keypad_event_cb(lv_event_t *e)
{
    uint32_t key = lv_event_get_key(e);
    dp_ui_shell_handle_key(key);
}
#endif

#ifndef _WIN32
/* ==================== Backend Linux STM32MP157F-DK2 (fbdev + touch calibrato) ==================== */

static lv_display_t *g_linux_disp = NULL;
static int32_t g_phys_w = 480;
static int32_t g_phys_h = 800;

typedef struct {
    int fd;
    int min_x;
    int max_x;
    int min_y;
    int max_y;
    int raw_x;
    int raw_y;
    lv_indev_state_t state;
} mp157_touch_t;

static mp157_touch_t g_touch = {.fd = -1};

/*
 * Attesa che cede davvero la CPU. Senza questa callback lv_delay_ms() aspetta girando a vuoto
 * (il driver fbdev di LVGL 9.2 imposta il tick ma non la funzione di attesa) e tiene un core al 100%.
 */
static void linux_delay_ms(uint32_t ms)
{
    struct timespec ts;
    ts.tv_sec  = (time_t)(ms / 1000u);
    ts.tv_nsec = (long)(ms % 1000u) * 1000000L;
    while (nanosleep(&ts, &ts) == -1 && errno == EINTR) {
    }
}

static void linux_apply_rotation(bool flip_180)
{
    if (!g_linux_disp) {
        return;
    }
    lv_display_rotation_t rot;
    if (g_phys_w < g_phys_h) {
        /* Pannello MIPI-DSI nativo verticale 480x800 della STM32MP157F-DK2 */
        rot = flip_180 ? LV_DISPLAY_ROTATION_270 : LV_DISPLAY_ROTATION_90;
    } else {
        rot = flip_180 ? LV_DISPLAY_ROTATION_180 : LV_DISPLAY_ROTATION_0;
    }
    lv_display_set_rotation(g_linux_disp, rot);
    if (lv_screen_active()) {
        lv_obj_invalidate(lv_screen_active());
    }
}

static int clamp_scale(int v, int in_min, int in_max, int out_max)
{
    if (in_max > in_min) {
        v = (v - in_min) * out_max / (in_max - in_min);
    }
    if (v < 0) v = 0;
    if (v > out_max) v = out_max;
    return v;
}

/*
 * Restituisce coordinate fisiche non ruotate [0..phys_w-1, 0..phys_h-1]:
 * LVGL (indev_pointer_proc) applica poi automaticamente la rotazione 90°/270° del display!
 */
static void mp157_touch_read_cb(lv_indev_t *indev, lv_indev_data_t *data)
{
    (void)indev;
    struct input_event ev;
    while (g_touch.fd >= 0 && read(g_touch.fd, &ev, sizeof(ev)) == (ssize_t)sizeof(ev)) {
        if (ev.type == EV_ABS) {
            if (ev.code == ABS_MT_POSITION_X || ev.code == ABS_X) {
                g_touch.raw_x = ev.value;
            } else if (ev.code == ABS_MT_POSITION_Y || ev.code == ABS_Y) {
                g_touch.raw_y = ev.value;
            } else if (ev.code == ABS_MT_TRACKING_ID) {
                g_touch.state = (ev.value < 0) ? LV_INDEV_STATE_RELEASED : LV_INDEV_STATE_PRESSED;
            }
        } else if (ev.type == EV_KEY && (ev.code == BTN_TOUCH || ev.code == BTN_MOUSE)) {
            g_touch.state = ev.value ? LV_INDEV_STATE_PRESSED : LV_INDEV_STATE_RELEASED;
        }
    }

    data->state   = g_touch.state;
    data->point.x = clamp_scale(g_touch.raw_x, g_touch.min_x, g_touch.max_x, g_phys_w - 1);
    data->point.y = clamp_scale(g_touch.raw_y, g_touch.min_y, g_touch.max_y, g_phys_h - 1);
}

#define TEST_BIT(bit, array) ((array[(bit) / 8] >> ((bit) % 8)) & 1)

static bool try_open_touch_dev(const char *dev_path)
{
    int fd = open(dev_path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) {
        return false;
    }

    uint8_t ev_bits[(EV_MAX + 7) / 8] = {0};
    uint8_t abs_bits[(ABS_MAX + 7) / 8] = {0};
    if (ioctl(fd, EVIOCGBIT(0, sizeof(ev_bits)), ev_bits) < 0 ||
        !TEST_BIT(EV_ABS, ev_bits) ||
        ioctl(fd, EVIOCGBIT(EV_ABS, sizeof(abs_bits)), abs_bits) < 0) {
        close(fd);
        return false;
    }

    bool has_mt = TEST_BIT(ABS_MT_POSITION_X, abs_bits) && TEST_BIT(ABS_MT_POSITION_Y, abs_bits);
    bool has_st = TEST_BIT(ABS_X, abs_bits) && TEST_BIT(ABS_Y, abs_bits);
    if (!has_mt && !has_st) {
        close(fd);
        return false;
    }

    struct input_absinfo ax = {0}, ay = {0};
    int code_x = has_mt ? ABS_MT_POSITION_X : ABS_X;
    int code_y = has_mt ? ABS_MT_POSITION_Y : ABS_Y;
    ioctl(fd, EVIOCGABS(code_x), &ax);
    ioctl(fd, EVIOCGABS(code_y), &ay);

    g_touch.fd    = fd;
    g_touch.min_x = ax.minimum;
    g_touch.max_x = (ax.maximum > ax.minimum) ? ax.maximum : (g_phys_w - 1);
    g_touch.min_y = ay.minimum;
    g_touch.max_y = (ay.maximum > ay.minimum) ? ay.maximum : (g_phys_h - 1);
    g_touch.state = LV_INDEV_STATE_RELEASED;

    char name[80] = "Touchscreen";
    ioctl(fd, EVIOCGNAME(sizeof(name) - 1), name);
    fprintf(stderr, "[touch] rilevato '%s' su %s (X:%d..%d, Y:%d..%d)\n",
            name, dev_path, g_touch.min_x, g_touch.max_x, g_touch.min_y, g_touch.max_y);
    return true;
}

static void init_linux_touch(void)
{
    const char *env_dev = getenv("LV_LINUX_EVDEV_DEVICE");
    bool opened = false;

    if (env_dev && env_dev[0]) {
        opened = try_open_touch_dev(env_dev);
    } else {
        for (int i = 0; i < 8; i++) {
            char path[32];
            snprintf(path, sizeof(path), "/dev/input/event%d", i);
            if (try_open_touch_dev(path)) {
                opened = true;
                break;
            }
        }
    }

    if (opened) {
        lv_indev_t *indev = lv_indev_create();
        lv_indev_set_type(indev, LV_INDEV_TYPE_POINTER);
        lv_indev_set_read_cb(indev, mp157_touch_read_cb);
    } else {
        fprintf(stderr, "[touch] nessun dispositivo touch trovato in /dev/input/event*\n");
    }
}

/* Pulsanti fisici USER1 (PA14) e USER2 (PA13) esposti da gpio-keys su /dev/input/eventX */
#define MAX_KEY_DEVS 4
static int g_key_fds[MAX_KEY_DEVS] = {-1, -1, -1, -1};
static int g_key_cnt = 0;
static int g_btn1_code = -1;

static void linux_buttons_timer_cb(lv_timer_t *tmr)
{
    (void)tmr;
    struct input_event ev;
    for (int i = 0; i < g_key_cnt; i++) {
        int fd = g_key_fds[i];
        while (fd >= 0 && read(fd, &ev, sizeof(ev)) == (ssize_t)sizeof(ev)) {
            if (ev.type != EV_KEY || ev.value != 1) {
                continue; /* Solo fronte di pressione (value == 1) */
            }
            if (ev.code == BTN_TOUCH || ev.code == BTN_MOUSE) {
                continue;
            }
            int btn_id = 1;
            if (ev.code == KEY_WAKEUP || ev.code == KEY_POWER || ev.code == KEY_SLEEP ||
                ev.code == BTN_1 || ev.code == KEY_2) {
                btn_id = 2;
            } else if (ev.code == BTN_0 || ev.code == KEY_1 || ev.code == KEY_ENTER || ev.code == KEY_HOME) {
                btn_id = 1;
            } else {
                if (g_btn1_code < 0) {
                    g_btn1_code = ev.code;
                }
                btn_id = (ev.code == g_btn1_code) ? 1 : 2;
            }
            dp_ui_shell_hw_button(btn_id);
        }
    }
}

static void init_linux_buttons(void)
{
    for (int i = 0; i < 8 && g_key_cnt < MAX_KEY_DEVS; i++) {
        char path[32];
        snprintf(path, sizeof(path), "/dev/input/event%d", i);
        int fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd < 0) {
            continue;
        }

        uint8_t ev_bits[(EV_MAX + 7) / 8] = {0};
        uint8_t abs_bits[(ABS_MAX + 7) / 8] = {0};
        bool has_ev_key = (ioctl(fd, EVIOCGBIT(0, sizeof(ev_bits)), ev_bits) >= 0) &&
                          TEST_BIT(EV_KEY, ev_bits);
        bool is_touch = TEST_BIT(EV_ABS, ev_bits) &&
                        (ioctl(fd, EVIOCGBIT(EV_ABS, sizeof(abs_bits)), abs_bits) >= 0) &&
                        (TEST_BIT(ABS_MT_POSITION_X, abs_bits) || TEST_BIT(ABS_X, abs_bits));

        if (!has_ev_key || is_touch) {
            close(fd);
            continue;
        }

        char name[80] = "gpio-keys";
        ioctl(fd, EVIOCGNAME(sizeof(name) - 1), name);
        fprintf(stderr, "[keys] rilevato '%s' su %s (USER1=Mute, USER2=StandBy/Buio)\n", name, path);
        g_key_fds[g_key_cnt++] = fd;
    }

    if (g_key_cnt > 0) {
        lv_timer_create(linux_buttons_timer_cb, 30, NULL);
    }
}
#endif /* !_WIN32 */

int main(int argc, char **argv)
{
#ifndef _WIN32
    /* Una send() verso un agent appena disconnesso non deve uccidere il processo (SIGPIPE) */
    signal(SIGPIPE, SIG_IGN);
#endif
    dp_settings_init();
    dp_settings_t *cfg = dp_settings_get();

    uint16_t port = 7777;
    bool demo_mode = false;
    const char *dump_dir = NULL;
    const char *start_screen = NULL;
    int wait_live_ms = 0;
    int exit_after_ms = 0;

    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--demo") == 0) {
            demo_mode = true;
        } else if (strcmp(argv[i], "--dark") == 0) {
            cfg->theme_mode = DP_THEME_DARK;
        } else if (strcmp(argv[i], "--light") == 0) {
            cfg->theme_mode = DP_THEME_LIGHT;
        } else if (strcmp(argv[i], "--flip") == 0) {
            cfg->flip_180 = !cfg->flip_180;
        } else if (strcmp(argv[i], "--reset-token") == 0) {
            cfg->lan_token[0] = '\0';
            dp_settings_save();
        } else if (strcmp(argv[i], "--accent") == 0 && i + 1 < argc) {
            cfg->accent = atoi(argv[++i]);
        } else if (strcmp(argv[i], "--port") == 0 && i + 1 < argc) {
            port = (uint16_t)atoi(argv[++i]);
        } else if (strcmp(argv[i], "--dump-screenshots") == 0 && i + 1 < argc) {
            dump_dir = argv[++i];
        } else if (strcmp(argv[i], "--wait-live-ms") == 0 && i + 1 < argc) {
            wait_live_ms = atoi(argv[++i]);
        } else if (strcmp(argv[i], "--screen") == 0 && i + 1 < argc) {
            start_screen = argv[++i];
        } else if (strcmp(argv[i], "--exit-after-ms") == 0 && i + 1 < argc) {
            exit_after_ms = atoi(argv[++i]);
        }
    }

    lv_init();

#ifdef _WIN32
    lv_display_t *disp = lv_windows_create_display(
        L"Desk Panel MP157 — 800x480",
        DP_SCREEN_W,
        DP_SCREEN_H,
        100,
        true,
        true);
    if (!disp) {
        fprintf(stderr, "Errore apertura finestra simulatore LVGL\n");
        return 1;
    }

    lv_lock();
    lv_timer_t *refr_tmr = lv_display_get_refr_timer(disp);
    if (refr_tmr) {
        lv_timer_pause(refr_tmr);
    }
    lv_unlock();

    uint32_t wait_buf_t0 = lv_tick_get();
    while (lv_display_get_buf_active(disp) == NULL && (lv_tick_get() - wait_buf_t0) < 500) {
        lv_timer_handler();
        lv_delay_ms(5);
    }

    lv_lock();
    lv_windows_acquire_pointer_indev(disp);
    lv_indev_t *kb = lv_windows_acquire_keypad_indev(disp);
    if (kb) {
        lv_obj_t *scr = lv_screen_active();
        lv_group_t *g = lv_group_get_default();
        if (g) {
            lv_indev_set_group(kb, g);
            lv_group_add_obj(g, scr);
            lv_obj_add_event_cb(scr, keypad_event_cb, LV_EVENT_KEY, NULL);
        }
    }
    lv_unlock();
#else
    /*
     * Backend video: DRM/KMS (/dev/dri/card0) e' quello giusto per OpenSTLinux recente, dove /dev/fb0
     * non esiste (CONFIG_DRM_FBDEV_EMULATION spento). Se DRM non e' disponibile si prova fbdev.
     * Forzare fbdev: DESK_PANEL_BACKEND=fbdev. Scegliere la scheda DRM: LV_LINUX_DRM_CARD=/dev/dri/cardN
     */
    lv_display_t *disp = NULL;
    const char *backend = getenv("DESK_PANEL_BACKEND");
    if (!backend || strcmp(backend, "fbdev") != 0) {
        disp = dp_drm_display_create(getenv("LV_LINUX_DRM_CARD"));
        if (disp) {
            fprintf(stderr, "[video] backend DRM/KMS\n");
        }
    }
    if (!disp) {
        const char *fbdev = getenv("LV_LINUX_FBDEV_DEVICE");
        if (!fbdev) {
            fbdev = "/dev/fb0";
        }
        if (access(fbdev, R_OK | W_OK) == 0) {
            disp = lv_linux_fbdev_create();
            lv_linux_fbdev_set_file(disp, fbdev);
            fprintf(stderr, "[video] backend fbdev %s\n", fbdev);
        }
    }
    if (!disp) {
        fprintf(stderr, "[video] nessuno schermo utilizzabile (ne' DRM ne' /dev/fb0): esco\n");
        return 1;
    }
    lv_delay_set_cb(linux_delay_ms);
    lv_display_set_dpi(disp, LV_DPI_DEF);

    g_linux_disp = disp;
    g_phys_w = lv_display_get_horizontal_resolution(disp);
    g_phys_h = lv_display_get_vertical_resolution(disp);
    fprintf(stderr, "[video] pannello fisico %dx%d -> rotazione orizzontale 800x480 attiva\n",
            (int)g_phys_w, (int)g_phys_h);

    dp_settings_set_rotation_cb(linux_apply_rotation);
    linux_apply_rotation(cfg->flip_180);
    init_linux_touch();
    init_linux_buttons();
#endif

    dp_net_rx_start(port);

    lv_lock();
    dp_theme_init((cfg->theme_mode == 1) ? DP_THEME_DARK : DP_THEME_LIGHT, (dp_accent_id_t)cfg->accent);
    dp_ui_shell_init(demo_mode);
    if (start_screen) {
        if (strcmp(start_screen, "music") == 0) dp_ui_shell_show_screen(DP_SCREEN_MUSIC);
        else if (strcmp(start_screen, "weather") == 0) dp_ui_shell_show_screen(DP_SCREEN_WEATHER);
        else if (strcmp(start_screen, "shortcuts") == 0) dp_ui_shell_show_screen(DP_SCREEN_SHORTCUTS);
        else if (strcmp(start_screen, "audio") == 0) dp_ui_shell_show_screen(DP_SCREEN_AUDIO);
        else if (strcmp(start_screen, "ambient") == 0) dp_ui_shell_show_screen(DP_SCREEN_AMBIENT);
        else if (strcmp(start_screen, "settings") == 0) dp_ui_shell_show_screen(DP_SCREEN_SETTINGS);
        else if (strcmp(start_screen, "detail_cpu") == 0) dp_ui_shell_open_detail(false);
        else if (strcmp(start_screen, "detail_gpu") == 0) dp_ui_shell_open_detail(true);
        else if (strcmp(start_screen, "gaming") == 0) dp_ui_shell_show_screen(DP_SCREEN_GAMING);
        else dp_ui_shell_show_screen(DP_SCREEN_HOME);
    }
    dp_perf_init(disp);
#ifdef _WIN32
    if (refr_tmr) {
        lv_timer_resume(refr_tmr);
        lv_timer_ready(refr_tmr);
    }
    lv_obj_invalidate(lv_screen_active());
#endif
    lv_unlock();

    if (dump_dir) {
        uint32_t t0 = lv_tick_get();
        int min_wait = (wait_live_ms > 0) ? wait_live_ms : 250;
        while ((int)(lv_tick_get() - t0) < min_wait) {
            lv_timer_handler();
            lv_delay_ms(16);
        }

        char path[512];
        dp_ui_shell_set_accent(DP_ACCENT_ICE);
        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_home_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_home_dark.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_show_screen(DP_SCREEN_MUSIC);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_music_cover_dark.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_show_screen(DP_SCREEN_WEATHER);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_weather_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_show_screen(DP_SCREEN_SHORTCUTS);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_shortcuts_dark.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_show_screen(DP_SCREEN_AUDIO);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_audio_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_show_screen(DP_SCREEN_AMBIENT);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_ambient.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_open_detail(false);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_cpu_detail_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_accent(DP_ACCENT_BURGUNDY);
        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_open_detail(true);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_gpu_detail_dark.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_accent(DP_ACCENT_ICE);
        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_show_screen(DP_SCREEN_GAMING);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_gaming_dark.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_show_screen(DP_SCREEN_GAMING);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_gaming_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_show_screen(DP_SCREEN_SETTINGS);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_settings_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        dp_ui_shell_hw_button(1);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_osd_toast.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        dp_ui_shell_show_demo_gaming_summary(true);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_gaming_summary_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        dp_ui_shell_show_demo_gaming_summary(true);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_gaming_summary_dark.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        dp_ui_shell_show_demo_gaming_summary(false);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_gaming_summary_nortss_dark.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        dp_ui_shell_show_demo_notify(1);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_notify_msg_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_show_screen(DP_SCREEN_GAMING);
        dp_ui_shell_show_demo_notify(2);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_notify_call_dark.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_LIGHT);
        dp_ui_shell_set_demo_two_pc(true);
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_home_two_pc_light.bmp", dump_dir);
        save_snapshot_bmp(path);

        dp_ui_shell_set_theme(DP_THEME_DARK);
        dp_ui_shell_show_screen(DP_SCREEN_HOME);
        lv_refr_now(NULL);
        snprintf(path, sizeof(path), "%s/p4_home_two_pc_dark.bmp", dump_dir);
        save_snapshot_bmp(path);
        dp_ui_shell_set_demo_two_pc(false);

        dp_net_rx_stop();
        return 0;
    }

    uint32_t loop_t0 = lv_tick_get();
    while (1) {
        if (exit_after_ms > 0 && (int)(lv_tick_get() - loop_t0) >= exit_after_ms) {
            break;
        }
        uint32_t wait_ms = lv_timer_handler();
        if (wait_ms > 33) {
            wait_ms = 33;
        }
        if (wait_ms < 2) {
            wait_ms = 2;
        }
        lv_delay_ms(wait_ms);
    }

    dp_net_rx_stop();
    return 0;
}
