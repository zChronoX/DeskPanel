#include "pc_select.h"

#include <stdio.h>
#include <string.h>

static int g_failures = 0;

#define TEST_ASSERT(cond)                                                              \
    do {                                                                               \
        if (!(cond)) {                                                                 \
            fprintf(stderr, "[FAIL] %s:%d: assertion failed: %s\n", __FILE__, __LINE__, #cond); \
            g_failures++;                                                              \
        }                                                                              \
    } while (0)

static dp_pc_slot_info_t make_slot(const char *host, bool connected, bool gaming,
                                   bool has_idle, uint32_t idle_s)
{
    dp_pc_slot_info_t s;
    memset(&s, 0, sizeof(s));
    s.connected     = connected;
    s.gaming_active = gaming;
    s.has_idle_s    = has_idle;
    s.idle_s        = idle_s;
    if (host) {
        snprintf(s.host, sizeof(s.host), "%s", host);
    }
    return s;
}

static void test_single_and_empty_slots(void)
{
    dp_pc_arb_state_t st;
    dp_pc_arb_init(&st);

    dp_pc_slot_info_t slots[DP_MAX_AGENTS];
    slots[0] = make_slot("", false, false, false, 0);
    slots[1] = make_slot("", false, false, false, 0);
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "DESKTOP", 1000) == -1);
    TEST_ASSERT(!dp_pc_arb_manual_switch(&st, slots, 1000));

    slots[1] = make_slot("LAPTOP", true, false, true, 5);
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "DESKTOP", 1100) == 1);
    TEST_ASSERT(!dp_pc_arb_manual_switch(&st, slots, 1100));
}

static void test_priority_order_and_manual_override(void)
{
    dp_pc_arb_state_t st;
    dp_pc_arb_init(&st);

    dp_pc_slot_info_t slots[DP_MAX_AGENTS];
    /* Criterio 4: a parita' di gaming e idle, vince primary_host */
    slots[0] = make_slot("DESKTOP", true, false, true, 10);
    slots[1] = make_slot("LAPTOP", true, false, true, 10);
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "LAPTOP", 1000) == 1);

    /* Criterio 3: idle_s inferiore vince (dopo >= 10 s o su primo cambio se has_last_switch == false) */
    slots[0].idle_s = 2;
    slots[1].idle_s = 30;
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "LAPTOP", 2000) == 0);

    /* Criterio 2: gioco attivo batte idle_s piu' recente senza attendere isteresi */
    slots[0].idle_s = 1;
    slots[1].idle_s = 60;
    slots[1].gaming_active = true;
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "DESKTOP", 2500) == 1);

    /* Criterio 1: scelta manuale batte anche il gioco attivo sull'altro PC */
    TEST_ASSERT(dp_pc_arb_manual_switch(&st, slots, 3000));
    TEST_ASSERT(st.active_slot == 0);
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "LAPTOP", 3500) == 0);

    /* Se il PC scelto manualmente si disconnette, la scelta manuale decade */
    slots[0].connected = false;
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "LAPTOP", 4000) == 1);
    TEST_ASSERT(st.manual_slot == -1);

    /* Quando slot 0 si ricollega, la scelta manuale non torna indietro automaticamente */
    slots[0].connected = true;
    slots[0].idle_s = 1;
    slots[1].gaming_active = true;
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "DESKTOP", 4500) == 1);
}

static void test_idle_hysteresis_10s(void)
{
    dp_pc_arb_state_t st;
    dp_pc_arb_init(&st);

    dp_pc_slot_info_t slots[DP_MAX_AGENTS];
    slots[0] = make_slot("DESKTOP", true, false, true, 5);
    slots[1] = make_slot("LAPTOP", true, false, true, 20);
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "", 1000) == 0);

    /* Primo passaggio a LAPTOP (has_last_switch era false): consentito subito */
    slots[0].idle_s = 15;
    slots[1].idle_s = 2;
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "", 2000) == 1);

    /* Subito dopo (solo 4 s trascorsi), DESKTOP diventa attivo su mouse/tastiera: isteresi blocca fino a 10 s */
    slots[0].idle_s = 0;
    slots[1].idle_s = 12;
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "", 6000) == 1);
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "", 11999) == 1);

    /* Trascorsi esattamente 10 000 ms (da t=2000 a t=12000), passa a DESKTOP */
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "", 12000) == 0);
}

static void test_old_agent_without_idle_s_compatibility(void)
{
    dp_pc_arb_state_t st;
    dp_pc_arb_init(&st);

    dp_pc_slot_info_t slots[DP_MAX_AGENTS];
    slots[0] = make_slot("OLD-PC", true, false, false, 0);
    slots[1] = make_slot("NEW-PC", true, false, true, 3);
    /* Con un agent vecchio privo di idle_s, ricade su primary_pc (criterio 4) senza crash */
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "OLD-PC", 5000) == 0);
    TEST_ASSERT(dp_pc_arb_select(&st, slots, "NEW-PC", 5000) == 1);
}

int main(void)
{
    test_single_and_empty_slots();
    test_priority_order_and_manual_override();
    test_idle_hysteresis_10s();
    test_old_agent_without_idle_s_compatibility();

    if (g_failures != 0) {
        fprintf(stderr, "[FAIL] test_pc_select: %d failure(s)\n", g_failures);
        return 1;
    }
    printf("[OK] test_pc_select: 4/4 passed\n");
    return 0;
}
