#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

extern void hk_load32(uintptr_t, uintptr_t);
extern void hk_load64(uintptr_t, uintptr_t);
extern void hk_store32(uintptr_t, uintptr_t);
extern void hk_store64(uintptr_t, uintptr_t);

typedef void (*memory_op)(uintptr_t, uintptr_t);

static void check(int ok) {
    if (!ok) exit(1);
}

int main(void) {
    long page = sysconf(_SC_PAGESIZE);
    check(page >= 16);
    size_t size = (size_t)page;
    unsigned char *region = mmap(NULL, 3 * size, PROT_NONE,
                                MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    check(region != MAP_FAILED);
    unsigned char *middle = region + size;
    check(mprotect(middle, size, PROT_READ | PROT_WRITE) == 0);
    const uint64_t patterns[] = {
        UINT64_C(0), UINT64_C(0xffffffffffffffff),
        UINT64_C(0x800000007fc00001), UINT64_C(0x400000003f800000)
    };
    memory_op loads[] = {hk_load32, hk_load64};
    memory_op stores[] = {hk_store32, hk_store64};
    for (unsigned type = 0; type < 2; ++type) {
        for (unsigned edge = 0; edge < 2; ++edge) {
            unsigned char *at = edge ? middle + size - 8 : middle;
            for (unsigned k = 0; k < sizeof patterns / sizeof patterns[0]; ++k) {
                uint64_t words[2] = {UINT64_C(0xdeadbeef), UINT64_C(0xffffffffffffffff)};
                memset(middle, 0xa5, size);
                memcpy(at, &patterns[k], 8);
                loads[type]((uintptr_t)at, (uintptr_t)words);
                check(words[0] == patterns[k] && words[1] == 0);
                words[0] = patterns[k];
                words[1] = UINT64_C(0x123456789abcdef0);
                memset(middle, 0xa5, size);
                stores[type]((uintptr_t)words, (uintptr_t)at);
                uint64_t actual;
                memcpy(&actual, at, 8);
                check(actual == patterns[k]);
                for (size_t n = 0; n < size; ++n) {
                    if (middle + n < at || middle + n >= at + 8) check(middle[n] == 0xa5);
                }
            }
        }
    }
    check(munmap(region, 3 * size) == 0);
    puts("PASS 32 guarded loads/stores with exact byte extents");
    return 0;
}
