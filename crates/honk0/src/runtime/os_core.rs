pub const RUNTIME_OS_CORE: &str = r#####"
/* Goose runtime: the OS primitives behind stdlib/os.goose (spec §7.10),
   and std's slice_pool's span tree, as runtime_ext.h declares them, which
   this follows. */

#include <time.h>
#ifndef _WIN32
#include <errno.h>
#include <fcntl.h>
#include <dirent.h>
#include <dlfcn.h>
#include <sys/stat.h>
#ifdef __APPLE__
#include <mach-o/dyld.h>
#endif
#endif

/* Paths are UTF-8 on every platform, and reach the C APIs NUL-terminated in
   a buffer of GS_OS_PATH_MAX characters. A path that would not fit, that
   holds a NUL byte (where C would end it) or, on Windows, that is not UTF-8
   is refused: cut short or read another way, it could name another file. */
#define GS_OS_PATH_MAX 4096

#ifdef _WIN32
/* Windows names files in UTF-16, which its wide APIs take as it is; the
   narrow ones read their bytes in the ANSI code page. */
typedef wchar_t gs_os_char;
#define gs_os_fopen(p, mode) _wfopen(p, L##mode)
/* Vista's; TinyCC's winnls.h predates it. */
#ifndef WC_ERR_INVALID_CHARS
#define WC_ERR_INVALID_CHARS 0x80
#endif
#else
typedef char gs_os_char;
#define gs_os_fopen(p, mode) fopen(p, mode)
#endif

/* Why the last failed os call on this thread failed: the IoError variant,
   numbered as stdlib/os.honk declares them from 1 (NotFound) to 7 (Other),
   and the platform's code (errno, or GetLastError on Windows). */
static GS_TLS int64_t gs_os_err_kind, gs_os_err_code;

static GS_UNUSED uint8_t gs_os_failed(int64_t code) {
    int64_t k = 7;
    switch (code) {
#ifdef _WIN32
    case ERROR_FILE_NOT_FOUND: case ERROR_PATH_NOT_FOUND: case ERROR_INVALID_DRIVE: k = 1; break;
    case ERROR_ACCESS_DENIED: case ERROR_SHARING_VIOLATION: k = 2; break;
    case ERROR_FILE_EXISTS: case ERROR_ALREADY_EXISTS: k = 3; break;
    case ERROR_DIRECTORY: k = 5; break;
    case ERROR_OPERATION_ABORTED: k = 6; break;
#else
    case ENOENT: k = 1; break;
    case EACCES: case EPERM: k = 2; break;
    case EEXIST: k = 3; break;
    case EISDIR: k = 4; break;
    case ENOTDIR: k = 5; break;
    case EINTR: k = 6; break;
#endif
    default: break;
    }
    gs_os_err_kind = k;
    gs_os_err_code = code;
    return 0;
}

#ifdef _WIN32
#define gs_os_fail() gs_os_failed((int64_t)GetLastError())
#define GS_OS_TOO_LONG ERROR_FILENAME_EXCED_RANGE
#define GS_OS_BAD_NAME ERROR_INVALID_NAME
#define GS_OS_NO_NAME ERROR_PATH_NOT_FOUND
#define GS_OS_TAKEN ERROR_FILE_EXISTS
#define GS_OS_NO_MEMORY ERROR_NOT_ENOUGH_MEMORY
#else
#define gs_os_fail() gs_os_failed((int64_t)errno)
#define GS_OS_TOO_LONG ENAMETOOLONG
#define GS_OS_BAD_NAME EINVAL
#define GS_OS_NO_NAME ENOENT
#define GS_OS_TAKEN EEXIST
#define GS_OS_NO_MEMORY ENOMEM
#endif

GS_API int64_t gs_os_error_kind(void) { return gs_os_err_kind; }
GS_API int64_t gs_os_error_code(void) { return gs_os_err_code; }

/* The native form of a path, or of an environment variable's name, in buf
   (GS_OS_PATH_MAX characters): its length, or -1 where it is refused. */
