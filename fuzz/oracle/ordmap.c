/* Ordered maps of int64 to int64 over FreeBSD's red-black tree (sys/tree.h,
   pinned in ports/oracles.py), the oracle the ordered containers' fuzzers
   compare against. Maps are numbered 0..ORDMAP_N-1 so that Honk passes plain
   integers, and keys and values come back through int64 pointers. */
#include <stdint.h>
#include <stdlib.h>
#include <sys/cdefs.h>

#ifndef __unused
#define __unused __attribute__((unused))
#endif
#define __uintptr_t uintptr_t
#include "sys/tree.h"

#define ORDMAP_N 256

struct node {
    RB_ENTRY(node) link;
    int64_t key, val;
};

static int cmp(struct node *a, struct node *b) { return (a->key > b->key) - (a->key < b->key); }

RB_HEAD(tree, node);
RB_GENERATE_STATIC(tree, node, link, cmp)

static struct tree maps[ORDMAP_N];
static int64_t lens[ORDMAP_N];

static int ok(int64_t id) { return id >= 0 && id < ORDMAP_N; }

int64_t om_reset(int64_t id) {
    struct node *n, *next;
    if (!ok(id)) return 0;
    RB_FOREACH_SAFE(n, tree, &maps[id], next) {
        RB_REMOVE(tree, &maps[id], n);
        free(n);
    }
    lens[id] = 0;
    return 1;
}

int64_t om_insert(int64_t id, int64_t key, int64_t val) {
    struct node *n, *had;
    if (!ok(id) || !(n = malloc(sizeof *n))) return -1;
    n->key = key;
    n->val = val;
    had = RB_INSERT(tree, &maps[id], n);
    if (had) {
        had->val = val;
        free(n);
        return 0;
    }
    lens[id]++;
    return 1;
}

int64_t om_get(int64_t id, int64_t key, int64_t *val) {
    struct node q, *n;
    if (!ok(id)) return 0;
    q.key = key;
    n = RB_FIND(tree, &maps[id], &q);
    if (!n) return 0;
    *val = n->val;
    return 1;
}

int64_t om_remove(int64_t id, int64_t key) {
    struct node q, *n;
    if (!ok(id)) return 0;
    q.key = key;
    n = RB_FIND(tree, &maps[id], &q);
    if (!n) return 0;
    RB_REMOVE(tree, &maps[id], n);
    free(n);
    lens[id]--;
    return 1;
}

/* The least key >= key. */
int64_t om_ceil(int64_t id, int64_t key, int64_t *out) {
    struct node q, *n;
    if (!ok(id)) return 0;
    q.key = key;
    n = RB_NFIND(tree, &maps[id], &q);
    if (!n) return 0;
    *out = n->key;
    return 1;
}

/* The greatest key <= key. */
int64_t om_floor(int64_t id, int64_t key, int64_t *out) {
    struct node q, *n;
    if (!ok(id)) return 0;
    q.key = key;
    n = RB_NFIND(tree, &maps[id], &q);
    if (!n) n = RB_MAX(tree, &maps[id]);
    else if (n->key != key) n = RB_PREV(tree, &maps[id], n);
    if (!n) return 0;
    *out = n->key;
    return 1;
}

int64_t om_len(int64_t id) { return ok(id) ? lens[id] : 0; }

/* Up to cap entries in key order into keys and vals; the count written. */
int64_t om_dump(int64_t id, int64_t *keys, int64_t *vals, int64_t cap) {
    struct node *n;
    int64_t i = 0;
    if (!ok(id)) return 0;
    RB_FOREACH(n, tree, &maps[id]) {
        if (i == cap) break;
        keys[i] = n->key;
        vals[i] = n->val;
        i++;
    }
    return i;
}

int64_t om_clone(int64_t dst, int64_t src) {
    struct node *n;
    if (!ok(dst) || !ok(src) || dst == src) return 0;
    om_reset(dst);
    RB_FOREACH(n, tree, &maps[src]) {
        if (om_insert(dst, n->key, n->val) < 0) return 0;
    }
    return 1;
}
