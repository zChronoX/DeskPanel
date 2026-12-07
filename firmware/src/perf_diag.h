#ifndef DP_PERF_DIAG_H
#define DP_PERF_DIAG_H

#include "lvgl.h"
#include <stdbool.h>
#include <stdint.h>

/**
 * Inizializza la diagnostica prestazioni del rendering LVGL / DRM.
 * Attiva solo se DESK_PANEL_PERF=1 nell'ambiente; altrimenti non registra
 * callback ne' timer e ha costo nullo.
 */
void dp_perf_init(lv_display_t *disp);

/** Restituisce true se DESK_PANEL_PERF=1 e' attivo. */
bool dp_perf_is_enabled(void);

/** Timestamp monotono in microsecondi per misure locali di render/flush/DIRTYFB. */
uint64_t dp_perf_now_us(void);

/** Registra la durata (us) e il numero di clip di una chiamata DRM DIRTYFB. */
void dp_perf_record_dirtyfb(uint64_t dur_us, uint32_t clips);

#endif
