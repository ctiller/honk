# `honkc` Architecture, ECS Refactoring, and Optimization Direction

This document records the current architecture of `honkc`, key findings from profiling self-verification (`honkc check honkc/main.honk`), the ECS (Entity-Component-System) refactoring direction, and the continuation guide for reaching `< 3.00s` self-verification.

---

## 1. Compiler Pipeline & Verification Architecture

`honkc` compiles and verifies Honk programs through a sequential pipeline over the core IR (`honkc/core/` and `honkc/demand/`):

1. **Front End (`honkc/syntax/`, `honkc/driver/load.honk`, `honkc/resolve/`)**:
   - Lexing, frontmatter parsing, AST construction, module resolution, and import binding.
2. **Proof Erasure & Demand Extraction (`honkc/erase/`)**:
   - Separates ghost/specification constructs (`demand`, `requires`, `ensures`, `invariant`, `assert`, `lemma`, `proof`) from runtime code while preserving `ProofObligation` records and demand contracts for the proof engine.
3. **Capability & Effect Lowering (`honkc/le/`)**:
   - Lowers capabilities, handlers, `with` blocks, and capability instance pools into explicit context parameters and direct state accesses.
4. **Type, Borrow, and Region/Pool Checking (`honkc/tc/`)**:
   - Performs generic monomorphization (`Spec` creation), borrow-rights and exclusive-lend checking, root-lifetime and depth verification, and grow/shrink tracking on capability pools.
5. **Proof Pipeline (`honkc/proof/`)**:
   - Runs by default (no mandatory `--admit` flag).
   - Discharges verification conditions (`requires`, `ensures`, `invariant`, `assert`, `variant`/termination, `execfn` purity/totality, and trait/handler refinement demands) using an internal solver (`proof_vc.honk`) backed by interval, congruence, and linear-arithmetic reasoning.
   - Implements `honkc obligations <files>` supporting text, `--message-format json`, Lean 4 export (`-o <out.lean>`), and SMT-LIB2 export (`-o <out.smt2>`), verified against `/usr/bin/lean` and `/usr/bin/z3`.
   - Feeds proven facts (`ProofFact`) forward into the optimizer and bounds-check eliminator.
6. **Optimizer (`honkc/opt/`)**:
   - Constant folding, dead-branch elimination, inline expansion, and proof-guided simplification.
7. **Bounds-Check Elimination (`honkc/bce/`)**:
   - Difference-bound / potential-graph analysis (`dists_from`) and global invariant validation (`validate_global_invariants`) to statically elide slice/array bounds checks and verify `// bce:` annotations.
8. **C99 Code Generation & Runtime (`honkc/cg/`)**:
   - Emits C99 code and runtime support (`runtime.honk`), including signal/panic stack-trace unwinding for crashes and arithmetic/stack overflows.

---

## 2. Key Architectural Findings

Profiling `honkc` self-checking `honkc/main.honk` (initially **41.15s** wall time on `polonius`, reduced to **6.47s** in `58ede15d` and targeting **< 3.00s**) exposed three core bottlenecks:

### A. The Shared Hash Map Anti-Pattern (`core::map_*` / `maptags.honk`)
- **Problem**: `honkc` originally funneled dozens of unrelated compiler tables across `le`, `tc`, `proof`, `opt`, `bce`, and `cg` into a single open-addressed hash table (`core::Core::entries()` + `core::Core::buckets()`) keyed by `(tag, k1, k2)`.
- **Impact**: Millions of hash probes and resizes with poor cache locality; temporary per-function or per-query entries accumulated permanently in the global map; prevented direct $O(1)$ indexed access by dense entity IDs (`NodeId`, `VarId`, `SpecId`, `FnId`, `SymId`, `TypeId`).

