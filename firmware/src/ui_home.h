#ifndef DP_UI_HOME_H
#define DP_UI_HOME_H

#include "lvgl.h"
#include "protocol.h"
#include "ui_theme.h"

#define DP_HOME_OPEN_CPU_DETAIL 100
#define DP_HOME_OPEN_GPU_DETAIL 101

typedef void (*dp_home_nav_cb_t)(int screen_index);
typedef void (*dp_home_open_settings_cb_t)(void);
typedef void (*dp_home_media_cmd_cb_t)(const char *action);
typedef void (*dp_home_pc_switch_cb_t)(void);

lv_obj_t *dp_ui_home_create(lv_obj_t *parent,
                            dp_home_nav_cb_t on_nav,
                            dp_home_open_settings_cb_t on_open_settings,
                            dp_home_media_cmd_cb_t on_media_cmd);

void dp_ui_home_set_pc_switch_cb(dp_home_pc_switch_cb_t cb);
void dp_ui_home_set_pc_count(int count);
void dp_ui_home_apply_theme(const dp_palette_t *p);
void dp_ui_home_refresh_i18n(void);
void dp_ui_home_update_clock(int hour, int min, int wday, int mday, int mon);
void dp_ui_home_update_metrics(const dp_metrics_t *m, bool connected, bool demo_mode);

#endif /* DP_UI_HOME_H */
