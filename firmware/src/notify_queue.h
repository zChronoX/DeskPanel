#ifndef DP_NOTIFY_QUEUE_H
#define DP_NOTIFY_QUEUE_H

#include "protocol.h"
#include <string.h>

#define DP_NOTIFY_MAX_QUEUE 3

typedef struct {
    dp_notify_t items[DP_NOTIFY_MAX_QUEUE];
    int         count;
    int64_t     last_pushed_id;
} dp_notify_queue_t;

static inline void dp_notify_queue_init(dp_notify_queue_t *q)
{
    if (!q) return;
    memset(q, 0, sizeof(*q));
}

static inline bool dp_notify_queue_push(dp_notify_queue_t *q, const dp_notify_t *item)
{
    if (!q || !item || !item->valid || item->id <= 0 || item->app[0] == '\0') {
        return false;
    }
    if (item->id <= q->last_pushed_id) {
        return false;
    }
    for (int i = 0; i < q->count; i++) {
        if (q->items[i].id == item->id) {
            return false;
        }
    }
    if (q->count >= DP_NOTIFY_MAX_QUEUE) {
        for (int i = 1; i < DP_NOTIFY_MAX_QUEUE; i++) {
            q->items[i - 1] = q->items[i];
        }
        q->items[DP_NOTIFY_MAX_QUEUE - 1] = *item;
    } else {
        q->items[q->count++] = *item;
    }
    q->last_pushed_id = item->id;
    return true;
}

static inline const dp_notify_t *dp_notify_queue_peek(const dp_notify_queue_t *q)
{
    if (!q || q->count <= 0) {
        return NULL;
    }
    return &q->items[0];
}

static inline bool dp_notify_queue_pop(dp_notify_queue_t *q)
{
    if (!q || q->count <= 0) {
        return false;
    }
    for (int i = 1; i < q->count; i++) {
        q->items[i - 1] = q->items[i];
    }
    q->count--;
    memset(&q->items[q->count], 0, sizeof(q->items[0]));
    return true;
}

#endif /* DP_NOTIFY_QUEUE_H */