### B. God-Object Structs & Fat Value Records (`Node`, `Val`, `VarDef`, `Spec`)
- **`core::Val` Layout**: Had 40 fields (~312 bytes), including three embedded `Prov` structs (`prov`, `slot`, `held` — 48 bytes each) and branch-join diagnostic fields (`joinat`, `joina`, `joinb`). Every `val_default()` allocated three `Roots` lists even when `slot` and `held` were unused.
- **`Tc::vars()` Root-Component Bloat**: `main`'s root frame pushed all ~200 capability pool component `VarDef`s (`__i0.nodes`, etc.) onto `Tc::vars()` in `decl_finish`, causing `lexical_vars`, `shrink_scan_one`, `save_flow`, `note_live_views`, and `lookup_var` to walk ~200 component variables on every lookup inside nested functions and handlers.

### C. Redundant Whole-AST / Whole-Spec Traversals in `tc` and `bce`
- **`lookup_local_fns` Bogus `declsite_fn` Marking (`8.89%` / `~510ms`)**: `declare_local_fn` marked capability handler methods in `main` (`nodes()`, `types()`, `scratch()`, etc.) with `set_declsite_fn_name(sf_name)` even when `lexframe < 0`, causing every call to `Core::nodes()`, `Tc::scratch()`, etc. to walk `declsites` linearly.
- **Reachability & Mention Queries (`used_after` / `mentions_name`)**: `mentions_name` recomputed `prepare_reach_for_name` on every statement in a block before checking `mention_cache_get`. Furthermore, >99% of local variable symbols are never referenced inside nested local functions (`sym_ident_head(name) < 0`).
- **BCE Pass Redundancy (`honkc/bce/`)**: `validate_global_invariants` re-ran a full `setup_spec(sp)` on all 6,583 specializations immediately after `compute_effects` had already analyzed them, and `dists_from` used linear scans for `nodes` lookup and relaxed all edges in every Bellman-Ford round.

---

## 3. Direction & Ongoing Refactoring

We are systematically refactoring `honkc` toward an **Entity-Component-System (ECS)** architecture with dense per-entity side tables and pass-local arenas:

1. **Eliminate the Shared Hash Map (`core::map_*`)**:
   - Replace `(tag, entity_id, 0)` lookups with direct fields on dense entity tables (`NodeTcInfo`, `VarTcInfo`, `FnTcInfo`, `SymTcInfo`, `StructInst`, `EnumInst`, `TypeExpr`, and pass-local side stacks in `le`, `proof`, `opt`, `bce`, and `cg`).
   - Where sparse `(k1, k2)` associations are needed (such as `declsiteof(lexspec, sf)`), use compact per-domain adjacency chains (`SymAdj`) or pass-scoped maps.
2. **Split God-Object Structs into Hot Cores + Cold Side Pools**:
   - Keep `core::Val` compact by storing cold provenance (`slot_prov`, `held_prov` -> `Core::provs()`) and branch-join metadata (`join_id` -> `Core::joins()`) in side pools allocated only when active.
   - Keep `Tc::vars()` strictly to lexical variables, expanding `vd.components` on the fly only in the four places that inspect `SizeClass.Root` struct components (`root_candidates`, `note_live_views`, `grow_only_shrink_at`, and exclusive lend checking).
   - Avoid bloating `root struct State` with dozens of top-level array fields by grouping related scalars/state into sub-structs.
3. **Algorithmic & Cache-Locality Wins Across Passes**:
   - Guard `lookup_local_fns` with `has_declsite_fn_name(name)` and `sym_nested_head(name)`, and only mark `set_declsite_fn_name` when `lexframe >= 0`.
   - Hoist query preparation (`prepare_mention_query`) out of statement loops, memoize `escaping_continue` via node flags, and short-circuit `used_after` statement scans on negative block mention cache hits.
   - Eliminate redundant `setup_spec` walks and `om_sorted` Shell sorts in `bce`, and use a 128-slot open-addressing hash table + active-node bitmasks in Bellman-Ford (`dists_from`).

---