static GS_UNUSED int gs_os_native(sl_u8 s, gs_os_char *buf) {
    if (s.len >= GS_OS_PATH_MAX) return gs_os_failed(GS_OS_TOO_LONG) - 1;
    if (s.len > 0 && memchr(s.data, 0, (size_t)s.len)) return gs_os_failed(GS_OS_BAD_NAME) - 1;
    int n = (int)s.len;
#ifdef _WIN32
    /* A UTF-16 path has no more units than its UTF-8 form has bytes. */
    if (n > 0) {
        n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, (const char *)s.data, n, buf,
                                GS_OS_PATH_MAX - 1);
        if (n == 0) return gs_os_failed(GS_OS_BAD_NAME) - 1;
    }
#else
    gs_memcpy(buf, s.data, (size_t)n);
#endif
    buf[n] = 0;
    return n;
}

#ifdef _WIN32
/* Appends n UTF-16 units as UTF-8; where they are not valid UTF-16, appends
   nothing and returns 0. */
static GS_UNUSED int gs_os_append_wide(gs_rref out, const wchar_t *w, int n) {
    if (n <= 0) return 1;
    int k = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, w, n, NULL, 0, NULL, NULL);
    char *s = k > 0 ? (char *)malloc((size_t)k) : NULL;
    int ok = s && WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, w, n, s, k, NULL, NULL) == k;
    if (ok) gs_bld_append(out, s, k);
    free(s);
    return ok;
}

/* Moves `from` to `to`, replacing `to` if there is one, in one step.
   Another process, such as a virus scanner reading a file just written, can
   hold either open for a moment: while `to` is open anywhere it cannot be
   replaced (ERROR_ACCESS_DENIED), nor `from` moved while it is open without
   delete sharing (ERROR_SHARING_VIOLATION). Those failures are tried again
   for about a second, unless `to` is a directory or read-only, which no
   wait changes. */
static GS_UNUSED int gs_os_replace(const wchar_t *from, const wchar_t *to) {
    for (DWORD wait = 0;; wait = wait ? wait * 2 : 1) {
        if (MoveFileExW(from, to, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)) return 1;
        DWORD e = GetLastError(), a = GetFileAttributesW(to);
        if ((e != ERROR_ACCESS_DENIED && e != ERROR_SHARING_VIOLATION) || wait > 512 ||
            (a != INVALID_FILE_ATTRIBUTES && (a & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_READONLY))))
            return 0;
        Sleep(wait);
    }
}
#else
/* An fsync that reaches the disk: on macOS a plain one stops at the drive's
   cache. */
static GS_UNUSED int gs_os_fsync(int fd) {
    #ifdef F_FULLFSYNC
        if (fcntl(fd, F_FULLFSYNC) == 0) return 1;
    #endif
    return fsync(fd) == 0;
}

/* A rename is on the disk once the directory holding the new name is (what
   MOVEFILE_WRITE_THROUGH waits for on Windows). Best effort: the rename has
   happened either way. */
static GS_UNUSED void gs_os_sync_dir(const char *path) {
    char dir[GS_OS_PATH_MAX];
    const char *slash = strrchr(path, '/');
    size_t n = slash ? (size_t)(slash - path) : 0;
    if (slash && n == 0) n = 1;
    if (n) memcpy(dir, path, n);
    else dir[n++] = '.';
    dir[n] = 0;
    int fd = open(dir, O_RDONLY);
    if (fd < 0) return;
    gs_os_fsync(fd);
    close(fd);
}
#endif

/* What a native path names: 0 nothing that can be reached, 1 something
   other than a directory, 2 a directory. */
static GS_UNUSED int gs_os_kind(const gs_os_char *p) {
#ifdef _WIN32
    DWORD a = GetFileAttributesW(p);
    if (a == INVALID_FILE_ATTRIBUTES) return 0;
    return (a & FILE_ATTRIBUTE_DIRECTORY) ? 2 : 1;
#else
    struct stat st;
    if (stat(p, &st) != 0) return 0;
    return S_ISDIR(st.st_mode) ? 2 : 1;
#endif
}

