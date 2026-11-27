Declared exclusive lends cover owned array components and targets of exclusive holder fields, independently of actual callee shrink summaries. Ordinary reference fields confer no such authority. Deep traversal is cycle checked rather than depth limited.

Run with an already built compiler: python3 honkc/tc/testdata/exclusive_lends/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

Four negatives isolate retained views across direct/deep holder lends and owned/generic sibling components. Positives check last use, disjoint roots, component-only lends, ordinary reference fields, and read-only calls followed by an empty-holder reset. These are internal fixtures; protected acceptance inputs are unchanged.

Additional holder-state regressions cover repeated emptyings, copies across a rebuilding callee, a generic tree wrapper with initially empty views, and live/non-live ordinary references in the exclusively lent holder.

Captured forwarding has initial-empty, reset, and live-ref cases. A recursive tree and conditional argument case check summary replay and uncertainty diagnostics. An ordinary-wrapper case checks the separate forwarding-right restriction.


Fixture correction after v11: an ordinary State& lends at most append, so forwarding its pool field exclusively is invalid by the §9.6 right ceiling. The former ordinary-wrapper live/reset/initial trio has been replaced with one explicit rights-negative; its two supposed positives were invalid inputs, not valid behavior to restore. Captured forwarding retains the live/reset/initial summary-propagation matrix. No protected acceptance expectations changed.

The proposed inner_array_* adversarial trio was removed after v11 confirmed all three inputs fail type validation: arrays may not contain resizable elements (§3.3; tc_types_validate.honk), so they cannot exercise a later exclusive-lend conflict. No rejection oracle was relaxed. External source/status evidence is /srv/ci/honk-native-goose/honk/sync-20261126-v11-inner-shape.json.

Constructor history regressions distinguish typed exclusive array authority from ordinary interior references in the same literal. The live interior case must reject; last use remains valid. Empty holders transferred from or returned by a constructor exercise replay of typed field stores. Tagged aggregate duplicates are omitted only from declared-lend queries with surviving typed coverage of the same container/root/exactness; unknown and byte-view histories remain conservative.

Opaque constructor fields returned through a separate by-value holder helper have live-interior and last-use counterparts. These exercise untyped/class-read field history sharing the authority root; that field history must survive omission of the tagged whole-literal duplicate.

The valid mixed constructors build an Authority first, derive the interior field through that authority, then move Authority into the later field. They never name the frozen original pool after lending it. The transfer fixture uses an explicit State value destination; implicit inference would alias its nonfixed source and provide only append right. Excl-field holders are linear and cannot be duplicated with copy(). Returned-holder snapshots have post-return mutation/reset, separate conditional returns and opaque returned-interior regressions. A captured store-before-lend negative guards against deferring away writes performed by the callee itself.

Captured mutation guards include a nested callee storing a reference and an actual shrink before the signature lend. Incoming emptying facts are used early only when both effect summaries and the existing checked initializer-reorder proof establish a completed body is free of mutation; otherwise ordinary invalidation applies. Stores created inside the captured function are checked concretely from its event-start boundary.

Full-suite integration regressions cover an exclusive and append array field with the same pointee type (plus a rebound alias negative), a holder built from disjoint typed parameters, and mutually exclusive dispatched cases emptying their holder before rebuilding it. The dispatched live-holder negative ensures argument lends are still checked before any callee emptying.

Typed target recovery also retains both exclusive fields when their checked
reference types are equal: a view into the second target rejects; emptying
that view holder before the lend remains valid. Opaque histories keep the
existing conservative flattened readback.

Same-root returned-holder slots also retain their distinct exclusive and
append rights through snapshot/store deduplication; global type_eq itself
continues to compare the ordinary language type shape. These cases must
reach the intended lend judgment rather than an unrelated rights error.

The two-authority reset positive overwrites refs with [] (the explicit
reference-slot emptying proof in §5.1). Its first draft used clear(), which
shrinks the array but establishes no overwrite cutoff in the current rules.
V15 traces showed kills=0 and the retained typed interior-view events; the
fixture was corrected without changing an oracle or compiler semantics.
