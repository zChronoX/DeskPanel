#ifndef DP_UI_COVER_H
#define DP_UI_COVER_H

#include "lvgl.h"
#include "ui_theme.h"
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define DP_COVER_BIG_SZ  310
#define DP_COVER_MINI_SZ 42

void dp_cover_init(void);

/* Chiamata dal thread di rete (net_rx / protocol) quando arriva "art_b64" */
void dp_cover_store_jpeg_b64(int art_id, const char *b64_ptr, size_t b64_len);

/* Chiamata dal thread UI: decodifica eventuale nuova cover (o genera quella demo) */
bool dp_cover_sync_ui(int active_art_id, bool demo_active);

/* Restituisce i descrittori ARGB8888 (310x310 r=20 e 42x42 r=12), o NULL se nessuna cover valida */
const lv_image_dsc_t *dp_cover_get_big_dsc(int active_art_id, bool demo_active);
const lv_image_dsc_t *dp_cover_get_mini_dsc(int active_art_id, bool demo_active);

/* Calcola una tinta adattiva armonizzata e leggibile per il tema Chiaro o Scuro */
lv_color_t dp_cover_adaptive_accent(const uint8_t rgb[3], dp_theme_mode_t mode);

#endif /* DP_UI_COVER_H */
