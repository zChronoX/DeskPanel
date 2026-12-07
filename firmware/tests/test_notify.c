#include "notify_queue.h"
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

static void test_parse_notify_kinds_and_validation(void)
{
    const char *msg_json =
        "{\"v\":1,\"host\":\"PC\",\"notify\":{\"id\":101,\"app\":\"Discord\","
        "\"title\":\"Alice\",\"body\":\"Ready for ranked?\",\"kind\":\"message\"}}";
    dp_metrics_t m;
    TEST_ASSERT(dp_parse_metrics_json(msg_json, &m));
    TEST_ASSERT(m.notify.valid);
    TEST_ASSERT(m.notify.id == 101);
    TEST_ASSERT(strcmp(m.notify.app, "Discord") == 0);
    TEST_ASSERT(strcmp(m.notify.title, "Alice") == 0);
    TEST_ASSERT(strcmp(m.notify.body, "Ready for ranked?") == 0);
    TEST_ASSERT(m.notify.kind == 1);

    const char *call_json =
        "{\"v\":1,\"host\":\"PC\",\"notify\":{\"id\":202,\"app\":\"Teams\","
        "\"title\":\"\",\"body\":\"\",\"kind\":\"call\"}}";
    TEST_ASSERT(dp_parse_metrics_json(call_json, &m));
    TEST_ASSERT(m.notify.valid);
    TEST_ASSERT(m.notify.id == 202);
    TEST_ASSERT(m.notify.kind == 2);
    TEST_ASSERT(m.notify.title[0] == '\0');

    const char *bad_json =
        "{\"v\":1,\"host\":\"PC\",\"notify\":{\"id\":0,\"app\":\"Discord\",\"kind\":\"other\"}}";
    TEST_ASSERT(dp_parse_metrics_json(bad_json, &m));
    TEST_ASSERT(!m.notify.valid);
}

static void test_notify_queue_cap_3_evicts_oldest_and_dedups(void)
{
    dp_notify_queue_t q;
    dp_notify_queue_init(&q);

    dp_notify_t n;
    memset(&n, 0, sizeof(n));
    n.valid = true;

    for (int i = 1; i <= 4; i++) {
        n.id = i;
        snprintf(n.app, sizeof(n.app), "App%d", i);
        snprintf(n.title, sizeof(n.title), "Title %d", i);
        n.kind = 1;
        TEST_ASSERT(dp_notify_queue_push(&q, &n));
    }

    /* Duplicato dello stesso ID rifiutato */
    TEST_ASSERT(!dp_notify_queue_push(&q, &n));

    /* La coda tiene massimo 3 elementi (evitta ID 1 -> rimangono 2, 3, 4) */
    TEST_ASSERT(q.count == 3);
    const dp_notify_t *front = dp_notify_queue_peek(&q);
    TEST_ASSERT(front != NULL && front->id == 2);

    TEST_ASSERT(dp_notify_queue_pop(&q));
    front = dp_notify_queue_peek(&q);
    TEST_ASSERT(front != NULL && front->id == 3);

    TEST_ASSERT(dp_notify_queue_pop(&q));
    front = dp_notify_queue_peek(&q);
    TEST_ASSERT(front != NULL && front->id == 4);

    TEST_ASSERT(dp_notify_queue_pop(&q));
    TEST_ASSERT(dp_notify_queue_peek(&q) == NULL);
}

int main(void)
{
    test_parse_notify_kinds_and_validation();
    test_notify_queue_cap_3_evicts_oldest_and_dedups();
    printf("[OK] test_notify: 2/2 passed\n");
    return 0;
}
