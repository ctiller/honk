/* `honkc build --freestanding` (docs/findings/freestanding-mode.md): what the program's C unit
   starts with in place of the platform's headers, for a machine with no
   operating system. Only the C compiler's own freestanding headers are
   included; the C library functions the runtime and the generated code
   call are declared here and defined by the runtime after runtime.h
   (freestanding_rt.h). One processor, so no thread-local storage, and
   no threads. */
#define GS_FREESTANDING 1
#define GS_TLS
#define GS_NEED_THREADS 0
/* A data stack's region (§10.4): what each holds, committed whole. */
#ifndef GS_STACK_RESERVE
#define GS_STACK_RESERVE (1ull << 20)
#endif
#include <stdint.h>
#include <stddef.h>
#include <stdarg.h>
/* The C library: the four functions the C compiler itself may call keep
   their names, as weak definitions a kernel's own replace; the rest are
   the runtime's own, under gs_fs_ names (freestanding_rt.h). */
void *memcpy(void *, const void *, size_t);
void *memmove(void *, const void *, size_t);
void *memset(void *, int, size_t);
int memcmp(const void *, const void *, size_t);
#define memchr gs_fs_memchr
#define strlen gs_fs_strlen
#define malloc gs_fs_malloc
#define calloc gs_fs_calloc
#define realloc gs_fs_realloc
#define free gs_fs_free_
static void *memchr(const void *, int, size_t);
static size_t strlen(const char *);
static void *malloc(size_t);
static void *calloc(size_t, size_t);
static void *realloc(void *, size_t);
static void free(void *);
/* Floating point is not supported (the runtime defines none of these),
   but the runtime's header helpers name them. */
#define GS_FS_MATH1(fn) double fn(double); float fn##f(float);
#define GS_FS_MATH2(fn) double fn(double, double); float fn##f(float, float);
GS_FS_MATH1(sqrt) GS_FS_MATH1(sin) GS_FS_MATH1(cos) GS_FS_MATH1(tan) GS_FS_MATH1(asin)
GS_FS_MATH1(acos) GS_FS_MATH1(atan) GS_FS_MATH1(exp) GS_FS_MATH1(log) GS_FS_MATH1(log2)
GS_FS_MATH1(log10) GS_FS_MATH1(floor) GS_FS_MATH1(ceil) GS_FS_MATH1(round) GS_FS_MATH1(trunc)
GS_FS_MATH1(fabs) GS_FS_MATH2(atan2) GS_FS_MATH2(pow) GS_FS_MATH2(fmod) GS_FS_MATH1(cbrt)
GS_FS_MATH2(hypot) GS_FS_MATH1(exp2) GS_FS_MATH1(expm1) GS_FS_MATH1(log1p) GS_FS_MATH1(sinh)
GS_FS_MATH1(cosh) GS_FS_MATH1(tanh) GS_FS_MATH2(copysign)
#undef GS_FS_MATH1
#undef GS_FS_MATH2
#define INFINITY __builtin_inff()
#define NAN __builtin_nanf("")
/* The catch frames' jump buffer, for the runtime's own setjmp and longjmp
   (freestanding_rt.h): the registers a call preserves, the stack pointer
   and the resume address. */
typedef void *jmp_buf[10];
__attribute__((returns_twice)) int gs_fs_setjmp(void *b);
__attribute__((noreturn)) void gs_fs_longjmp(void *b, int v);
