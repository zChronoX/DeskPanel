#include "drm_clip.h"

#include <stdio.h>
#include <stdlib.h>

#define TEST_ASSERT(cond)                                                       \
    do {                                                                        \
        if (!(cond)) {                                                          \
            fprintf(stderr, "[FAIL] %s:%d: %s\n", __FILE__, __LINE__, #cond);   \
            return 1;                                                           \
        }                                                                       \
    } while (0)

int main(void)
{
    dp_clip_accum_t a;
    const dp_clip_rect_t *rects = NULL;

    /* 1. Accumulatore vuoto */
    dp_clip_reset(&a);
    TEST_ASSERT(dp_clip_get(&a, &rects) == 0);

    /* 2. Singolo rettangolo -> coordinate DRM esclusive (x2 = cx2+1, y2 = cy2+1) */
    dp_clip_add(&a, 10, 20, 49, 99, 480, 800);
    TEST_ASSERT(dp_clip_get(&a, &rects) == 1);
    TEST_ASSERT(rects[0].x1 == 10 && rects[0].y1 == 20);
    TEST_ASSERT(rects[0].x2 == 50 && rects[0].y2 == 100);

    /* 3. Clipping fuori schermo ignorato, clipping parziale ritagliato al pannello */
    dp_clip_reset(&a);
    dp_clip_add(&a, -20, -10, -1, 50, 480, 800);
    dp_clip_add(&a, 480, 0, 500, 10, 480, 800);
    TEST_ASSERT(dp_clip_get(&a, &rects) == 0);

    dp_clip_add(&a, -10, 790, 25, 850, 480, 800);
    TEST_ASSERT(dp_clip_get(&a, &rects) == 1);
    TEST_ASSERT(rects[0].x1 == 0 && rects[0].y1 == 790);
    TEST_ASSERT(rects[0].x2 == 26 && rects[0].y2 == 800);

    /* 4. Rettangolo interamente contenuto in uno precedente viene ignorato */
    dp_clip_reset(&a);
    dp_clip_add(&a, 100, 100, 199, 199, 480, 800);
    dp_clip_add(&a, 110, 120, 150, 160, 480, 800);
    TEST_ASSERT(dp_clip_get(&a, &rects) == 1);
    TEST_ASSERT(rects[0].x1 == 100 && rects[0].y1 == 100);
    TEST_ASSERT(rects[0].x2 == 200 && rects[0].y2 == 200);

    /* 5. Fino a 16 rettangoli distinti mantenuti separati */
    dp_clip_reset(&a);
    for (int32_t i = 0; i < 16; i++) {
        dp_clip_add(&a, i * 20, i * 30, i * 20 + 9, i * 30 + 9, 480, 800);
    }
    TEST_ASSERT(dp_clip_get(&a, &rects) == 16);
    TEST_ASSERT(rects[15].x1 == 300 && rects[15].y1 == 450);
    TEST_ASSERT(rects[15].x2 == 310 && rects[15].y2 == 460);

    /* 6. Il 17esimo rettangolo fa collassare tutto in 1 bounding box globale */
    dp_clip_add(&a, 400, 700, 449, 749, 480, 800);
    TEST_ASSERT(dp_clip_get(&a, &rects) == 1);
    TEST_ASSERT(rects[0].x1 == 0 && rects[0].y1 == 0);
    TEST_ASSERT(rects[0].x2 == 450 && rects[0].y2 == 750);

    /* 7. Reset successivo pulito */
    dp_clip_reset(&a);
    TEST_ASSERT(dp_clip_get(&a, &rects) == 0);
    dp_clip_add(&a, 5, 5, 14, 14, 480, 800);
    TEST_ASSERT(dp_clip_get(&a, &rects) == 1);
    TEST_ASSERT(rects[0].x1 == 5 && rects[0].y1 == 5);
    TEST_ASSERT(rects[0].x2 == 15 && rects[0].y2 == 15);

    printf("[OK] test_drm_clip: tutti i test superati.\n");
    return 0;
}