/* Appends the whole file; on a failure, nothing. */
GS_API uint8_t gs_os_read_file(sl_u8 path, gs_rref out) {
    gs_os_char p[GS_OS_PATH_MAX];
    if (gs_os_native(path, p) < 0) return 0;
    FILE *f = gs_os_fopen(p, "rb");
    if (!f) return gs_os_fail();
    int64_t len = out.hdr->len;
    uint8_t *top = out.stk->top;
    uint8_t buf[65536];
    for (;;) {
        size_t n = fread(buf, 1, sizeof buf, f);
        if (n == 0) break;
        gs_bld_append(out, buf, (int64_t)n);
    }
    int bad = ferror(f);
    if (bad) gs_os_fail();
    fclose(f);
    if (bad) {
        out.hdr->len = len;
        out.stk->top = top;
        return 0;
    }
    return 1;
}

/* write_file and append_file. */
static GS_UNUSED uint8_t gs_os_put_file(sl_u8 path, sl_u8 data, int append) {
    gs_os_char p[GS_OS_PATH_MAX];
    if (gs_os_native(path, p) < 0) return 0;
    FILE *f = append ? gs_os_fopen(p, "ab") : gs_os_fopen(p, "wb");
    if (!f) return gs_os_fail();
    size_t n = (size_t)(data.len < 0 ? 0 : data.len);
    int ok = fwrite(data.data, 1, n, f) == n;
    if (!ok) gs_os_fail();
    if (fclose(f) != 0 && ok) ok = gs_os_fail();
    return ok ? 1 : 0;
}

GS_API uint8_t gs_os_write_file(sl_u8 path, sl_u8 data) { return gs_os_put_file(path, data, 0); }

GS_API uint8_t gs_os_append_file(sl_u8 path, sl_u8 data) { return gs_os_put_file(path, data, 1); }

GS_API uint8_t gs_os_file_exists(sl_u8 path) {
    gs_os_char p[GS_OS_PATH_MAX];
    return gs_os_native(path, p) >= 0 && gs_os_kind(p) == 1;
}

GS_API uint8_t gs_os_remove_file(sl_u8 path) {
    gs_os_char p[GS_OS_PATH_MAX];
    if (gs_os_native(path, p) < 0) return 0;
#ifdef _WIN32
    if (DeleteFileW(p)) return 1;
#else
    /* Not remove, which takes an empty directory as well. */
    if (unlink(p) == 0) return 1;
#endif
    return gs_os_fail();
}

/* Replaces `to` if it exists, in one step: `to` names the old file or the
   moved one, never neither. */
GS_API uint8_t gs_os_rename_file(sl_u8 from, sl_u8 to) {
    gs_os_char f[GS_OS_PATH_MAX], t[GS_OS_PATH_MAX];
    if (gs_os_native(from, f) < 0 || gs_os_native(to, t) < 0) return 0;
#ifdef _WIN32
    return gs_os_replace(f, t) ? 1 : gs_os_fail();
#else
    if (rename(f, t) != 0) return gs_os_fail();
    gs_os_sync_dir(t);
    return 1;
#endif
}

/* Writes data to a new file beside path, flushes it to the disk and renames
   it over path, so that path holds either its old contents or all of the
   new ones whatever happens meanwhile; on a failure the new file is removed.
   Its name is path's with a random tag and ".tmp" added, created only if
   nothing has that name already: one that does belongs to someone else, and
   another tag is drawn. */
