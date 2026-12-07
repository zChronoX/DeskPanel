#include "pc_select.h"

#include <string.h>

void dp_pc_arb_init(dp_pc_arb_state_t *st)
{
    if (!st) {
        return;
    }
    st->active_slot     = -1;
    st->manual_slot     = -1;
    st->last_switch_ms  = 0;
    st->has_last_switch = false;
}

int dp_pc_arb_select(dp_pc_arb_state_t *st,
                     const dp_pc_slot_info_t slots[DP_MAX_AGENTS],
                     const char *primary_host,
                     uint32_t now_ms)
{
    if (!st || !slots) {
        return -1;
    }

    if (st->manual_slot >= 0 && st->manual_slot < DP_MAX_AGENTS &&
        !slots[st->manual_slot].connected) {
        st->manual_slot = -1;
    }

    int conn_count = 0;
    int first_conn = -1;
    for (int i = 0; i < DP_MAX_AGENTS; i++) {
        if (slots[i].connected) {
            if (first_conn < 0) {
                first_conn = i;
            }
            conn_count++;
        }
    }

    if (conn_count == 0) {
        st->active_slot     = -1;
        st->has_last_switch = false;
        return -1;
    }

    if (conn_count == 1) {
        st->active_slot = first_conn;
        return first_conn;
    }

    int prev_active = st->active_slot;
    int next = 0;

    if (st->manual_slot == 0 || st->manual_slot == 1) {
        next = st->manual_slot;
    } else if (slots[0].gaming_active != slots[1].gaming_active) {
        next = slots[0].gaming_active ? 0 : 1;
    } else if (slots[0].has_idle_s && slots[1].has_idle_s &&
               slots[0].idle_s != slots[1].idle_s) {
        int cand = (slots[0].idle_s < slots[1].idle_s) ? 0 : 1;
        if (st->active_slot != 0 && st->active_slot != 1) {
            next = cand;
        } else if (cand == st->active_slot) {
            next = st->active_slot;
        } else if (!st->has_last_switch ||
                   (uint32_t)(now_ms - st->last_switch_ms) >= DP_PC_IDLE_HYSTERESIS_MS) {
            next = cand;
        } else {
            next = st->active_slot;
        }
    } else {
        if (primary_host && primary_host[0] != '\0' &&
            strcmp(slots[0].host, primary_host) == 0) {
            next = 0;
        } else if (primary_host && primary_host[0] != '\0' &&
                   strcmp(slots[1].host, primary_host) == 0) {
            next = 1;
        } else if (st->active_slot == 0 || st->active_slot == 1) {
            next = st->active_slot;
        } else {
            next = 0;
        }
    }

    if (prev_active != -1 && next != prev_active) {
        st->last_switch_ms  = now_ms;
        st->has_last_switch = true;
    }
    st->active_slot = next;
    return next;
}

bool dp_pc_arb_manual_switch(dp_pc_arb_state_t *st,
                             const dp_pc_slot_info_t slots[DP_MAX_AGENTS],
                             uint32_t now_ms)
{
    if (!st || !slots || !slots[0].connected || !slots[1].connected) {
        return false;
    }
    int target = (st->active_slot == 0) ? 1 : 0;
    st->manual_slot     = target;
    st->active_slot     = target;
    st->last_switch_ms  = now_ms;
    st->has_last_switch = true;
    return true;
}
