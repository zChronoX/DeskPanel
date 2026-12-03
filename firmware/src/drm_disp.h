#ifndef DP_DRM_DISP_H
#define DP_DRM_DISP_H

#include "lvgl.h"

/**
 * Display LVGL su DRM/KMS (/dev/dri/cardN) con dumb buffer e rotazione software.
 *
 * Serve sulle immagini senza /dev/fb0 (OpenSTLinux con CONFIG_DRM_FBDEV_EMULATION spento).
 * Usa solo le ioctl del kernel: nessuna dipendenza da libdrm, il binario resta statico.
 * Il display creato ha la risoluzione fisica del pannello (sulla DK2 480x800): la rotazione
 * a 800x480 si imposta poi con lv_display_set_rotation(), come per il backend fbdev.
 *
 * @param card_path percorso del device DRM (NULL = /dev/dri/card0)
 * @return il display, oppure NULL se DRM non e' utilizzabile (es. Weston ancora attivo)
 */
lv_display_t *dp_drm_display_create(const char *card_path);

#endif /* DP_DRM_DISP_H */
