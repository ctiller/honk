/* Runs reenter.honk: its text must come back as written. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "reenter.h"

int64_t host_cb(int64_t n) { return push_many(n); }

static char got[64];
void show(const uint8_t *p, int64_t n) {
    if (n > 0 && (size_t)n < sizeof got) memcpy(got, p, (size_t)n);
}

int main(void) {
    honk_init(0, NULL);
    held_text(5);
    int ok = strcmp(got, "hello 5 world") == 0;
    printf("%-34s %s%s\n", "text kept across a nested export", got, ok ? "" : "  FAILED");
    return ok ? 0 : 1;
}
