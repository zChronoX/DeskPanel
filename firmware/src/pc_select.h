#ifndef DP_PC_SELECT_H
#define DP_PC_SELECT_H

#include <stdbool.h>
#include <stdint.h>

#define DP_MAX_AGENTS 2
#define DP_PC_IDLE_HYSTERESIS_MS 10000u

typedef struct {
    bool     connected;
    char     host[48];
    bool     gaming_active;
    bool     has_idle_s;
    uint32_t idle_s;
} dp_pc_slot_info_t;

typedef struct {
    int      active_slot;     /* -1, 0, o 1 */
    int      manual_slot;     /* -1, 0, o 1 */
    uint32_t last_switch_ms;
    bool     has_last_switch;
} dp_pc_arb_state_t;

void dp_pc_arb_init(dp_pc_arb_state_t *st);

/**
 * Funzione pura di scelta del PC attivo tra al massimo 2 agent connessi:
 * 1. scelta manuale (valida finche' quel PC resta connesso);
 * 2. PC con gioco in primo piano (gaming_active);
 * 3. PC usato piu' di recente (idle_s minore, con isteresi minima di 10 s);
 * 4. PC principale impostato dall'utente (primary_host).
 */
int dp_pc_arb_select(dp_pc_arb_state_t *st,
                     const dp_pc_slot_info_t slots[DP_MAX_AGENTS],
                     const char *primary_host,
                     uint32_t now_ms);

/**
 * Passa manualmente all'altro PC collegato (solo se entrambi i PC sono connessi).
 */
bool dp_pc_arb_manual_switch(dp_pc_arb_state_t *st,
                             const dp_pc_slot_info_t slots[DP_MAX_AGENTS],
                             uint32_t now_ms);

#endif /* DP_PC_SELECT_H */
