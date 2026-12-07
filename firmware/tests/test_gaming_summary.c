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

static void test_parse_summary_with_rtss(void)
{
    const char *json =
        "{\"v\":1,\"host\":\"RIG\",\"ts\":1710000000,"
        "\"cpu\":{\"load\":18.0},\"ram\":{\"used_pct\":45.0,\"used_gb\":7.2,\"total_gb\":16.0},"
        "\"gaming\":{\"active\":false,\"rtss\":true,\"fps\":0,\"fps_avg\":0,\"fps_low1\":0,\"frametime_ms\":0},"
        "\"gaming_summary\":{\"id\":5,\"name\":\"Cyberpunk 2077\",\"duration_s\":1845,"
        "\"rtss\":true,\"fps_avg\":139,\"fps_low1\":118,\"frametime_avg_ms\":7.2,"
        "\"cpu_temp_max\":74.4,\"gpu_temp_max\":69.8,\"gpu_load_avg\":91}}";

    dp_metrics_t m;
    TEST_ASSERT(dp_parse_metrics_json(json, &m));
    TEST_ASSERT(m.gaming_summary.valid);
    TEST_ASSERT(m.gaming_summary.id == 5);
    TEST_ASSERT(strcmp(m.gaming_summary.name, "Cyberpunk 2077") == 0);
    TEST_ASSERT(m.gaming_summary.duration_s == 1845);
    TEST_ASSERT(m.gaming_summary.rtss);
    TEST_ASSERT(m.gaming_summary.fps_avg == 139);
    TEST_ASSERT(m.gaming_summary.fps_low1 == 118);
    TEST_ASSERT(m.gaming_summary.ft_avg_tenths == 72);
    TEST_ASSERT(m.gaming_summary.has_cpu_temp_max);
    TEST_ASSERT(m.gaming_summary.cpu_temp_max > 74.0f && m.gaming_summary.cpu_temp_max < 75.0f);
    TEST_ASSERT(m.gaming_summary.has_gpu_temp_max);
    TEST_ASSERT(m.gaming_summary.has_gpu_load_avg);
    TEST_ASSERT(m.gaming_summary.gpu_load_avg == 91);

    TEST_ASSERT(dp_gaming_summary_should_show(0, &m.gaming_summary, true));
    TEST_ASSERT(!dp_gaming_summary_should_show(5, &m.gaming_summary, true));
    TEST_ASSERT(!dp_gaming_summary_should_show(0, &m.gaming_summary, false));
}

static void test_parse_summary_without_rtss_and_short_reject(void)
{
    const char *no_rtss =
        "{\"v\":1,\"host\":\"RIG\",\"gaming_summary\":{\"id\":9,\"name\":\"Elden Ring\","
        "\"duration_s\":900,\"rtss\":false,\"gpu_temp_max\":76.2}}";
    dp_metrics_t m;
    TEST_ASSERT(dp_parse_metrics_json(no_rtss, &m));
    TEST_ASSERT(m.gaming_summary.valid);
    TEST_ASSERT(m.gaming_summary.id == 9);
    TEST_ASSERT(!m.gaming_summary.rtss);
    TEST_ASSERT(!m.gaming_summary.has_cpu_temp_max);
    TEST_ASSERT(m.gaming_summary.has_gpu_temp_max);

    const char *too_short =
        "{\"v\":1,\"host\":\"RIG\",\"gaming_summary\":{\"id\":10,\"name\":\"Hades\","
        "\"duration_s\":59,\"rtss\":true,\"fps_avg\":120}}";
    TEST_ASSERT(dp_parse_metrics_json(too_short, &m));
    TEST_ASSERT(!m.gaming_summary.valid);
    TEST_ASSERT(!dp_gaming_summary_should_show(0, &m.gaming_summary, true));

    const char *bad_id =
        "{\"v\":1,\"host\":\"RIG\",\"gaming_summary\":{\"id\":0,\"name\":\"Hades\",\"duration_s\":300}}";
    TEST_ASSERT(dp_parse_metrics_json(bad_id, &m));
    TEST_ASSERT(!m.gaming_summary.valid);
}

static void test_parse_cfg_cmd_gaming_summary(void)
{
    dp_board_cfg_cmd_t c;
    TEST_ASSERT(dp_parse_board_cfg_cmd("{\"cmd\":\"set_board_cfg\",\"gaming_summary\":false}", &c));
    TEST_ASSERT(c.has_gaming_summary);
    TEST_ASSERT(!c.gaming_summary);

    TEST_ASSERT(dp_parse_board_cfg_cmd("{\"cmd\":\"set_board_cfg\",\"gaming_summary\":true}", &c));
    TEST_ASSERT(c.has_gaming_summary);
    TEST_ASSERT(c.gaming_summary);
}

int main(void)
{
    test_parse_summary_with_rtss();
    test_parse_summary_without_rtss_and_short_reject();
    test_parse_cfg_cmd_gaming_summary();
    printf("[OK] test_gaming_summary: 3/3 passed\n");
    return 0;
}