## 4. Handoff & Continuation Guide (Current State on `main`)

### Completed Milestones
- **Runtime Stack Trace (`17cda427`)**: Signal/crash/overflow stack trace unwinding implemented in `honkc/cg/runtime.honk`.
- **Proof Pipeline, Default Verification & Oracles (`48c2a31c`)**:
  - Removed mandatory `--admit` in `honkc/driver/cli.honk`; `honkc` runs `honkc/proof/` by default, passes all positive proof tests and all 9 `phase: "proof"` rejection cases, implements `honkc obligations <files>` (`--message-format json`, `-o <out.lean>`, `-o <out.smt2>`), cross-checks with `/usr/bin/lean` and `/usr/bin/z3`, and feeds `ProofFact`s into `opt` and `bce`.
- **Performance Progress on `polonius` (`/tmp/honk-wt`, `/tmp/honk-stage`)**:
  - Reduced `honkc check honkc/main.honk` from **41.15s** -> **6.47s wall** (`5.73s user, 0.73s sys`) at `58ede15d` (`parse=302ms erase=35ms le=576ms tc=4194ms pr=10ms opt=327ms bce=872ms`), and further optimized in `opt30`:
    1. **Removed `SizeClass.Root` component `VarDef`s from `Tc::vars()`**, shrinking `main`'s lexical variable frame from ~210 entries to ~8 entries.
    2. **Fixed `lookup_local_fns` (`8.89%` / `~510ms` hotspot) & `declare_local_fn`**: Stopped marking root capability handler methods (`nodes()`, `types()`, `scratch()`, etc.) as `declsite_fn` when `lexframe < 0`, and guarded `lookup_local_fns` with `has_declsite_fn_name(name)` and `sym_nested_head(name)`.
    3. **Eliminated shared-map (`core::map_*`) tags across `resolve`, `le`, `tc`, and `proof`**: Removed `TAG_TC_SITE_FN_BY_NAME`, `TAG_TC_DECLSITEOF`, `TAG_TC_PLAIN_REF_MEMO`, `TAG_TC_REACH_SEEN`, `TAG_TYPEQ_KNOWN`, `TAG_RES_UNKNOWNIN_SEEN`, `TAG_TC_ARRAYELEMENTS`, `TAG_PROOF_*` (220..242), and `TAG_LE_PL_*` (5100..5101), plus cached `reached_through_refs` on `TypeExpr` & `StructInst`.
    4. **Shrunk `core::Val` by 96 bytes (~33%)** via `Core::provs()` and `Core::joins()` side pools.
    5. **Optimized `used_after` & `escaping_continue` (`~3.0%`)**: Hoisted `prepare_mention_query` out of loops, added `TCF_ESC_CONT_MEMO` / `TCF_ESC_CONT_HIT` node flags for `escaping_continue`, and short-circuited `used_after` statement scans on negative block mention cache hits.
    6. **Optimized `honkc/bce/`**: Eliminated redundant 6,583-spec `setup_spec(sp)` pass in `validate_global_invariants`, replaced `om_sorted` + Shell sort with direct `om_log_head` linked-list walks in order-independent loops, and added a 128-slot open-addressing hash table + active-node bitmask in `dists_from`.

### Remaining Steps to Finish `< 3.00s` Goal
1. **Benchmark & Profile on `polonius`**:
   - Sync `/tmp/honk-wt` on `polonius`, build stage1 -> stage2 (`honkc_opt30` -> `honkc_opt30_self`), and run `HONKC_TIME=1 /usr/bin/time -v /tmp/honk-stage/honkc_opt30_self check honkc/main.honk`.
   - Once `< 3.00s` is reached, verify the 3-stage self-hosting fixpoint (`stage2 == stage3`) without `--admit`, run `honkc test` and `cargo test`, and verify `honkc obligations honkc/main.honk` with `/usr/bin/z3` and `/usr/bin/lean`.
