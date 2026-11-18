/* musl's calendar-time functions behind a batch protocol, for ports/time's
 * fuzzer and bench. ports/oracles.py builds it statically against musl.
 *
 * stdin is a sequence of requests; each gets one reply on stdout, in order.
 * Integers are little-endian; a str is a u32 length and that many bytes; a
 * tm is nine i32 (sec min hour mday mon year wday yday isdst) and an i64
 * gmtoff, and a reply's tm adds its tm_zone as a str. ok is a u8 (0 when
 * the call failed, with EOVERFLOW: then the reply's other fields are junk).
 *
 *   'V'                         -> str HONK_MUSL_VERSION
 *   'Z' str tz                  -> str tzname[0], str tzname[1]
 *                                  (setenv("TZ", tz) and tzset)
 *   'g' i64 t                   -> ok, tm            gmtime_r
 *   'G' tm                      -> ok, i64 t, tm     timegm
 *   'l' i64 t                   -> ok, tm            localtime_r
 *   'm' tm                      -> ok, i64 t, tm     mktime
 *   'f' u32 max, str fmt, tm, zone
 *                               -> u64 ret, str the first ret bytes  strftime
 *   'B' u8 fn, u32 n, n inputs  -> i64 ns, i64 sum   bench: fn 0 gmtime_r,
 *       2 localtime_r (inputs i64 t); 1 timegm, 3 mktime, 4 strftime "%c"
 *       (inputs tm)
 *
 * strftime's zone picks tm_zone, since musl's %Z prints only pointers it
 * owns: u8 0 NULL, 1 gmtime's "UTC", 2 tzname[0], 3 tzname[1], 4 i64 t,
 * u32 k: localtime_r(t)'s tm_zone + k, 5 str: a copy of other text. */

#define _DEFAULT_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static unsigned char *in;
static size_t in_len, in_pos;

static void need(size_t n)
{
	if (in_len - in_pos < n) {
		fprintf(stderr, "musl_time: truncated request\n");
		exit(2);
	}
}

static uint64_t get(int bytes)
{
	uint64_t v = 0;
	need(bytes);
	for (int i = 0; i < bytes; i++) v |= (uint64_t)in[in_pos + i] << 8 * i;
	in_pos += bytes;
	return v;
}

/* A request's str, copied out with a NUL. */
static char *get_str(void)
{
	size_t n = get(4);
	need(n);
	char *s = malloc(n + 1);
	if (!s) exit(3);
	memcpy(s, in + in_pos, n);
	s[n] = 0;
	in_pos += n;
	return s;
}

static void get_tm(struct tm *tm)
{
	memset(tm, 0, sizeof *tm);
	tm->tm_sec = (int32_t)get(4);
	tm->tm_min = (int32_t)get(4);
	tm->tm_hour = (int32_t)get(4);
	tm->tm_mday = (int32_t)get(4);
	tm->tm_mon = (int32_t)get(4);
	tm->tm_year = (int32_t)get(4);
	tm->tm_wday = (int32_t)get(4);
	tm->tm_yday = (int32_t)get(4);
	tm->tm_isdst = (int32_t)get(4);
	tm->tm_gmtoff = (int64_t)get(8);
}

static void put(uint64_t v, int bytes)
{
	for (int i = 0; i < bytes; i++) putchar((int)(v >> 8 * i & 255));
}

static void put_str(const char *s, size_t n)
{
	put(n, 4);
	fwrite(s, 1, n, stdout);
}

static void put_tm(const struct tm *tm)
{
	put((uint32_t)tm->tm_sec, 4);
	put((uint32_t)tm->tm_min, 4);
	put((uint32_t)tm->tm_hour, 4);
	put((uint32_t)tm->tm_mday, 4);
	put((uint32_t)tm->tm_mon, 4);
	put((uint32_t)tm->tm_year, 4);
	put((uint32_t)tm->tm_wday, 4);
	put((uint32_t)tm->tm_yday, 4);
	put((uint32_t)tm->tm_isdst, 4);
	put((uint64_t)tm->tm_gmtoff, 8);
	put_str(tm->tm_zone ? tm->tm_zone : "", tm->tm_zone ? strlen(tm->tm_zone) : 0);
}

