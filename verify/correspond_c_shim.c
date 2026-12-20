/* The C backend's runs for the correspondence (verify/correspond_c.honk):
   linked into the program with -Wl,--wrap for each runtime function below,
   it records, in the file corr.log of the working directory, each call the
   program makes of them, and answers as correspond_script.honk's script
   does: a clock read advances its clock by 1 ns, a sleep both clocks by
   its time without sleeping, every random seed is 0, the environment has
   no variable, and the file system and processes answer nothing. Every
   atomic operation of the program is recorded through gs_corr_load,
   gs_corr_cas and gs_corr_written, which correspond_c.honk has the
   program's C call in place of the runtime's macros, and every atomic
   global's address through gs_corr_global.

   A record is a tag byte and then numbers of 8 bytes, the low first, and
   bytes, written to the log by one write(2), so that one written where
   another thread's is under way, or from a signal handler, is whole:
     g key addr name          an atomic global's key, address and name
     w name                   gs_atomic_written: a write to the atomic
                              of that name begins
     l addr size value        gs_atomic_load read value
     c addr size value ok     gs_atomic_cas stored value where ok
                              (each done under the log's lock, so that
                              they are in the log in the order they act)
     h name text a0           a host call: its runtime name, the text it
                              writes or names, its first number
     f name a0 msg file line err thread
                              a failure's runtime call, its first number,
                              the message it was passed (gs_checkfail_msg,
                              gs_abort_msg, gs_contract_fail; else none),
                              its place, the bytes the program had written
                              to standard error, and the number of the
                              thread that made it (corr_me)
     r                        after an f, the program went on: a call of
                              the runtime's regions (gs_catch_end, ...)
                              or a wait for a thread
     x code err               gs_exit
     q code err thread        _exit, _Exit or exit: the process ends, on
                              the thread of that number
     e err                    the process ends by exit (main returned)
   where name, text and file are a length and then the bytes. */
#define _POSIX_C_SOURCE 200809L
#include <fcntl.h>
#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef struct { uint8_t *data; int64_t len; } sl_u8;
typedef struct { void *hdr; void *stk; } gs_rref;

static pthread_mutex_t corr_lock = PTHREAD_MUTEX_INITIALIZER;
static int corr_fd = -1;
static int64_t corr_err;   /* the bytes written to standard error */
static int64_t corr_time, corr_mono;
static int corr_pending;   /* an f is the last record */
static uint64_t corr_threads;   /* the threads given a number */
static __thread uint64_t corr_thread;   /* this thread's, 0 until it has one */

/* This thread's number, from 1: each thread's its own, never another's
   that has ended (as a native thread's id may be). Lock-free, for a signal
   handler. */
static uint64_t corr_me(void) {
    if (corr_thread == 0) corr_thread = __atomic_add_fetch(&corr_threads, 1, __ATOMIC_SEQ_CST);
    return corr_thread;
}

/* A record under way: its bytes, in small or else on the heap. */
typedef struct { uint8_t small[256]; uint8_t *p; size_t n, cap; } corr_rec;

static void corr_open(void) {
    if (corr_fd < 0) corr_fd = open("corr.log", O_WRONLY | O_CREAT | O_APPEND, 0644);
    if (corr_fd < 0) _exit(121);
}

static void corr_put(corr_rec *r, const void *p, size_t n) {
    if (r->n + n > r->cap) {
        size_t cap = 2 * (r->n + n);
        uint8_t *q = (uint8_t *)malloc(cap);
        if (!q) _exit(121);
        memcpy(q, r->p, r->n);
        if (r->p != r->small) free(r->p);
        r->p = q;
        r->cap = cap;
    }
    memcpy(r->p + r->n, p, n);
    r->n += n;
}

static void corr_begin(corr_rec *r, char t) {
    r->p = r->small;
    r->n = 0;
    r->cap = sizeof r->small;
    corr_put(r, &t, 1);
}

