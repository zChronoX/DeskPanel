#ifndef DP_UI_SHELL_H
#define DP_UI_SHELL_H

#include "lvgl.h"
#include "protocol.h"
#include "ui_theme.h"

typedef enum {
    DP_SCREEN_HOME      = 0,
    DP_SCREEN_MUSIC     = 1,
    DP_SCREEN_WEATHER   = 2,
    DP_SCREEN_SHORTCUTS = 3,
    DP_SCREEN_AUDIO     = 4,
    DP_SCREEN_AMBIENT   = 5,
    DP_SCREEN_SETTINGS  = 6,
    DP_SCREEN_DETAIL    = 7,
    DP_SCREEN_GAMING    = 8,
    DP_SCREEN_COUNT     = 9,
} dp_screen_id_t;

#define DP_DOCK_COUNT 7

void dp_ui_shell_init(bool start_demo_mode);
void dp_ui_shell_show_screen(dp_screen_id_t id);
void dp_ui_shell_open_detail(bool is_gpu);
dp_screen_id_t dp_ui_shell_current_screen(void);

void dp_ui_shell_toggle_theme(void);
void dp_ui_shell_set_theme(dp_theme_mode_t mode);
void dp_ui_shell_set_accent(dp_accent_id_t accent);
void dp_ui_shell_handle_key(uint32_t key);
void dp_ui_shell_hw_button(int button_id);
bool dp_ui_shell_wake_if_blackout(void);
void dp_ui_shell_show_demo_gaming_summary(bool with_rtss);
void dp_ui_shell_show_demo_notify(int kind);
void dp_ui_shell_set_demo_two_pc(bool enabled);

#endif /* DP_UI_SHELL_H */