GS_API uint8_t gs_os_write_file_atomic(sl_u8 path, sl_u8 data) {
    gs_os_char p[GS_OS_PATH_MAX], t[GS_OS_PATH_MAX + 21];
    int n = gs_os_native(path, p);
    if (n == 0) return gs_os_failed(GS_OS_NO_NAME);
    if (n < 0) return 0;
    const uint8_t *d = data.data;
    int64_t left = data.len;
    for (int tries = 0; tries < 8; tries++) {
        uint64_t tag = gs_os_random_u64();
        int k = n;
        memcpy(t, p, (size_t)n * sizeof *t);
        t[k++] = '.';
        for (int s = 60; s >= 0; s -= 4) t[k++] = "0123456789abcdef"[(tag >> s) & 15];
        t[k++] = '.';
        t[k++] = 't';
        t[k++] = 'm';
        t[k++] = 'p';
        t[k] = 0;
        int ok = 1;
#ifdef _WIN32
        HANDLE h = CreateFileW(t, GENERIC_WRITE, 0, NULL, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, NULL);
        if (h == INVALID_HANDLE_VALUE) {
            if (GetLastError() == ERROR_FILE_EXISTS) continue;
            return gs_os_fail();
        }
        while (ok && left > 0) {
            DWORD chunk = left > (1 << 30) ? (DWORD)1 << 30 : (DWORD)left, wrote = 0;
            ok = WriteFile(h, d, chunk, &wrote, NULL) && wrote == chunk;
            d += chunk;
            left -= chunk;
        }
        ok = ok && FlushFileBuffers(h);
        if (!ok) gs_os_fail();
        if (!CloseHandle(h) && ok) ok = gs_os_fail();
        if (ok && !gs_os_replace(t, p)) ok = gs_os_fail();
        if (!ok) DeleteFileW(t);
#else
        int fd = open(t, O_WRONLY | O_CREAT | O_EXCL, 0666);
        if (fd < 0) {
            if (errno == EEXIST) continue;
            return gs_os_fail();
        }
        /* The permissions of the file it replaces, which write_file leaves
           as they are, rather than the umask's. */
        struct stat st;
        if (stat(p, &st) == 0) ok = fchmod(fd, st.st_mode & 0777) == 0;
        while (ok && left > 0) {
            ssize_t w = write(fd, d, left > (1 << 30) ? (size_t)1 << 30 : (size_t)left);
            if (w < 0 && errno == EINTR) continue;
            ok = w > 0;
            if (ok) {
                d += w;
                left -= w;
            }
        }
        ok = ok && gs_os_fsync(fd);
        if (!ok) gs_os_fail();
        if (close(fd) != 0 && ok) ok = gs_os_fail();
        if (ok && rename(t, p) != 0) ok = gs_os_fail();
        if (ok) gs_os_sync_dir(p);
        else unlink(t);
#endif
        return ok ? 1 : 0;
    }
    return gs_os_failed(GS_OS_TAKEN);
}

/* True where path is a directory afterwards, one that was there already
   included. */
GS_API uint8_t gs_os_make_dir(sl_u8 path) {
    gs_os_char p[GS_OS_PATH_MAX];
    if (gs_os_native(path, p) < 0) return 0;
#ifdef _WIN32
    if (CreateDirectoryW(p, NULL)) return 1;
#else
    if (mkdir(p, 0777) == 0) return 1;
#endif
    gs_os_fail();
    return gs_os_kind(p) == 2;
}

GS_API uint8_t gs_os_is_dir(sl_u8 path) {
    gs_os_char p[GS_OS_PATH_MAX];
    return gs_os_native(path, p) >= 0 && gs_os_kind(p) == 2;
}

/* An empty directory. */
GS_API uint8_t gs_os_remove_dir(sl_u8 path) {
    gs_os_char p[GS_OS_PATH_MAX];
    if (gs_os_native(path, p) < 0) return 0;
#ifdef _WIN32
    if (RemoveDirectoryW(p)) return 1;
#else
    if (rmdir(p) == 0) return 1;
#endif
    return gs_os_fail();
}

/* The names a listing collects before sorting them: NUL-terminated, one
   after another. */
typedef struct {
    char *text;
    size_t len, cap, count;
} gs_os_names;

/* A name with a newline in it cannot be a line of the listing, and is left
   out. */