/* The record, written by one write(2) (O_APPEND), and freed. */
static void corr_end(corr_rec *r) {
    const uint8_t *b = r->p;
    size_t n = r->n;
    corr_open();
    while (n > 0) {
        ssize_t k = write(corr_fd, b, n);
        if (k <= 0) _exit(121);
        b += k;
        n -= (size_t)k;
    }
    if (r->p != r->small) free(r->p);
}

static void corr_num(corr_rec *r, uint64_t v) {
    uint8_t b[8];
    int i;
    for (i = 0; i < 8; i++) b[i] = (uint8_t)(v >> (8 * i));
    corr_put(r, b, 8);
}

static void corr_bytes(corr_rec *r, const void *p, int64_t n) {
    corr_num(r, (uint64_t)n);
    if (n > 0) corr_put(r, p, (size_t)n);
}

static void corr_str(corr_rec *r, const char *s) { corr_bytes(r, s, s ? (int64_t)strlen(s) : 0); }

/* A record of the lock's holder, and then no f is the last. */
static void corr_done(corr_rec *r) {
    corr_end(r);
    corr_pending = 0;
}

static void corr_host(const char *name, const void *text, int64_t n, uint64_t a0) {
    pthread_mutex_lock(&corr_lock);
    corr_rec r;
    corr_begin(&r, 'h');
    corr_str(&r, name);
    corr_bytes(&r, text, n);
    corr_num(&r, a0);
    corr_done(&r);
    pthread_mutex_unlock(&corr_lock);
}

static uint64_t corr_mask(int64_t size, uint64_t v) {
    return size >= 8 ? v : v & ((UINT64_C(1) << (8 * size)) - 1);
}

void gs_corr_global(uint64_t key, const void *p, const char *name);
void gs_corr_written(const uint8_t *name, int64_t len);
uint64_t gs_corr_load(void *p, int64_t size);
int gs_corr_cas(void *p, int64_t size, uint64_t e, uint64_t v);

void gs_corr_global(uint64_t key, const void *p, const char *name) {
    pthread_mutex_lock(&corr_lock);
    corr_rec r;
    corr_begin(&r, 'g');
    corr_num(&r, key);
    corr_num(&r, (uint64_t)(uintptr_t)p);
    corr_str(&r, name);
    corr_done(&r);
    pthread_mutex_unlock(&corr_lock);
}

void gs_corr_written(const uint8_t *name, int64_t len) {
    pthread_mutex_lock(&corr_lock);
    corr_rec r;
    corr_begin(&r, 'w');
    corr_bytes(&r, name, len);
    corr_done(&r);
    pthread_mutex_unlock(&corr_lock);
}

/* An atomic operation of size bytes at p, the bits of its operands and
   its result in the low bytes: done and recorded under the lock, so the
   log's order of atomic operations is the order they acted in. */
uint64_t gs_corr_load(void *p, int64_t size) {
    uint64_t v;
    pthread_mutex_lock(&corr_lock);
    switch (size) {
    case 1: v = __atomic_load_n((uint8_t *)p, __ATOMIC_SEQ_CST); break;
    case 2: v = __atomic_load_n((uint16_t *)p, __ATOMIC_SEQ_CST); break;
    case 4: v = __atomic_load_n((uint32_t *)p, __ATOMIC_SEQ_CST); break;
    default: v = __atomic_load_n((uint64_t *)p, __ATOMIC_SEQ_CST); break;
    }
    {
        corr_rec r;
        corr_begin(&r, 'l');
        corr_num(&r, (uint64_t)(uintptr_t)p);
        corr_num(&r, (uint64_t)size);
        corr_num(&r, v);
        corr_done(&r);
    }
    pthread_mutex_unlock(&corr_lock);
    return v;
}

