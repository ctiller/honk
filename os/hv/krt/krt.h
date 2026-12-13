/* The kernel runtime's view of honkc's runtime declarations (gs_rt.h is
   runtime.h as honkc emits it, cut from the program's C by build.sh). */
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <stdlib.h>
#include <setjmp.h>
#define GS_SEPARATE_RUNTIME 1
#define GS_RUNTIME_OBJECT 1
#include "gs_rt.h"
#include "../shim/hv.h"
void krt_pool(void *base, u64 size);