static GS_UNUSED int gs_os_names_add(gs_os_names *ns, const char *name, size_t n) {
    if (memchr(name, '\n', n)) return 1;
    if (ns->len + n + 1 > ns->cap) {
        size_t cap = ns->cap ? ns->cap * 2 : 4096;
        while (cap < ns->len + n + 1) cap *= 2;
        char *text = (char *)realloc(ns->text, cap);
        if (!text) return 0;
        ns->text = text;
        ns->cap = cap;
    }
    memcpy(ns->text + ns->len, name, n);
    ns->text[ns->len + n] = 0;
    ns->len += n + 1;
    ns->count++;
    return 1;
}

static GS_UNUSED int gs_os_name_order(const void *a, const void *b) {
    return strcmp(*(const char *const *)a, *(const char *const *)b);
}

/* Appends the names in bytewise order, each followed by a newline. */
static GS_UNUSED int gs_os_names_put(gs_os_names *ns, gs_rref out) {
    if (!ns->count) return 1;
    const char **v = (const char **)malloc(ns->count * sizeof *v);
    if (!v) return 0;
    size_t i = 0;
    for (size_t at = 0; at < ns->len; at += strlen(ns->text + at) + 1) v[i++] = ns->text + at;
    qsort(v, ns->count, sizeof *v, gs_os_name_order);
    for (i = 0; i < ns->count; i++) {
        gs_bld_append(out, v[i], (int64_t)strlen(v[i]));
        gs_bld_append(out, "\n", 1);
    }
    free(v);
    return 1;
}

/* Appends the name of every entry of a directory but "." and "..", sorted
   so that a listing does not depend on the file system; on a failure
   appends nothing. */
GS_API uint8_t gs_os_list_dir(sl_u8 path, gs_rref out) {
    gs_os_char p[GS_OS_PATH_MAX + 2];
    int n = gs_os_native(path, p);
    if (n == 0) return gs_os_failed(GS_OS_NO_NAME);
    if (n < 0) return 0;
    gs_os_names ns = { 0 };
    int ok = 1;
#ifdef _WIN32
    /* FindFirstFileW takes a pattern, which "*" after the directory makes
       every entry. */
    int dirlen = n;
    if (p[n - 1] != '/' && p[n - 1] != '\\' && p[n - 1] != ':') p[n++] = '\\';
    p[n++] = '*';
    p[n] = 0;
    WIN32_FIND_DATAW e;
    HANDLE h = FindFirstFileW(p, &e);
    if (h == INVALID_HANDLE_VALUE) {
        /* No entry at all, not even "." and "..": the empty root of a drive. */
        int empty = GetLastError() == ERROR_FILE_NOT_FOUND;
        gs_os_fail();
        p[dirlen] = 0;
        return empty && gs_os_kind(p) == 2;
    }
    do {
        const wchar_t *w = e.cFileName;
        if (w[0] == '.' && (!w[1] || (w[1] == '.' && !w[2]))) continue;
        /* A name that is not valid UTF-16 has no UTF-8 spelling, and is left
           out. */
        char name[1024];
        int k = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, w, -1, name, sizeof name,
                                    NULL, NULL);
        if (k > 1 && !gs_os_names_add(&ns, name, (size_t)k - 1)) ok = gs_os_failed(GS_OS_NO_MEMORY);
    } while (ok && FindNextFileW(h, &e));
    if (ok && GetLastError() != ERROR_NO_MORE_FILES) ok = gs_os_fail();
    FindClose(h);
#else
    DIR *d = opendir(p);
    if (!d) return gs_os_fail();
    for (;;) {
        errno = 0;
        struct dirent *e = readdir(d);
        if (!e) {
            ok = errno == 0 || gs_os_fail();
            break;
        }
        const char *w = e->d_name;
        if (w[0] == '.' && (!w[1] || (w[1] == '.' && !w[2]))) continue;
        if (!gs_os_names_add(&ns, w, strlen(w))) {
            ok = gs_os_fail();
            break;
        }
    }
    closedir(d);