int gs_corr_cas(void *p, int64_t size, uint64_t e, uint64_t v) {
    int ok;
    pthread_mutex_lock(&corr_lock);
    switch (size) {
    case 1: {
        uint8_t x = (uint8_t)e;
        ok = __atomic_compare_exchange_n((uint8_t *)p, &x, (uint8_t)v, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
        break;
    }
    case 2: {
        uint16_t x = (uint16_t)e;
        ok = __atomic_compare_exchange_n((uint16_t *)p, &x, (uint16_t)v, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
        break;
    }
    case 4: {
        uint32_t x = (uint32_t)e;
        ok = __atomic_compare_exchange_n((uint32_t *)p, &x, (uint32_t)v, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
        break;
    }
    default: {
        uint64_t x = e;
        ok = __atomic_compare_exchange_n((uint64_t *)p, &x, v, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
        break;
    }
    }
    {
        corr_rec r;
        corr_begin(&r, 'c');
        corr_num(&r, (uint64_t)(uintptr_t)p);
        corr_num(&r, (uint64_t)size);
        corr_num(&r, corr_mask(size, v));
        corr_num(&r, ok ? 1 : 0);
        corr_done(&r);
    }
    pthread_mutex_unlock(&corr_lock);
    return ok;
}

static void corr_returned(void) {
    pthread_mutex_lock(&corr_lock);
    corr_rec r;
    corr_begin(&r, 'e');
    corr_num(&r, (uint64_t)corr_err);
    corr_done(&r);
    pthread_mutex_unlock(&corr_lock);
}

static void corr_start(void) __attribute__((constructor));
static void corr_start(void) {
    corr_open();
    atexit(corr_returned);
}

/* The process's end, from wherever it comes: the runtime's _Exit
   (gs_end), its _exit (a guard page's fault, in a signal handler; gs_panic)
   or an exit. No lock: the holder may be the thread the signal stopped;
   the record is whole all the same (corr_end). */
static void corr_quit(int code) {
    uint8_t b[25];
    int i;
    uint64_t v = (uint64_t)(int64_t)code, e = (uint64_t)corr_err, me = corr_me();
    b[0] = 'q';
    for (i = 0; i < 8; i++) b[1 + i] = (uint8_t)(v >> (8 * i));
    for (i = 0; i < 8; i++) b[9 + i] = (uint8_t)(e >> (8 * i));
    for (i = 0; i < 8; i++) b[17 + i] = (uint8_t)(me >> (8 * i));
    if (corr_fd >= 0) {
        ssize_t k = write(corr_fd, b, sizeof b);
        (void)k;
    }
}

void __real__exit(int code);
void __wrap__exit(int code);
void __wrap__exit(int code) {
    corr_quit(code);
    __real__exit(code);
}

void __real__Exit(int code);
void __wrap__Exit(int code);
void __wrap__Exit(int code) {
    corr_quit(code);
    __real__Exit(code);
}

void __real_exit(int code);
void __wrap_exit(int code);
void __wrap_exit(int code) {
    corr_quit(code);
    __real_exit(code);
}

/* The program goes on after a failure a region took: an r, so that the f
   is not the last record where the run ends later by another way. */
static void corr_went_on(void) {
    if (!__atomic_load_n(&corr_pending, __ATOMIC_SEQ_CST)) return;
    pthread_mutex_lock(&corr_lock);
    if (corr_pending) {
        corr_rec r;
        corr_begin(&r, 'r');
        corr_done(&r);
    }
    pthread_mutex_unlock(&corr_lock);
}

void __real_gs_catch_end(int64_t depth);
void __wrap_gs_catch_end(int64_t depth);
void __wrap_gs_catch_end(int64_t depth) {
    corr_went_on();
    __real_gs_catch_end(depth);
}

int64_t __real_gs_caught_kind(void);
int64_t __wrap_gs_caught_kind(void);
int64_t __wrap_gs_caught_kind(void) {
    corr_went_on();
    return __real_gs_caught_kind();
}

int64_t __real_gs_catch_depth(void);
int64_t __wrap_gs_catch_depth(void);
int64_t __wrap_gs_catch_depth(void) {
    corr_went_on();
    return __real_gs_catch_depth();
}

uint8_t __real_gs_thread_wait(int64_t id, uint8_t **msg, int64_t *len, const char *file, int line);
uint8_t __wrap_gs_thread_wait(int64_t id, uint8_t **msg, int64_t *len, const char *file, int line);
uint8_t __wrap_gs_thread_wait(int64_t id, uint8_t **msg, int64_t *len, const char *file, int line) {
    corr_went_on();
    return __real_gs_thread_wait(id, msg, len, file, line);
}

void *__real_gs_catch_push(int check);
void *__wrap_gs_catch_push(int check);
void *__wrap_gs_catch_push(int check) {
    corr_went_on();
    return __real_gs_catch_push(check);
}

/* Writes and flushes, passed on. */
void __real_gs_out_bytes(const uint8_t *p, int64_t len);
void __wrap_gs_out_bytes(const uint8_t *p, int64_t len);
void __wrap_gs_out_bytes(const uint8_t *p, int64_t len) {
    corr_host("gs_out_bytes", p, len, 0);
    __real_gs_out_bytes(p, len);
}

void __real_gs_os_write_stdout(sl_u8 s);
void __wrap_gs_os_write_stdout(sl_u8 s);
void __wrap_gs_os_write_stdout(sl_u8 s) {
    corr_host("gs_os_write_stdout", s.data, s.len, 0);
    __real_gs_os_write_stdout(s);
}

void __real_gs_os_write_stderr(sl_u8 s);
void __wrap_gs_os_write_stderr(sl_u8 s);
void __wrap_gs_os_write_stderr(sl_u8 s) {
    corr_host("gs_os_write_stderr", s.data, s.len, 0);
    pthread_mutex_lock(&corr_lock);
    corr_err += s.len > 0 ? s.len : 0;
    pthread_mutex_unlock(&corr_lock);
    __real_gs_os_write_stderr(s);
}

void __real_gs_os_flush_stdout(void);
void __wrap_gs_os_flush_stdout(void);
void __wrap_gs_os_flush_stdout(void) {
    corr_host("gs_os_flush_stdout", NULL, 0, 0);
    __real_gs_os_flush_stdout();
}

/* The script's answers. */
int64_t __wrap_gs_os_time_ns(void);
int64_t __wrap_gs_os_time_ns(void) {
    int64_t t;
    corr_host("gs_os_time_ns", NULL, 0, 0);
    pthread_mutex_lock(&corr_lock);
    if (corr_time < INT64_MAX) corr_time++;
    t = corr_time;
    pthread_mutex_unlock(&corr_lock);
    return t;
}

int64_t __wrap_gs_os_clock_ns(void);
int64_t __wrap_gs_os_clock_ns(void) {
    int64_t t;
    corr_host("gs_os_clock_ns", NULL, 0, 0);
    pthread_mutex_lock(&corr_lock);
    if (corr_mono < INT64_MAX) corr_mono++;
    t = corr_mono;
    pthread_mutex_unlock(&corr_lock);
    return t;
}

static int64_t corr_later(int64_t t, int64_t ns) { return t > INT64_MAX - ns ? INT64_MAX : t + ns; }

void __wrap_gs_os_sleep_ms(int64_t ms);
void __wrap_gs_os_sleep_ms(int64_t ms) {
    corr_host("gs_os_sleep_ms", NULL, 0, (uint64_t)ms);
    if (ms <= 0) return;
    pthread_mutex_lock(&corr_lock);
    {
        int64_t ns = ms > INT64_C(9223372036854) ? INT64_MAX : ms * 1000000;
        corr_time = corr_later(corr_time, ns);
        corr_mono = corr_later(corr_mono, ns);
    }
    pthread_mutex_unlock(&corr_lock);
}

uint64_t __wrap_gs_os_random_u64(void);
uint64_t __wrap_gs_os_random_u64(void) {
    corr_host("gs_os_random_u64", NULL, 0, 0);
    return 0;
}

uint8_t __wrap_gs_os_getenv(sl_u8 name, gs_rref out);
uint8_t __wrap_gs_os_getenv(sl_u8 name, gs_rref out) {
    (void)out;
    corr_host("gs_os_getenv", name.data, name.len, 0);
    return 0;
}

uint8_t __wrap_gs_os_resource_dir(gs_rref out);
uint8_t __wrap_gs_os_resource_dir(gs_rref out) {
    (void)out;
    corr_host("gs_os_resource_dir", NULL, 0, 0);
    return 0;
}

uint8_t __wrap_gs_os_current_dir(gs_rref out);
uint8_t __wrap_gs_os_current_dir(gs_rref out) {
    (void)out;
    corr_host("gs_os_current_dir", NULL, 0, 0);
    return 0;
}

/* Standard input is empty (the run's is): passed on. */
uint8_t __real_gs_os_read_line(gs_rref out);
uint8_t __wrap_gs_os_read_line(gs_rref out);
uint8_t __wrap_gs_os_read_line(gs_rref out) {
    corr_host("gs_os_read_line", NULL, 0, 0);
    return __real_gs_os_read_line(out);
}

void __real_gs_os_read_stdin(gs_rref out);
void __wrap_gs_os_read_stdin(gs_rref out);
void __wrap_gs_os_read_stdin(gs_rref out) {
    corr_host("gs_os_read_stdin", NULL, 0, 0);
    __real_gs_os_read_stdin(out);
}

uint8_t __real_gs_os_read_stdin_max(gs_rref out, int64_t max);
uint8_t __wrap_gs_os_read_stdin_max(gs_rref out, int64_t max);
uint8_t __wrap_gs_os_read_stdin_max(gs_rref out, int64_t max) {
    corr_host("gs_os_read_stdin_max", NULL, 0, (uint64_t)max);
    return __real_gs_os_read_stdin_max(out, max);
}

/* The file system and processes: recorded, and refused (honki gives such a
   run no answer to compare). */
#define CORR_REFUSE1(name)                                    \
    uint8_t __wrap_##name(sl_u8 a);                           \
    uint8_t __wrap_##name(sl_u8 a) {                          \
        corr_host(#name, a.data, a.len, 0);                   \
        return 0;                                             \
    }
#define CORR_REFUSE2(name, T2)                                \
    uint8_t __wrap_##name(sl_u8 a, T2 b);                     \
    uint8_t __wrap_##name(sl_u8 a, T2 b) {                    \
        (void)b;                                              \
        corr_host(#name, a.data, a.len, 0);                   \
        return 0;                                             \
    }
CORR_REFUSE2(gs_os_read_file, gs_rref)
CORR_REFUSE2(gs_os_write_file, sl_u8)
CORR_REFUSE2(gs_os_write_file_atomic, sl_u8)
CORR_REFUSE2(gs_os_append_file, sl_u8)
CORR_REFUSE1(gs_os_file_exists)
CORR_REFUSE1(gs_os_remove_file)
CORR_REFUSE2(gs_os_rename_file, sl_u8)
CORR_REFUSE1(gs_os_make_dir)
CORR_REFUSE1(gs_os_is_dir)
CORR_REFUSE1(gs_os_remove_dir)
CORR_REFUSE2(gs_os_list_dir, gs_rref)

uint8_t __wrap_gs_os_stat(sl_u8 path, uint8_t follow, int64_t *kind, int64_t *size, int64_t *mtime,
                          int64_t *mode);
uint8_t __wrap_gs_os_stat(sl_u8 path, uint8_t follow, int64_t *kind, int64_t *size, int64_t *mtime,
                          int64_t *mode) {
    (void)follow; (void)kind; (void)size; (void)mtime; (void)mode;
    corr_host("gs_os_stat", path.data, path.len, 0);
    return 0;
}

int64_t __wrap_gs_os_run(sl_u8 argv, int64_t argc, sl_u8 input, gs_rref out, gs_rref err);
int64_t __wrap_gs_os_run(sl_u8 argv, int64_t argc, sl_u8 input, gs_rref out, gs_rref err) {
    (void)argv; (void)argc; (void)input; (void)out; (void)err;
    corr_host("gs_os_run", NULL, 0, 0);
    return -1;
}

/* How the run ends: an exit, and the failures no handler may take. */
static void corr_fail(const char *name, uint64_t a0, const uint8_t *msg, int64_t len, const char *file, int line) {
    pthread_mutex_lock(&corr_lock);
    corr_rec r;
    corr_begin(&r, 'f');
    corr_str(&r, name);
    corr_num(&r, a0);
    corr_bytes(&r, msg, len);
    corr_str(&r, file);
    corr_num(&r, (uint64_t)(int64_t)line);
    corr_num(&r, (uint64_t)corr_err);
    corr_num(&r, corr_me());
    corr_done(&r);
    corr_pending = 1;
    pthread_mutex_unlock(&corr_lock);
}

void __real_gs_exit(int64_t code);
void __wrap_gs_exit(int64_t code);
void __wrap_gs_exit(int64_t code) {
    pthread_mutex_lock(&corr_lock);
    corr_rec r;
    corr_begin(&r, 'x');
    corr_num(&r, (uint64_t)code);
    corr_num(&r, (uint64_t)corr_err);
    corr_done(&r);
    pthread_mutex_unlock(&corr_lock);
    __real_gs_exit(code);
}

void __real_gs_abort(int err, const char *file, int line);
void __wrap_gs_abort(int err, const char *file, int line);
void __wrap_gs_abort(int err, const char *file, int line) {
    corr_fail("gs_abort", (uint64_t)(int64_t)err, NULL, 0, file, line);
    __real_gs_abort(err, file, line);
}

void __real_gs_checkfail(int k, int64_t a, int64_t b, int64_t c, int err, const char *file, int line);
void __wrap_gs_checkfail(int k, int64_t a, int64_t b, int64_t c, int err, const char *file, int line);
void __wrap_gs_checkfail(int k, int64_t a, int64_t b, int64_t c, int err, const char *file, int line) {
    corr_fail("gs_checkfail", (uint64_t)(int64_t)k, NULL, 0, file, line);
    __real_gs_checkfail(k, a, b, c, err, file, line);
}

void __real_gs_checkfail_msg(int k, int64_t a, int64_t b, int64_t c, const uint8_t *msg, int64_t len,
                             const char *file, int line);
void __wrap_gs_checkfail_msg(int k, int64_t a, int64_t b, int64_t c, const uint8_t *msg, int64_t len,
                             const char *file, int line);
void __wrap_gs_checkfail_msg(int k, int64_t a, int64_t b, int64_t c, const uint8_t *msg, int64_t len,
                             const char *file, int line) {
    corr_fail("gs_checkfail_msg", (uint64_t)(int64_t)k, msg, len, file, line);
    __real_gs_checkfail_msg(k, a, b, c, msg, len, file, line);
}

void __real_gs_contract_fail(const uint8_t *msg, int64_t len, const char *file, int line);
void __wrap_gs_contract_fail(const uint8_t *msg, int64_t len, const char *file, int line);
void __wrap_gs_contract_fail(const uint8_t *msg, int64_t len, const char *file, int line) {
    corr_fail("gs_contract_fail", 0, msg, len, file, line);
    __real_gs_contract_fail(msg, len, file, line);
}

void __real_gs_abort_msg(const uint8_t *msg, int64_t len, const char *file, int line);
void __wrap_gs_abort_msg(const uint8_t *msg, int64_t len, const char *file, int line);
void __wrap_gs_abort_msg(const uint8_t *msg, int64_t len, const char *file, int line) {
    corr_fail("gs_abort_msg", 0, msg, len, file, line);
    __real_gs_abort_msg(msg, len, file, line);
}

void __real_gs_idxfail(int64_t i, int64_t n, const char *file, int line);
void __wrap_gs_idxfail(int64_t i, int64_t n, const char *file, int line);
void __wrap_gs_idxfail(int64_t i, int64_t n, const char *file, int line) {
    corr_fail("gs_idxfail", (uint64_t)i, NULL, 0, file, line);
    __real_gs_idxfail(i, n, file, line);
}

void __real_gs_divfail(const char *file, int line);
void __wrap_gs_divfail(const char *file, int line);
void __wrap_gs_divfail(const char *file, int line) {
    corr_fail("gs_divfail", 0, NULL, 0, file, line);
    __real_gs_divfail(file, line);
}

void __real_gs_divovf(const char *file, int line);
void __wrap_gs_divovf(const char *file, int line);
void __wrap_gs_divovf(const char *file, int line) {
    corr_fail("gs_divovf", 0, NULL, 0, file, line);
    __real_gs_divovf(file, line);
}

void __real_gs_ovf(int64_t a, const char *op, int64_t b, const char *type, const char *file, int line);
void __wrap_gs_ovf(int64_t a, const char *op, int64_t b, const char *type, const char *file, int line);
void __wrap_gs_ovf(int64_t a, const char *op, int64_t b, const char *type, const char *file, int line) {
    corr_fail("gs_ovf", (uint64_t)a, NULL, 0, file, line);
    __real_gs_ovf(a, op, b, type, file, line);
}

void __real_gs_ovf_neg(int64_t a, const char *type, const char *file, int line);
void __wrap_gs_ovf_neg(int64_t a, const char *type, const char *file, int line);
void __wrap_gs_ovf_neg(int64_t a, const char *type, const char *file, int line) {
    corr_fail("gs_ovf_neg", (uint64_t)a, NULL, 0, file, line);
    __real_gs_ovf_neg(a, type, file, line);
}

void __real_gs_asfail_i(const char *why, int64_t v, const char *type, const char *file, int line);
void __wrap_gs_asfail_i(const char *why, int64_t v, const char *type, const char *file, int line);
void __wrap_gs_asfail_i(const char *why, int64_t v, const char *type, const char *file, int line) {
    corr_fail("gs_asfail_i", (uint64_t)v, NULL, 0, file, line);
    __real_gs_asfail_i(why, v, type, file, line);
}

void __real_gs_asfail_u(const char *why, uint64_t v, const char *type, const char *file, int line);
void __wrap_gs_asfail_u(const char *why, uint64_t v, const char *type, const char *file, int line);
void __wrap_gs_asfail_u(const char *why, uint64_t v, const char *type, const char *file, int line) {
    corr_fail("gs_asfail_u", v, NULL, 0, file, line);
    __real_gs_asfail_u(why, v, type, file, line);
}

void __real_gs_asfail_f(const char *why, double d, int f32, const char *type, const char *file, int line);
void __wrap_gs_asfail_f(const char *why, double d, int f32, const char *type, const char *file, int line);
void __wrap_gs_asfail_f(const char *why, double d, int f32, const char *type, const char *file, int line) {
    corr_fail("gs_asfail_f", 0, NULL, 0, file, line);
    __real_gs_asfail_f(why, d, f32, type, file, line);
}

void __real_gs_stack_check_fail(void);
void __wrap_gs_stack_check_fail(void);
void __wrap_gs_stack_check_fail(void) {
    corr_fail("gs_stack_check_fail", 0, NULL, 0, NULL, 0);
    __real_gs_stack_check_fail();
}

void __real_gs_stack_overflow(const void *at);
void __wrap_gs_stack_overflow(const void *at);
void __wrap_gs_stack_overflow(const void *at) {
    corr_fail("gs_stack_overflow", 0, NULL, 0, NULL, 0);
    __real_gs_stack_overflow(at);
}
