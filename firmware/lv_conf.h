/**
 * @file lv_conf.h
 * Configurazione LVGL v9.2.2 per Desk Panel STM32MP157F-DK2 (800x480)
 * Funziona sia per il simulatore nativo Windows (Win32) sia per Linux (fbdev/DRM + evdev).
 */

#ifndef LV_CONF_H
#define LV_CONF_H

#ifndef __ASSEMBLY__
#include <stdint.h>
#endif

/*====================
   COLOR SETTINGS
 *====================*/
/* 32-bit XRGB8888: trasparenze "liquid glass", ombre e gradienti senza banding */
#define LV_COLOR_DEPTH 32

/*=========================
   STDLIB WRAPPER SETTINGS
 *=========================*/
/* Usiamo la libc di sistema (Windows/Linux): supporto float in snprintf e zero limiti di pool fisso */
#define LV_USE_STDLIB_MALLOC    LV_STDLIB_CLIB
#define LV_USE_STDLIB_STRING    LV_STDLIB_CLIB
#define LV_USE_STDLIB_SPRINTF   LV_STDLIB_CLIB

#define LV_STDINT_INCLUDE       <stdint.h>
#define LV_STDDEF_INCLUDE       <stddef.h>
#define LV_STDBOOL_INCLUDE      <stdbool.h>
#define LV_INTTYPES_INCLUDE     <inttypes.h>
#define LV_LIMITS_INCLUDE       <limits.h>
#define LV_STDARG_INCLUDE       <stdarg.h>

/*====================
   HAL SETTINGS
 *====================*/
/* ~30 fps (33 ms): target di budget risorse sezione 8.2 */
#define LV_DEF_REFR_PERIOD      33
#define LV_DPI_DEF              130

/*=================
 * OPERATING SYSTEM
 *=================*/
#ifdef _WIN32
    #define LV_USE_OS           LV_OS_WINDOWS
#else
    #define LV_USE_OS           LV_OS_PTHREAD
#endif

/*========================
 * RENDERING CONFIGURATION
 *========================*/
#define LV_DRAW_BUF_STRIDE_ALIGN        1
#define LV_DRAW_BUF_ALIGN               4
#define LV_DRAW_TRANSFORM_USE_MATRIX    0
#define LV_DRAW_LAYER_SIMPLE_BUF_SIZE   (64 * 1024)
#define LV_DRAW_THREAD_STACK_SIZE       (32 * 1024)

#define LV_USE_DRAW_SW 1
#if LV_USE_DRAW_SW == 1
    #define LV_DRAW_SW_SUPPORT_RGB565       1
    #define LV_DRAW_SW_SUPPORT_RGB565A8     1
    #define LV_DRAW_SW_SUPPORT_RGB888       1
    #define LV_DRAW_SW_SUPPORT_XRGB8888     1
    #define LV_DRAW_SW_SUPPORT_ARGB8888     1
    #define LV_DRAW_SW_SUPPORT_L8           1
    #define LV_DRAW_SW_SUPPORT_AL88         1
    #define LV_DRAW_SW_SUPPORT_A8           1
    #define LV_DRAW_SW_SUPPORT_I1           0

    #ifdef _WIN32
        #define LV_DRAW_SW_DRAW_UNIT_CNT        1
        #define LV_USE_DRAW_SW_ASM              LV_DRAW_SW_ASM_NONE
    #else
        /* STM32MP157F: rendering parallelo sui 2x Cortex-A7 + blending SIMD NEON */
        #define LV_DRAW_SW_DRAW_UNIT_CNT        2
        #ifdef __ARM_NEON
            #define LV_USE_DRAW_SW_ASM          LV_DRAW_SW_ASM_NEON
        #else
            #define LV_USE_DRAW_SW_ASM          LV_DRAW_SW_ASM_NONE
        #endif
    #endif
    #define LV_DRAW_SW_COMPLEX              1
    #if LV_DRAW_SW_COMPLEX == 1
        /* Cache ombre (radius 22 + shadow 30 = 52 <= 64 -> ~4 KB RAM, zero ricalcolo per frame) */
        #define LV_DRAW_SW_SHADOW_CACHE_SIZE    64
        #define LV_DRAW_SW_CIRCLE_CACHE_SIZE    8
    #endif
    #define LV_USE_DRAW_SW_COMPLEX_GRADIENTS 0
#endif

/*=======================
 * FEATURE CONFIGURATION
 *=======================*/
#define LV_USE_LOG              1
#if LV_USE_LOG
    #define LV_LOG_LEVEL        LV_LOG_LEVEL_WARN
    #define LV_LOG_PRINTF       1
#endif

