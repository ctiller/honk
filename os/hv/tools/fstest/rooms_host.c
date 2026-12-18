/* Runs rooms.honk: for each depth k of the defer, catching a divide in it
   (mode 1) must not change whether kept has room there, and some depth
   must leave it room and some not. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "rooms.h"

typedef struct { uint8_t x[6000]; } big;
big give(int64_t n) {
    static big r;
    memset(&r, (int)n, sizeof r);
    return r;
}
static int64_t notes[4], nn;
void note(int64_t v) {
    if (nn < 4) notes[nn++] = v;
}

int main(void) {
    honk_init(0, NULL);
    int bad = 0, fit = 0, nofit = 0;
    for (int64_t k = 0; k < 128; k++) {
        nn = 0;
        int64_t r0 = rooms(k, 0), n0 = nn, a = notes[0];
        nn = 0;
        int64_t r1 = rooms(k, 1), n1 = nn, b = notes[nn > 0 ? nn - 1 : 0];
        if (n0 == 0 && n1 == 0) break; /* (down itself ran out first) */
        int ok = r0 == -7 && r1 == -7 && n0 == 1 && n1 == 2 && notes[0] == -5 && a == b;
        fit += a == 48;
        nofit += a == -7;
        if (!ok) {
            printf("defer at depth %2ld: %ld, then %ld past a caught divide  FAILED\n", (long)k, (long)a, (long)b);
            bad = 1;
        }
    }
    int ok = !bad && fit && nofit;
    printf("%-34s %s (room at %d depths, none at %d)\n", "a defer keeps its frame's room",
           ok ? "ok" : "FAILED", fit, nofit);
    return !ok;
}
