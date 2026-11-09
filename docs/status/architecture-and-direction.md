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

Profiling `honkc` self-checking `honkc/main.honk` (initially **41.15s** wall time on `polonius`, reduced to **6.74s** in `16a5e236` and targeting **< 3.00s**) exposed three core bottlenecks:

### A. The Shared Hash Map Anti-Pattern (`core::map_*` / `maptags.honk`)
- **Problem**: `honkc` originally funneled dozens of unrelated compiler tables across `le`, `tc`, `proof`, `opt`, `bce`, and `cg` into a single open-addressed hash table (`core::Core::entries()` + `core::Core::buckets()`) keyed by `(tag, k1, k2)`.
- **Impact**:
  - Millions of hash probes and resizes with poor cache locality because unrelated keys from different passes were interleaved in the same `Entry` array.
  - Temporary per-function or per-query entries accumulated permanently in the global map across the entire compilation.
  - Prevented direct $O(1)$ indexed access by dense entity IDs (`NodeId`, `VarId`, `SpecId`, `FnId`, `SymId`, `TypeId`).

### B. God-Object Structs & Fat Value Records (`Node`, `Val`, `VarDef`, `Spec`)
- **`core::Val` Layout**: Had 40 fields (~312 bytes), including three embedded `Prov` structs (`prov`, `slot`, `held` — 48 bytes each) and branch-join diagnostic fields (`joinat`, `joina`, `joinb`). Every `val_default()` allocated three `Roots` lists even when `slot` and `held` were unused, and every expression evaluation copied ~312 bytes by value.
- **`Tc::vars()` Root-Component Bloat**: `main`'s root frame pushed all ~200 capability pool component `VarDef`s (`__i0.nodes`, etc.) onto `Tc::vars()` in `decl_finish`. Consequently, `lexical_vars` (4.40% self time), `shrink_scan_one` (1.54%), `save_flow` (1.36%), `note_live_views` (1.05%), and `lookup_var` (0.94%) walked ~200 component variables on every lookup inside nested functions and handlers, even though almost all callers explicitly skipped `component_owner >= 0`.

### C. Redundant Whole-AST / Whole-Spec Traversals in `tc` and `bce`
- **Reachability & Mention Queries (`used_after` / `mentions_name`)**: `mentions_name` recomputed `prepare_reach_for_name` on every statement in a block before checking `mention_cache_get`. Furthermore, >99% of local variable symbols are never referenced inside nested local functions (`sym_ident_head(name) < 0`).
- **Specialization Matching (`get_or_create_spec`)**: `env_unchanged(spec)` (which runs `prov_eq` and `roots_same` across all `EnvRead` entries) was evaluated *before* cheap structural checks (`bindings_eq`, `type_args_eq`).
- **BCE Pass Redundancy (`honkc/bce/`)**: `validate_global_invariants` re-ran a full `setup_spec(sp)` (`reset_body` + `index_places` + `bce_mark`) on all 6,583 specializations immediately after `compute_effects` had already analyzed them, and `dists_from` relaxed all edges in every Bellman-Ford round rather than tracking active nodes.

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
   - Hoist query preparation (`prepare_mention_query`) out of statement loops and fast-path symbols with `sym_ident_head(name) < 0`.
   - Order specialization candidate checks in `get_or_create_spec` from cheapest (`bindings_eq`, `type_args_eq`) to most expensive (`env_unchanged`).
   - Eliminate redundant `setup_spec` walks in `bce` and use active-node bitmasks in Bellman-Ford (`dists_from`).

---

## 4. Handoff & Continuation Guide (Current State on `main`)

### Completed Milestones
- **Runtime Stack Trace (`17cda427`)**: Signal/crash/overflow stack trace unwinding implemented in `honkc/cg/runtime.honk`.
- **Proof Pipeline, Default Verification & Oracles (`48c2a31c`)**:
  - Removed mandatory `--admit` in `honkc/driver/cli.honk`; `honkc` runs `honkc/proof/` by default, passes all positive proof tests and all 9 `phase: "proof"` rejection cases, implements `honkc obligations <files>` (`--message-format json`, `-o <out.lean>`, `-o <out.smt2>`), cross-checks with `/usr/bin/lean` and `/usr/bin/z3`, and feeds `ProofFact`s into `opt` and `bce`.
- **Performance Progress on `polonius` (`/tmp/honk-wt`, `/tmp/honk-stage`)**:
  - Reduced `honkc check honkc/main.honk` from **41.15s** -> **6.74s wall** (`5.93s user, 0.80s sys`) at `16a5e236` (`parse=299ms erase=25ms le=576ms tc=4368ms pr=11ms opt=332ms bce=1001ms`).
  - Landed in the current batch on `main`:
    1. **Removed `SizeClass.Root` component `VarDef`s from `Tc::vars()`** (`tc_flow_decl.honk`, `tc_types_pools.honk`, `tc_builtins_views_live.honk`, `tc_builtins_kill_shrink.honk`, `tc_rights_lends.honk`), shrinking `main`'s lexical variable frame from ~210 entries to ~8 entries.
    2. **Eliminated top 5 TC shared-map (`core::map_*`) tags** (`TAG_TC_SITE_FN_BY_NAME`, `TAG_TC_DECLSITEOF`, `TAG_TC_PLAIN_REF_MEMO`, `TAG_TC_REACH_SEEN`, `TAG_TYPEQ_KNOWN`).
    3. **Shrunk `core::Val` by 96 bytes (~33%)** via `Core::provs()` and `Core::joins()` side pools.
    4. **Hoisted `prepare_mention_query` out of `used_after` loops** with `sym_ident_head(name) < 0` fast-path and deferred `env_unchanged(spec)` in `get_or_create_spec`.
    5. **Optimized `honkc/bce/`**: Eliminated redundant 6,583-spec `setup_spec(sp)` / `bce_mark(body)` pass in `validate_global_invariants` by seeding `TAG_BCE_GGE0` early and collecting `shared_owners` during `summarize_spec`, added active-node bitmask relaxation in `dists_from`, and added fast paths in `om_sorted` ($n=2$) and `om_unlink_bucket`.
    6. **Eliminated all `TAG_PROOF_*` (220..242) and `TAG_LE_PL_*` (5100..5101) shared-map tags**: Migrated to `ProofFnInfo`, `ProofSymInfo`, `ProofNodeInfo`, `ProofEntry` on `proof::State` and `PlEntry`, `FnLeInfo` on `le::State`.

### Remaining Steps to Finish `< 3.00s` Goal
1. **Benchmark & Profile on `polonius`**:
   - Sync `/tmp/honk-wt` on `polonius`, build stage1 -> stage2 (`honkc_opt29` -> `honkc_opt29_self`), and run `HONKC_TIME=1 /usr/bin/time -v /tmp/honk-stage/honkc_opt29_self check honkc/main.honk`.
   - Once `< 3.00s` is reached, verify the 3-stage self-hosting fixpoint (`stage2 == stage3`) without `--admit`, run `honkc test` and `cargo test`, and verify `honkc obligations honkc/main.honk` with `/usr/bin/z3` and `/usr/bin/lean`.