static int64_t now_ns(void)
{
	struct timespec ts;
	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (int64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
}

static void bench(void)
{
	int fn = (int)get(1);
	size_t n = get(4);
	int64_t *ts = malloc((n ? n : 1) * sizeof *ts);
	struct tm *tms = malloc((n ? n : 1) * sizeof *tms);
	char buf[256];
	if (!ts || !tms) exit(3);
	for (size_t i = 0; i < n; i++) {
		if (fn == 0 || fn == 2) ts[i] = (int64_t)get(8);
		else get_tm(&tms[i]);
	}
	int64_t sum = 0, t0 = now_ns();
	for (size_t i = 0; i < n; i++) {
		struct tm tm, c = tms[i];
		time_t t = ts[i];
		switch (fn) {
		case 0: gmtime_r(&t, &tm); sum += tm.tm_mday; break;
		case 1: sum += timegm(&c); break;
		case 2: localtime_r(&t, &tm); sum += tm.tm_hour; break;
		case 3: sum += mktime(&c); break;
		default: sum += strftime(buf, sizeof buf, "%c", &c); break;
		}
	}
	put(now_ns() - t0, 8);
	put(sum, 8);
	free(ts);
	free(tms);
}

int main(void)
{
	size_t cap = 1 << 16;
	in = malloc(cap);
	for (size_t got; in && (got = fread(in + in_len, 1, cap - in_len, stdin)) > 0;) {
		in_len += got;
		if (in_len == cap) in = realloc(in, cap *= 2);
	}
	if (!in) exit(3);
	static char obuf[1 << 16];
	setvbuf(stdout, obuf, _IOFBF, sizeof obuf);

	while (in_pos < in_len) {
		int op = in[in_pos++];
		struct tm tm;
		time_t t;
		char *s;
		switch (op) {
		case 'V':
			put_str(HONK_MUSL_VERSION, strlen(HONK_MUSL_VERSION));
			break;
		case 'Z':
			s = get_str();
			setenv("TZ", s, 1);
			tzset();
			free(s);
			put_str(tzname[0], strlen(tzname[0]));
			put_str(tzname[1], strlen(tzname[1]));
			break;
		case 'g':
		case 'l':
			t = (int64_t)get(8);
			memset(&tm, 0, sizeof tm);
			put((op == 'g' ? gmtime_r(&t, &tm) : localtime_r(&t, &tm)) != 0, 1);
			put_tm(&tm);
			break;
		case 'G':
		case 'm':
			get_tm(&tm);
			errno = 0;
			t = op == 'G' ? timegm(&tm) : mktime(&tm);
			put(errno != EOVERFLOW, 1);
			put((uint64_t)t, 8);
			put_tm(&tm);
			break;
		case 'f': {
			size_t max = get(4);
			char *fmt = get_str(), *out = malloc(max ? max : 1), *other = 0;
			struct tm z;
			time_t zt = 0;
			get_tm(&tm);
			switch (get(1)) {
			case 0: tm.tm_zone = 0; break;
			case 1: gmtime_r(&zt, &z); tm.tm_zone = z.tm_zone; break;
			case 2: tm.tm_zone = tzname[0]; break;
			case 3: tm.tm_zone = tzname[1]; break;
			case 4:
				zt = (int64_t)get(8);
				localtime_r(&zt, &z);
				tm.tm_zone = z.tm_zone + get(4);
				break;
			default: tm.tm_zone = other = get_str(); break;
			}
			if (!out) exit(3);
			size_t n = strftime(out, max, fmt, &tm);
			put(n, 8);
			put_str(out, n);
			free(fmt);
			free(out);
			free(other);
			break;
		}
		case 'B':
			bench();
			break;
		default:
			fprintf(stderr, "musl_time: unknown request %d\n", op);
			return 2;
		}
	}
	return fflush(stdout) != 0;
}
