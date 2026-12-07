#include "protocol.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void dp_cover_store_jpeg_b64(int art_id, const char *b64_ptr, size_t b64_len)
{
    (void)art_id;
    (void)b64_ptr;
    (void)b64_len;
}

#define TEST_ASSERT(cond)                                                          \
    do {                                                                           \
        if (!(cond)) {                                                             \
            fprintf(stderr, "FAIL %s:%d: %s\n", __FILE__, __LINE__, #cond);       \
            exit(1);                                                               \
        }                                                                          \
    } while (0)

static void test_cpu_power_valid_and_bounds(void)
{
    dp_metrics_t m;

    const char *ok_json =
        "{\"v\":1,\"host\":\"RIG\","
        "\"cpu\":{\"load\":3.2,\"freq_mhz\":4200,\"temp\":39.9,\"power_w\":25.4,\"cores\":[7,9,3]}}";
    TEST_ASSERT(dp_parse_metrics_json(ok_json, &m));
    TEST_ASSERT(m.has_cpu_freq && m.cpu_freq_mhz == 4200);
    TEST_ASSERT(m.has_cpu_temp && m.cpu_temp > 39.8f && m.cpu_temp < 40.0f);
    TEST_ASSERT(m.has_cpu_power && m.cpu_power_w > 25.3f && m.cpu_power_w < 25.5f);

    const char *max_json = "{\"v\":1,\"cpu\":{\"load\":10,\"power_w\":500.0}}";
    TEST_ASSERT(dp_parse_metrics_json(max_json, &m));
    TEST_ASSERT(!m.has_cpu_temp);
    TEST_ASSERT(m.has_cpu_power && m.cpu_power_w >= 499.9f && m.cpu_power_w <= 500.1f);

    const char *absent_json = "{\"v\":1,\"cpu\":{\"load\":10,\"freq_mhz\":3600}}";
    TEST_ASSERT(dp_parse_metrics_json(absent_json, &m));
    TEST_ASSERT(!m.has_cpu_temp);
    TEST_ASSERT(!m.has_cpu_power);

    const char *zero_json = "{\"v\":1,\"cpu\":{\"load\":10,\"power_w\":0}}";
    TEST_ASSERT(dp_parse_metrics_json(zero_json, &m));
    TEST_ASSERT(!m.has_cpu_power);

    const char *neg_json = "{\"v\":1,\"cpu\":{\"load\":10,\"power_w\":-12.5}}";
    TEST_ASSERT(dp_parse_metrics_json(neg_json, &m));
    TEST_ASSERT(!m.has_cpu_power);

    const char *over_json = "{\"v\":1,\"cpu\":{\"load\":10,\"power_w\":500.1}}";
    TEST_ASSERT(dp_parse_metrics_json(over_json, &m));
    TEST_ASSERT(!m.has_cpu_power);
}

static void test_legacy_board_cfg_ignores_cpu_temp(void)
{
    dp_board_cfg_cmd_t c;
    const char *legacy =
        "{\"cmd\":\"set_board_cfg\",\"theme\":1,\"cpu_temp\":true,\"warn_temp_c\":85}";
    TEST_ASSERT(dp_parse_board_cfg_cmd(legacy, &c));
    TEST_ASSERT(c.has_theme && c.theme_mode == 1);
    TEST_ASSERT(c.has_warn_temp_c && c.warn_temp_c == 85);
}

static void test_cpu_footer_formatting(void)
{
    char buf[64];

    dp_format_cpu_footer(buf, sizeof(buf), true, 4200, true, 25.4f);
    TEST_ASSERT(strcmp(buf, "4200 MHz \xC2\xB7 25 W") == 0);

    dp_format_cpu_footer(buf, sizeof(buf), true, 4200, false, 0.0f);
    TEST_ASSERT(strcmp(buf, "4200 MHz") == 0);

    dp_format_cpu_footer(buf, sizeof(buf), false, 0, true, 25.4f);
    TEST_ASSERT(strcmp(buf, "25 W") == 0);

    dp_format_cpu_footer(buf, sizeof(buf), false, 0, false, 0.0f);
    TEST_ASSERT(strcmp(buf, "\xE2\x80\x94 MHz") == 0);

    /* Potenza fuori intervallo non deve comparire */
    dp_format_cpu_footer(buf, sizeof(buf), true, 3800, true, 550.0f);
    TEST_ASSERT(strcmp(buf, "3800 MHz") == 0);
}

int main(void)
{
    test_cpu_power_valid_and_bounds();
    test_legacy_board_cfg_ignores_cpu_temp();
    test_cpu_footer_formatting();
    printf("[OK] test_protocol_cpu: 3/3 passed\n");
    return 0;
}
