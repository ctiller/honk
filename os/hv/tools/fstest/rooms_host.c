/* Runs rooms.honk: for each depth k of the defer, catching a failure in it
   (modes 1 to 3) must not change whether kept has room there, and some depth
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

int main(int argc, char **argv) {
    (void)argv;
    int64_t z = argc - 1; /* 0: not known to the compiler */
    honk_init(0, NULL);
    int bad = 0, fit = 0, nofit = 0;
    for (int64_t k = 0; k < 128; k++) {
        int64_t want[4] = {0, -5, -5, -7}, last[4], n[4], first[4], r[4];
        for (int m = 0; m < 4; m++) {
            nn = 0;
            r[m] = rooms(k, m, z);
            n[m] = nn;
            first[m] = notes[0];
            last[m] = nn ? notes[nn - 1] : 0;
        }
        if (n[0] == 0) break; /* (down itself ran out first) */
        fit += last[0] == 48;
        nofit += last[0] == -7;
        for (int m = 0; m < 4; m++) {
            if (r[m] == -7 && n[m] == (m ? 2 : 1) && (!m || first[m] == want[m]) && last[m] == last[0])
                continue;
            printf("defer at depth %2ld: %ld, then %ld past caught failure %d  FAILED\n", (long)k,
                   (long)last[0], (long)last[m], m);
            bad = 1;
        }
    }
    int ok = !bad && fit && nofit;
    printf("%-34s %s (room at %d depths, none at %d)\n", "a defer keeps its frame's room",
           ok ? "ok" : "FAILED", fit, nofit);
    return !ok;
}