#define LV_USE_ASSERT_NULL          1
#define LV_USE_ASSERT_MALLOC        1
#define LV_USE_ASSERT_STYLE         0
#define LV_USE_ASSERT_MEM_INTEGRITY 0
#define LV_USE_ASSERT_OBJ           0

/* Cache per i glifi renderizzati da TinyTTF */
#define LV_CACHE_DEF_SIZE           (256 * 1024)
#define LV_IMAGE_HEADER_CACHE_DEF_CNT 16
#define LV_GRADIENT_MAX_STOPS       2
#define LV_OBJ_STYLE_CACHE          1

/*==================
 *   FONT USAGE
 *===================*/
#define LV_FONT_MONTSERRAT_14       1
#define LV_FONT_DEFAULT             &lv_font_montserrat_14
#define LV_FONT_FMT_TXT_LARGE       1
#define LV_USE_FONT_PLACEHOLDER     1
#define LV_TXT_ENC                  LV_TXT_ENC_UTF8

/* Built-in TTF decoder per il font Inter (Light 300, Regular 400, Medium 500 con cifre tnum) */
#define LV_USE_TINY_TTF             1
#if LV_USE_TINY_TTF
    #define LV_TINY_TTF_FILE_SUPPORT    0
    #define LV_TINY_TTF_CACHE_GLYPH_CNT 192
#endif

/* Decoder JPEG leggero (TJpgDec) per la copertina musicale ricevuta una tantum via TCP */
#define LV_USE_TJPGD                1

/*==================
 * WIDGETS
 *================*/
#define LV_WIDGETS_HAS_DEFAULT_VALUE 1
#define LV_USE_ANIMIMG          0
#define LV_USE_ARC              1
#define LV_USE_BAR              1
#define LV_USE_BUTTON           1
#define LV_USE_BUTTONMATRIX     1
#define LV_USE_CALENDAR         0
#define LV_USE_CANVAS           1
#define LV_USE_CHART            1
#define LV_USE_CHECKBOX         0
#define LV_USE_DROPDOWN         0
#define LV_USE_IMAGE            1
#define LV_USE_IMAGEBUTTON      0
#define LV_USE_KEYBOARD         1
#define LV_USE_LABEL            1
#define LV_USE_LED              0
#define LV_USE_LINE             1
#define LV_USE_LIST             0
#define LV_USE_LOTTIE           0
#define LV_USE_MENU             0
#define LV_USE_MSGBOX           0
#define LV_USE_ROLLER           0
#define LV_USE_SCALE            0
#define LV_USE_SLIDER           1
#define LV_USE_SPAN             0
#define LV_USE_SPINBOX          0
#define LV_USE_SPINNER          0
#define LV_USE_SWITCH           1
#define LV_USE_TEXTAREA         1
#if LV_USE_TEXTAREA != 0
    #define LV_TEXTAREA_DEF_PWD_SHOW_TIME 1500
#endif
#define LV_USE_TABLE            0
#define LV_USE_TABVIEW          0
#define LV_USE_TILEVIEW         0
#define LV_USE_WIN              0

/*==================
 * THEMES & LAYOUTS
 *==================*/
#define LV_USE_THEME_DEFAULT    0
#define LV_USE_THEME_SIMPLE     1
#define LV_USE_THEME_MONO       0
#define LV_USE_FLEX             1
#define LV_USE_GRID             1
#define LV_USE_OBSERVER         1

/*==================
 * OTHERS / SNAPSHOT
 *==================*/
/* Abilita snapshot per esportare screenshot di verifica dal simulatore */
#define LV_USE_SNAPSHOT         1
#define LV_USE_SYSMON           0

/*==================
 * DEVICES
 *==================*/
#ifdef _WIN32
    #define LV_USE_WINDOWS      1
    #define LV_USE_LINUX_FBDEV  0
    #define LV_USE_LINUX_DRM    0
    #define LV_USE_EVDEV        0
#else
    #define LV_USE_WINDOWS      0
    #define LV_USE_LINUX_FBDEV  1
    #if LV_USE_LINUX_FBDEV
        #define LV_LINUX_FBDEV_RENDER_MODE   LV_DISPLAY_RENDER_MODE_PARTIAL
        #define LV_LINUX_FBDEV_BUFFER_COUNT  2
        #define LV_LINUX_FBDEV_BUFFER_SIZE   60
    #endif
    #ifdef DESK_PANEL_USE_DRM
        #define LV_USE_LINUX_DRM 1
    #else
        #define LV_USE_LINUX_DRM 0
    #endif
    #define LV_USE_EVDEV        1
#endif

#define LV_BUILD_EXAMPLES       0

#endif /* LV_CONF_H */