#endif
    if (ok && !gs_os_names_put(&ns, out)) ok = gs_os_failed(GS_OS_NO_MEMORY);
    free(ns.text);
    return ok ? 1 : 0;
}

#ifdef _WIN32
/* A FILETIME, 100 ns ticks since 1601, as ns since 1970. */
static GS_UNUSED int64_t gs_os_filetime_ns(FILETIME t) {
    return ((int64_t)(((uint64_t)t.dwHighDateTime << 32) | t.dwLowDateTime) - 116444736000000000LL) * 100;
}
#endif

/* What path names: its kind (1 a file, 2 a directory, 3 a symbolic link, 4
   anything else), size in bytes, last modification in ns since the epoch,
   and permission bits. With follow, a link's target is described; on
   Windows the permission bits only say whether it is read-only. */
GS_API uint8_t gs_os_stat(sl_u8 path, uint8_t follow, int64_t *kind, int64_t *size, int64_t *mtime,
                          int64_t *mode) {
    gs_os_char p[GS_OS_PATH_MAX];
    if (gs_os_native(path, p) < 0) return 0;
#ifdef _WIN32
    DWORD attr;
    uint64_t bytes;
    FILETIME when;
    if (follow) {
        HANDLE h = CreateFileW(p, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL,
                               OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
        BY_HANDLE_FILE_INFORMATION fi;
        if (h == INVALID_HANDLE_VALUE) return gs_os_fail();
        int got = GetFileInformationByHandle(h, &fi);
        if (!got) gs_os_fail();
        CloseHandle(h);
        if (!got) return 0;
        attr = fi.dwFileAttributes;
        bytes = ((uint64_t)fi.nFileSizeHigh << 32) | fi.nFileSizeLow;
        when = fi.ftLastWriteTime;
    } else {
        WIN32_FILE_ATTRIBUTE_DATA fa;
        if (!GetFileAttributesExW(p, GetFileExInfoStandard, &fa)) return gs_os_fail();
        attr = fa.dwFileAttributes;
        bytes = ((uint64_t)fa.nFileSizeHigh << 32) | fa.nFileSizeLow;
        when = fa.ftLastWriteTime;
    }
    int dir = (attr & FILE_ATTRIBUTE_DIRECTORY) != 0;
    *kind = !follow && (attr & FILE_ATTRIBUTE_REPARSE_POINT) ? 3 : dir ? 2 : 1;
    *size = dir ? 0 : (int64_t)bytes;
    *mtime = gs_os_filetime_ns(when);
    *mode = (attr & FILE_ATTRIBUTE_READONLY ? 0444 : 0666) | (dir ? 0111 : 0);
#else
    struct stat st;
    if ((follow ? stat(p, &st) : lstat(p, &st)) != 0) return gs_os_fail();
    *kind = S_ISREG(st.st_mode) ? 1 : S_ISDIR(st.st_mode) ? 2 : S_ISLNK(st.st_mode) ? 3 : 4;
    *size = (int64_t)st.st_size;
#ifdef __APPLE__
    *mtime = (int64_t)st.st_mtimespec.tv_sec * 1000000000 + st.st_mtimespec.tv_nsec;
#else
    *mtime = (int64_t)st.st_mtim.tv_sec * 1000000000 + st.st_mtim.tv_nsec;
#endif
    *mode = (int64_t)(st.st_mode & 07777);
#endif
    return 1;
}

/* The working directory's absolute path. */
GS_API uint8_t gs_os_current_dir(gs_rref out) {
#ifdef _WIN32
    wchar_t buf[GS_OS_PATH_MAX];
    DWORD n = GetCurrentDirectoryW(GS_OS_PATH_MAX, buf);
    if (n == 0) return gs_os_fail();
    if (n >= GS_OS_PATH_MAX) return gs_os_failed(GS_OS_TOO_LONG);
    return gs_os_append_wide(out, buf, (int)n) ? 1 : gs_os_failed(GS_OS_BAD_NAME);
#else
    char buf[GS_OS_PATH_MAX];
    if (!getcwd(buf, sizeof buf)) return gs_os_fail();
    gs_bld_append(out, buf, (int64_t)strlen(buf));
    return 1;
#endif
}

GS_API void gs_os_write_stdout(sl_u8 s) {
    if (s.len > 0) fwrite(s.data, 1, (size_t)s.len, stdout);
}

GS_API void gs_os_write_stderr(sl_u8 s) {
    if (s.len > 0) fwrite(s.data, 1, (size_t)s.len, stderr);
}

GS_API void gs_os_flush_stdout(void) { fflush(stdout); }

/* fgetc takes the stream's lock for every byte; read_line takes it once
   per line and reads the bytes without it. */
#ifdef _WIN32
#define gs_os_lock_stdin() _lock_file(stdin)
#define gs_os_unlock_stdin() _unlock_file(stdin)
#define gs_os_getc_stdin() _getc_nolock(stdin)
#else
#define gs_os_lock_stdin() flockfile(stdin)
#define gs_os_unlock_stdin() funlockfile(stdin)
#define gs_os_getc_stdin() getc_unlocked(stdin)
#endif

/* One line of stdin, without its newline or a carriage return before it;
   false at end of input. */
GS_API uint8_t gs_os_read_line(gs_rref out) {
    gs_os_lock_stdin();
    int c = gs_os_getc_stdin();
    if (c == EOF) { gs_os_unlock_stdin(); return 0; }
    int64_t start = out.hdr->len;
    while (c != EOF && c != '\n') {
        uint8_t b = (uint8_t)c;
        gs_bld_append(out, &b, 1);
        c = gs_os_getc_stdin();
    }
    gs_os_unlock_stdin();
    if (c == '\n' && out.hdr->len > start && out.hdr->base[out.hdr->len - 1] == '\r') {
        out.hdr->len--;
        out.stk->top--;
    }
    return 1;
}

/* All of stdin. */
GS_API void gs_os_read_stdin(gs_rref out) {
    uint8_t buf[65536];
    for (;;) {
        size_t n = fread(buf, 1, sizeof buf, stdin);
        if (n == 0) break;
        gs_bld_append(out, buf, (int64_t)n);
    }
}

/* Up to max bytes of stdin; false when none were left. */
GS_API uint8_t gs_os_read_stdin_max(gs_rref out, int64_t max) {
    uint8_t buf[65536];
    int64_t got = 0;
    while (got < max) {
        size_t want = max - got < (int64_t)sizeof buf ? (size_t)(max - got) : sizeof buf;
        size_t n = fread(buf, 1, want, stdin);
        if (n == 0) break;
        gs_bld_append(out, buf, (int64_t)n);
        got += (int64_t)n;
    }
    return got > 0;
}

GS_API int64_t gs_os_arg_count(void) { return gs_argc; }

/* The application's resource directory (resource_dir(), below) in native
   form with its final separator, NUL-terminated in buf (GS_OS_PATH_MAX
   characters): its length, or 0 where it is not known. JIT supplies its
   entry source directory; AOT discovers the running executable. */
static GS_UNUSED int gs_os_resource_native(gs_os_char *buf) {
#ifdef GS_JIT_RESOURCE_DIR
    sl_u8 dir = { (uint8_t *)GS_JIT_RESOURCE_DIR, (int64_t)strlen(GS_JIT_RESOURCE_DIR) };
    int n = gs_os_native(dir, buf);
    return n < 0 ? 0 : n;
#elif defined(_WIN32)
    DWORD n = GetModuleFileNameW(NULL, buf, GS_OS_PATH_MAX);
    if (!n || n >= GS_OS_PATH_MAX) return 0;
    while (n && buf[n - 1] != L'\\' && buf[n - 1] != L'/') --n;
    buf[n] = 0;
    return (int)n;
#else
    char *path = buf;
    size_t n;
    #ifdef __APPLE__
        uint32_t capacity = GS_OS_PATH_MAX;
        if (_NSGetExecutablePath(path, &capacity) != 0) return 0;
        /* Resolve the loader's possible relative path and symlinks. */
        char *resolved = realpath(path, NULL);
        if (!resolved) return 0;
        n = strlen(resolved);
        if (n >= (size_t)GS_OS_PATH_MAX) { free(resolved); return 0; }
        memcpy(path, resolved, n + 1);
        free(resolved);
    #elif defined(__linux__)
        ssize_t count = readlink("/proc/self/exe", path, (size_t)GS_OS_PATH_MAX);
        if (count <= 0 || (size_t)count >= (size_t)GS_OS_PATH_MAX) return 0;
        n = (size_t)count;
    #else
        return 0;
    #endif
    while (n && path[n - 1] != '/') --n;
    if (!n) return 0;
    #ifdef __APPLE__
        const char suffix[] = ".app/Contents/MacOS/";
        size_t suffixlen = sizeof suffix - 1;
        if (n >= suffixlen && !memcmp(path + n - suffixlen, suffix, suffixlen)) {
            n -= sizeof "MacOS/" - 1;
            if (n + sizeof "Resources/" - 1 >= (size_t)GS_OS_PATH_MAX) return 0;
            memcpy(path + n, "Resources/", sizeof "Resources/" - 1);
            n += sizeof "Resources/" - 1;
        }
    #endif
    path[n] = 0;
    return (int)n;
#endif
}

/* Application resources, independent of cwd and argv[0]. Append only on
   success, including a final path separator. */
GS_API uint8_t gs_os_resource_dir(gs_rref out) {
    gs_os_char path[GS_OS_PATH_MAX];
    int n = gs_os_resource_native(path);
    if (!n) return 0;
#ifdef _WIN32
    return gs_os_append_wide(out, path, n);
#else
    gs_bld_append(out, path, (int64_t)n);
    return 1;
#endif
}

/* ---- Dynamic externs: the libraries the program's extern blocks name ---- */

/* The spelling this platform opens for a library, UTF-8 in buf (GS_OS_PATH_MAX
   bytes), from the block's name. A last
   component without a dot takes the platform's library form (SDL2 is
   SDL2.dll, libSDL2.dylib, libSDL2.so); a spelling with a separator, unless
   absolute, is under the resource directory; a bare one goes to the loader's
   search as it is. 0 where it does not fit or the resource directory is not
   known. */
static GS_UNUSED int gs_dl_spelling(const gs_dllib *lib, char *buf) {
    const char *s = lib->name;
#ifdef _WIN32
    if (!strcmp(s, "libc.so.6")) s = "msvcrt.dll";
    const char *prefix = "", *suffix = ".dll";
#elif defined(__APPLE__)
    if (!strcmp(s, "libc.so.6")) s = "libSystem.B.dylib";
    const char *prefix = "lib", *suffix = ".dylib";
#else
    const char *prefix = "lib", *suffix = ".so";
#endif
    size_t len = strlen(s), dir = 0;
    for (size_t i = 0; i < len; i++) {
        int sep = s[i] == '/';
#ifdef _WIN32
        sep = sep || s[i] == '\\';
#endif
        if (sep) dir = i + 1;
    }
    const char *leaf = s + dir;
    int bare = !strchr(leaf, '.');
    int absolute = s[0] == '/';
#ifdef _WIN32
    int drive = (s[0] >= 'a' && s[0] <= 'z') || (s[0] >= 'A' && s[0] <= 'Z');
    absolute = absolute || s[0] == '\\' || (len >= 2 && drive && s[1] == ':');
#endif
    char root[GS_OS_PATH_MAX];
    root[0] = 0;
    if (dir && !absolute) {
        gs_os_char native[GS_OS_PATH_MAX];
        int n = gs_os_resource_native(native);
        if (!n) return 0;
#ifdef _WIN32
        n = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, native, n, root, GS_OS_PATH_MAX - 1,
                                NULL, NULL);
        if (n <= 0) return 0;
        root[n] = 0;
#else
        memcpy(root, native, (size_t)n + 1);
#endif
    }"#####;
