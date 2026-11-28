# honkc machine IR: x64 MInst, operands, VCode text (draft)

Draft design for step 3 of [ARCHITECTURE.md](../ARCHITECTURE.md) (§2 L3/L4,
§4, §6): adopt Cranelift's x64 instruction set and sinkable-load model, extend
ra::Func's operand model toward regalloc2's, and give VCode and allocated VCode
a printed, parsed text. Steps 4 and 5 appear only as far as step 3 prepares
them. Nothing here is measured.

Sources: honkc paths from the repository root at github/main 8e7203964.
**CL** = bytecodealliance/wasmtime b738a892 (paths below `cranelift/`;
`x64/` is `codegen/src/isa/x64/`), **RA2** = bytecodealliance/regalloc2
a45e355a. The port pins these commits.

## 1. What this settles

1. **Two layers, as CL has them now**: about 30 pseudo-instructions plus
   `External(AssemblerInst)` (x64/inst.isle:8-335), each real instruction a
   row of the `cranelift-assembler-x64` DSL (assembler-x64/meta/src/
   instructions/*.rs: 1086 rows, 307 VEX/EVEX, 78 `lock_`). honkc's `MInst`
   becomes a pseudo kind or `Asm(AsmOp)`, named as the rows are (`addq_rm`).
2. **Operand order is the row's**: `rw` a use then a `reuse(0)` def, `r` a
   use, `w` a def, fixed operands fixed (x64/inst/external.rs:258-330), amode
   registers uses in place (x64/inst/args.rs:461-480).
3. **Memory operands live inside instructions**: a row's `rm` operand is a
   `RegMem` that may hold a `SyntheticAmode` (args.rs:551-570, 690-774), the
   representation half of the sinkable-load model. The selection half
   (backward scan, colours, use states, `sink_inst`: machinst/lower.rs:300-346,
   856, 1649-1792; x64/lower/isle.rs:577-716) is step 5's.
4. **Flags pass only between adjacent MInsts**, producer (cmp, test, add)
   then consumer (`JmpCond`, `TrapIf`, setcc, cmov), as CL's `with_flags`
   emits them; allocator edits keep flags (demand/be_ra.honk:236-240). This
   replaces BrIcmp/SelectIcmp/BrFlag's fusion; the L3 verifier checks it.
5. **`seq.<mop>` pseudos keep the switch byte-identical**: an MOp that is not
   one row or CL pseudo with today's operands keeps them and its emission
   until split (§5). They also hold honkc's post-allocation choices, which CL
   makes at lowering: add or lea (be/x64/emit_ops.honk:82-112), elided moves
   (emit.honk:387-398).
6. **One text for x64 and a64** (§4): the ra operand list in order, as the a64
   goldens already print it (be/testdata/a64isel/vcode.honk:1-6).
7. **The operand model gains late uses and a Vector class** (§3); Q1 asks how
   x64 can use the class.

## 2. The MInst set

### 2.1 CL pseudo-instructions

Adopted (inst.isle line): `Args` 120, `Rets` 124, `CallKnown` 108,
`CallUnknown` 111, `ReturnCallKnown` 114, `JmpKnown` 134, `JmpCond` 152,
`JmpCondOr` 162, `JmpTableSeq` 174, `TrapIf` 181, `TrapIfAnd` 185, `TrapIfOr`
190, `LoadExtName` 199, `XmmCmove` 46, `XmmMinMaxSeq` 98,
`CvtUint64ToFloatSeq` 71, `CvtFloatToSintSeq` 78, `CvtFloatToUintSeq` 87,
`CheckedSRemSeq` 20, `CheckedSRemSeq8` 28, `GprUninitializedValue` 302,
`XmmUninitializedValue` 299, `External` 335.

Not adopted, as be/ir's `enum Op` has no source for them (no atomics, TLS,
stack switching, pinned register or indirect return_call): `MovFromPReg`,
`MovToPReg`, `ReturnCallUnknown`, `WinchJmpIf`, `InterruptPoll`, `Atomic*`,
`StackSwitchBasic`, `*TlsGetAddr`, `DummyUse`, `LabelAddress`,
`SequencePoint`; nor `Unwind` (no unwind tables) or the prologue-only
`StackProbeLoop`, `StackLimitJump` (x64/inst/mod.rs:989-995).

### 2.2 Assembler rows adopted

Integer at b/w/l/q, forms `rm mr mi mi_sxb mi_sxl`: `add sub and or xor cmp
test imul neg not shl shr sar rol ror lea mov` (`movabsq_oi movl_oi
movq_mi_sxl`), `movzb* movzw* movsb* movsw* movslq`, `cmov<cc>`, `set<cc>`,
`mul imul div idiv` (`_m`, fixed rax/rdx), `cbtw cwtd cltd cqto`, `bsr bsf
popcnt`, `jmpq_m callq_d callq_m retq_zo ud2_zo`. SSE to SSE4.1 (the target is
x86-64-v2: demand/be_x64_isel.honk:14-15): `movss movsd movaps movups movdqu
movd movq`; `add sub mul div min max sqrt` on `ss sd ps pd`; `and andn or xor`
on `ps pd`; `ucomiss ucomisd`; `cvtsi2ss* cvtsi2sd* cvtss2sd cvtsd2ss
cvttss2si* cvttsd2si*`; `roundss roundsd`; `padd* psub* pmullw pmulld pmuludq
pand por pxor psll* psrl* psra* pshufd pshuflw punpckl* punpckh* packsswb
packuswb packssdw pmovsx* pmovzx*`. Not adopted: VEX/EVEX, `lock_`, BMI1/2,
LZCNT/TZCNT (beyond v2). Rows are ported with their DSL operand lists;
encoding is Q7.

### 2.3 What Honk needs that Cranelift lacks

- **`StackCheck`** (Honk pseudo, be/x64/emit.honk:413-419): CL's
  `StackLimitJump` is a prologue check, not a call-site op. ARCHITECTURE §5
  retires it on native x64 after 2b.
- **Amodes**: `Slot(ss, off)`, an IR slot laid out at emission
  (emit.honk:83-105; CL's `SlotOffset` is already frame-relative);
  `RetArea(off)`, the hidden result area (emit.honk:102-103); `OutArg(off)`,
  `[rsp+off]` (CL: `Real(ImmReg rsp)`); `IncomingArg(off)` with honkc's base
  `[rbp+16+off]`. `ConstantOffset(k)` is CL's and names a pool entry
  (demand/be_x64_isel.honk:93-95).
- **Checked sdiv** (Q4): CL's sdiv relies on `idiv` faulting (#DE) with a trap
  code (x64/lower.isle:4701-4712); every honkc trap is a ud2 in a trap table
  (demand/be_x64_isel.honk:81-89, emit_ops.honk:302-364), hence a
  `CheckedSDivSeq` beside `CheckedSRemSeq` unless Q4 says otherwise.
- **`inarrow`, `reduce_add`** are not CLIF (ARCHITECTURE §2): Honk rules over
  Asm rows.
- **Emission, not MInst**: frameless entry blocks (be/x64/frameless.honk),
  loop alignment (emit.honk:300-318), prologue slot zeroing (117-139), the
  pool before the entry, trap stubs, edge blocks until step 4, the
  returns_twice clobber set (isel.honk:552-561).
- **Data stacks** reach L3 as loads, stores and calls (be/lower/arr.honk).

### 2.4 Mapping of today's MOps

Operands as demand/be_x64_isel.honk:113-189 states them (R reg, F fixed,
reuse k, E early def). Kind: **A** Asm rows, **P** CL pseudo, **H** Honk
pseudo, **D** no instruction. **1:1** rows become their adopted form in step
3d; all others stay `seq.<mop>` until 3e (§5).

| MOp | operands today | adopted form | kind |
|---|---|---|---|
| Args | defs F | `Args` | P 1:1 |
| LoadArg | def R | `movq_rm`/`movss_a_m`/`movsd_a_m` [IncomingArg] | A 1:1 |
| Move | use R, def R (ra Move) | `movq_mr`/`movaps_a` (CL `gen_move`, mod.rs:1421-1450); D for ireduce and same-file bitcast (isel_ops.honk:284-295), which CL aliases (machinst/vcode.rs:501-560) | A 1:1 |
| Iconst | def R | `xorl_rm` over `GprUninitializedValue` for 0; `movl_oi`, `movq_mi_sxl`, `movabsq_oi` (inst.isle:2306-2329) | A+P |
| Fconst | def R | `xorps_a` over `XmmUninitializedValue` for +0.0; pool load (Q11) | A+P |
| Alu | use a, b; reuse 0 (Iadd: R) | `addq_rm subq_rm imulq_rm andq_rm orq_rm xorq_rm`; `leaq_rm [a+b]` for a three-register add | A |
| AluImm | use a; reuse 0 or R | `addq_mi_sx{b,l}` and kin; `imulq_rmi_sx{b,l}`; `leaq_rm [a±imm]` | A |
| Unary | use a; reuse 0 | `negq_m`, `notq_m` | A 1:1 |
| Shift | use a, F(rcx); reuse 0 | `shlq_mc` and kin; narrow shr/sar zero/sign-extend first (emit_ops.honk:261-267) | A |
| ShiftImm | use a; reuse 0 | `shlq_mi` and kin; count 0 is D | A 1:1 |
| MinMax | use a, b; reuse 0 | `cmpq_rm` + `cmov<cc>q_rm` (lower.isle:1930-1940) | A |
| Iabs | use a; E | `negq_m` of a copy + `cmovsq_rm` (lower.isle:1449) | A |
| Bits | use a; R; r11 | clz `bsrq_rm cmoveq_rm negq_m addq`, ctz `bsfq_rm cmoveq_rm`, `popcntq_rm` (lower.isle:2435-2545) | A |
| DivHi | def F(rdx), no code | `xorl` or `cqto_zo`/`cltd_zo` (lower.isle:4718-4721) | A |
| Div | uses F(rax), F(rdx), R; defs F(rax), F(rdx) | `testq`+`TrapIf`, `divq_m`/`idivq_m`; `CheckedSRemSeq`; `CheckedSDivSeq` (Q4); `divb_m` narrow (lower.isle:4686-4790) | A+P+H |
| MulHi | use F(rax), R; defs F(rax), F(rdx) | `mulq_m`/`imulq_m` | A 1:1 |
| MulHiNarrow | use a, b; R; r11 | `mulb_m` + `shrw_mi`; `mulw_m`/`mull_m` (lower.isle:4797-4821) | A |
| Ovf | use a, b/imm; reuse 0; R flag | `addq_rm`/`subq_rm`/`imulq_rm` + `seto_m`/`setb_m` (lower.isle:193-290) | A |
| UmulOvf64 | use F(rax), R; defs F(rax), F(rdx), R | `mulq_m` + `seto_m` | A |
| DivPow2 | use a; reuse 0 | `sarq_mi shrq_mi addq_rm` (Honk rule) | A |
| Icmp, IcmpImm | use a[, b]; R | `cmpq_rm`/`cmpq_mi_sx*`/`testq_mr` + `set<cc>_m` | A |
| Fcmp | use a, b; R | `ucomisd_a` + `set<cc>_m` (two setcc and `and`/`or` for eq, ne) | A |
| Select | use c, a, b; reuse 2 | `testq_mr` + `cmovneq_rm`; float `XmmCmove` | A+P |
| SelectIcmp | use x, y/imm, a, b; reuse | `cmpq_*` + `cmov<cc>q_rm`/`XmmCmove` | A+P |
| Ext | use a; R | `movzbq_rm movzwq_rm movl_rm movsbq_rm movswq_rm movslq_rm` | A 1:1 |
| Bitcast | use a; R | `movq_a`/`movd_a` to xmm, `movq_b`/`movd_b` from xmm | A 1:1 |
| CvtFF | use a; R | `cvtss2sd_a`, `cvtsd2ss_a`, whose destination is `rw` in the DSL: CL feeds it `xmm_zero` (lower.isle:2914-2915) | A |
| CvtIF | use a; R (+E) | `cvtsi2sd*_a` (`rw` destination, as CvtFF); unsigned I64 `CvtUint64ToFloatSeq` | A+P |
| CvtFI | use a; R | `CvtFloatToSintSeq`, `CvtFloatToUintSeq` | P |
| Falu | use a, b; reuse 0 | `addsd_a subsd_a mulsd_a divsd_a` (ss ps pd) | A 1:1 |
| FMinMax | use a, b; reuse 0 | `XmmMinMaxSeq` | P |
| FSign | use a; reuse 0 | `xorps_a`/`andps_a` [ConstantOffset] | A 1:1 |
| Fcopysign | use a, b; reuse 0 | `andps andnps orps` (lower.isle:4551) | A |
| FUnary | use a; R | `sqrtsd_a` over `xmm_zero` as CvtFF (lower.isle:2904-2907); `roundsd_rmi` (`w`, so 1:1) | A |
| VAlu | use a, b; reuse 0 | `padd* psub* pmullw pand por pxor` | A 1:1 |
| VShift | use a; reuse 0 | `psll*_b psrl*_b psra*_b`; I64x2 sshr sequence (emit_vec.honk:20-28) | A |
| VShiftV | use a, b; reuse 0 | `andq_mi` + `movq_a` + `psll*_a` | A |
| VSplat | use a; R | `movd_a`/`movq_a`, `punpckl*`, `pshufd_a` | A |
| VWiden | use a; E | `pmovsx*`/`pmovzx*`, `punpckh*` | A |
| VNarrow | use a, b; E | shift pairs + `packuswb`/`packssdw` (Honk `inarrow`) | A |
| VReduce | use a; R; E | `pshufd`, `padd*`, `movq_b` (Honk `reduce_add`) | A |
| VExtract | use a; R | `pshufd_a` | A 1:1 |
| VMul32 | use a, b; E, E | `pmulld_a`, or today's `pmuludq` sequence (Q12) | A |
| Load | uses base[, index]; R | `movq_rm movl_rm movz* movs* movss_a_m movsd_a_m movdqu_a` | A 1:1 |
| Store | use value, base[, index] | `movq_mr movl_mr movw_mr movb_mr movss_c_m movsd_c_m movdqu_b` | A 1:1 |
| StoreImm | use base[, index] | `movq_mi_sxl movl_mi movw_mi movb_mi` | A 1:1 |
| StackAddr | R | `leaq_rm [Slot]` (lower.isle:4664) | A 1:1 |
| FuncAddr, DataAddr | R | `LoadExtName` (lea rip, or a GOT load) | P 1:1 |
| StoreArg | use value | `movq_mr`/`movsd_c_m` [OutArg] | A 1:1 |
| RetArea, LoadRet | R | `leaq_rm`/`movq_rm` [RetArea] | A 1:1 |
| StoreRet | use area, value | `movq_mr [area+off]` | A 1:1 |
| Call, CallInd | uses F, defs F, clobbers | `CallKnown`, `CallUnknown` | P 1:1 |
| StackCheck | none | `StackCheck` | H 1:1 |
| StackCall | clobbers | `CallKnown` of gs_stack_check | P 1:1 |
| Ret | uses F | `Rets` (the epilogue is emission's) | P 1:1 |
| StoreTailArg | use value | `movq_mr [IncomingArg]` | A 1:1 |
| TailCall | uses F | `ReturnCallKnown` (CL fixes its tmp in r11, mod.rs:1117-1121) | P 1:1 |
| Trap | none | `ud2_zo` with its trap code (lower.isle:2072) | A 1:1 |
| TrapIf | use c | `testq_mr` + `TrapIf` (lower.isle:2077-2092) | A+P |
| Jump | edge | `JmpKnown` | P 1:1 |
| Brif | use c | `testq_mr` + `JmpCond` | A+P |
| BrIcmp | use a, b/imm | `cmpq_*` + `JmpCond` | A+P |
| BrFcmp | use a, b | `ucomisd_a` + `JmpCond`/`JmpCondOr` (honkc's branch2 kinds: emit.honk:508-523) | A+P |
| BrFlag | the previous op's flags | `JmpCond` after the flag-producing row | P |
| JtAddr, JmpTable | use idx, E; use addr | `cmpq` + `cmovbq` clamp, then `JmpTableSeq` (lower.isle:3799-3807, mod.rs:1147-1157) | A+P |

## 3. The operand model

### 3.1 ra::Func against RA2's Function and Operand

| aspect | ra (demand/be_ra.honk) | RA2 (src/lib.rs) | step 3 |
|---|---|---|---|
| vreg | index, class in `classes` (132-141) | `VReg`: index + class bits (424) | same |
| classes | Int, Float (63-66) | Int, Float, Vector (88-92) | add Vector (Q1) |
| access | Use (early), Def (late), EarlyDef (69-73) | kind Use/Def × pos Early/Late (604-632) | `kind` and `pos` as RA2, adding late uses |
| constraints | Reg, Any, Stack, Fixed, Reuse (76-82) | also `Limit(n)`, fixed-nonallocatable (567-585, 925) | not added (Q2); rsp/rbp stay implicit, as in CL's amodes (args.rs:463-466) |
| Any, Stack | exist; no isel uses them (no `use_any`/`def_stack` in be/x64, be/a64) | `any_def` for stack-returned call results (mod.rs:1018) | keep |
| insn kinds | Normal, Move, Branch, Ret (94-99) | `is_branch`, `is_ret`; no move kind | Move until step 4 (Q8) |
| CFG | per-block edges with args (121-128, 173-176) | `block_succs`, `block_preds`, `branch_blockparams(block, inst, succ_idx)` (1216-1250) | adapter: edges in creation order are the successors |
| critical edges | allowed; edge blocks in Out (241-248) | `CritEdge` error (RA2 src/cfg.rs:84-95) | split in step 4 |
| branch with operands into a multi-pred block | allowed (edge block) | `DisallowedBranchArg` (cfg.rs:98-114) | the same split |
| registers | one numbering: x64 GPRs 0-15, xmm 16-31 (188-193) | `PReg` = class << 6 \| hw_enc (95-125) | adapter |
| preference | one ordered list (196) | preferred and non-preferred sets (1540-1584) | caller-saved preferred, as CL (x64/abi.rs:1342-1392) |
| scratch | one per used class, required (be/ra/ra.honk:196-212) | optional `scratch_by_class` (1557-1571); CL passes none (abi.rs:1391) | Q3 |
| spill slot size | 8 bytes, 16 in functions with vectors (be/x64/emit.honk:35, 98) | `spillslot_size(class)` units | Q1 |
| SSA, entry | SSA; block 0 without params or preds (26-28; ra.honk:219-221) | SSA; no live-ins at entry | same |

ra's points `2i`/`2i+1` (be_ra 225) are already RA2's `ProgPoint` (inst << 1 |
Before/After, lib.rs:1378-1409), and early defs mean the same (be_ra 47-53).

### 3.2 ra::Out against RA2's Output

| ra::Out (be_ra 224-261) | RA2 `Output` (lib.rs:1586-1611) |
|---|---|
| `allocs` per `f.ops` entry | `allocs` + `inst_alloc_offsets`: the same concatenation |
| `edits`: point, `from`, `to`, `cls` | `(ProgPoint, Edit::Move { from, to })` (1483-1492); class from the Allocation |
| `Edit.vreg`, `Edit.src`, which ra::check verifies | none: RA2's checker infers sets of vregs per location (src/checker.rs:9-90) (Q5) |
| `edge_edits`, `Edit.edge` | none: edges are split |
| `param_locs` (read by be/x64/frameless.honk:71) | none (Q6) |
| `slots` | `num_spillslots` in `spillslot_size` units |
| `callee_saved` | none: the client computes it from defs, moves and clobbers, as CL does (machinst/vcode.rs:672-700) |
| `moves`, `stores`, `loads` | the client counts edits |
| none | `debug_locations` (unused), `stats` |
| no safepoints | none either: RA2's `Function` has no stack-map method (lib.rs:1216-1370); CL keeps GC stack maps in VCode, and Honk has no GC |

## 4. VCode text

### 4.1 L3

```
func    = "vcode" "%" name "{" NL { decl NL } { block } "}" NL
decl    = "slot" "ss" N "size" N "align" N | "const" "k" N HEX HEX
        | "out_args" N | "ret_area" N | "hidden" vreg
block   = "block" N [ "(" param { "," param } ")" ] ":" [ comment ] NL { inst NL }
param   = vreg "." class                      ; class: i | f | v
inst    = opname { "." field } { item } [ clobs ] [ succs ] [ comment ]
item    = operand | amode | "#" INT | name "=" value
operand = acc ":" vreg [ "." class ] [ cons ]   ; class on defs only
acc     = "u" | "lu" | "d" | "e"              ; use, late use, def, early def
cons    = "@" preg | "^" N | ":any" | ":stack"  ; none: any register
amode   = "[" ( operand [ "+" operand [ "*" SCALE ] ] | "ss" N | "arg" | "out"
          | "ret" | "k" N ) [ ( "+" | "-" ) INT ] "]"
clobs   = "clobbers" "{" preg { "," preg } "}"
succs   = "->" target { "," target }
target  = "block" N "(" [ vreg { "," vreg } ] ")"
comment = ";" text
```

An instruction's operand tokens (amode registers included) in text order are
its ra operand list; `^k` is `Reuse(k)` over it; an Asm instruction's tokens
are checked against its DSL row. `opname` is an AsmOp, a CL pseudo in snake
case (`jmp_cond`), `stack_check` or `seq.<mop>`; fields are those the op reads
(`cc`, `ty`, `from`, trap code, callee). `decl` lines print what emission
reads (pool, slots, out_args, ret_area, hidden vreg), so nothing unprinted
changes emission (ARCHITECTURE §1.1). a64's goldens
(be/testdata/a64isel/small.vcode) are this grammar minus classes and decls.

### 4.2 L4

L3 with a location after every operand and block parameter (`u:v12=rdi`,
`d:v13.i^0=rdi`, `block3(v2.i=rbx)`; a register name or `slotN`), header
lines `slots N` and `callee_saved {...}`, and edits where they run:

```
edit    = "edit" ( "before" | "after" ) loc "->" loc vreg [ "<-" vreg ]
        | "edge" N loc "->" loc vreg [ "<-" vreg ]     ; until step 4
```

`v <- s` is ra's `Edit.vreg`/`src` (a parameter taking its argument). Edits
print around their instruction in Out order, so parsing the print gives the
same Out. Step 4 drops `edge` lines and may drop the vreg (Q5).

### 4.3 Worked example: lru's probe loop

honkc inlines all of lru into `%s1_run__i0__with4` (about 1700 IR lines); its
innermost loop is `find`'s probe. IR from `HONKC_OPT_DUMP=1 honkc run
--backend x64 bench/honk/lru.honk` with a honkc built at 8e7203964, iconsts
written as immediates:

```
block42(v2844): v505 = icmp uge v2844, v445; brif v505, block44, block45
block45: v509 = imul v2844, 8; v510 = iadd v444, v509; v511 = load.i64 v510
         v2754 = ushr v511, 32; v2756 = ireduce.i32 v2754; v517 = uextend.i64 v2756
         v526 = iadd v270, v517; v528 = icmp eq v517, 0; v529 = iconst 0
         v530 = select v528, v529, v526; v532 = icmp ne v530, 0
         brif v532, block46, block50
block46: v2755 = ireduce.i32 v511; v538 = sextend.i64 v2755
         v541 = icmp ne v538, v439; brif v541, block48, block50
block48: v552 = iadd v2844, 1; v569 = band v552, v454; jump block42(v569)
```

Today's selection (compares fused into brif and select, constants folded;
v509 not folded into the address because it has two uses,
be/x64/isel_fold.honk:88-91), printed as L4 over today's MOps (step 3c), the
allocation read off the kept object's code at 0x530-0x575 (vregs named after
IR values for reading; the printer prints ra numbers):

```
block16(v2844.i=rbx):                                     ; IR block42
    br_icmp.uge.i64 u:v2844=rbx u:v445=rcx -> block112(), block17()
block17:                                                  ; IR block45
    edit before rbx -> rdi v2844                          ; mov rdi,rbx
    shift_imm.ishl.i64 u:v2844=rdi d:v509.i^0=rdi #3       ; shl rdi,3
    load.i64 [u:v444=rsi + u:v509=rdi*1] d:v511.i=r8        ; mov r8,[rsi+rdi]
    edit before r8 -> r9 v511                             ; mov r9,r8
    shift_imm.ushr.i64 u:v511=r9 d:v2754.i^0=r9 #32        ; shr r9,32
    move u:v2754=r9 d:v2756.i=r9                           ; (no code)
    ext.i32.i64 u:v2756=r9 d:v517.i=r9                     ; mov r9d,r9d
    alu.iadd.i64 u:v270=r14 u:v517=r9 d:v526.i=r10         ; lea r10,[r14+r9]
    iconst.i64 d:v529.i=r12 #0                             ; xor r12d,r12d
    select_icmp.eq.i64 u:v517=r9 u:v529=r12 u:v526=r10 d:v530.i^2=r10 #0
    br_icmp.ne.i64 u:v530=r10 #0 -> block18(), block20()    ; cmp r10,0; je
block18:                                                  ; IR block46
    move u:v511=r8 d:v2755.i=r8
    ext.s.i32.i64 u:v2755=r8 d:v538.i=r8                   ; movsxd r8,r8d
    br_icmp.ne.i64 u:v538=r8 u:v439=rdx -> block19(), block20()
block19:                                                  ; IR block48
    alu_imm.iadd.i64 u:v2844=rbx d:v552.i=rdi #1           ; lea rdi,[rbx+1]
    alu.band.i64 u:v552=rdi u:v454=rax d:v569.i^0=rdi      ; and rdi,rax
    edit before rdi -> rbx v2844 <- v569                  ; mov rbx,rdi
    jump -> block16(v569)
```

(`select_icmp` is `cmp r9,0; cmove r10,r12`.) The same blocks at L3 once
every MOp is in the adopted set (step 3e), operands in DSL order:

```
block16(v2844.i):
    cmpq_rm u:v2844 u:v445
    jmp_cond.ae -> block112(), block17()
block17:
    shlq_mi u:v2844 d:v509.i^0 #3
    movq_rm d:v511.i [u:v444 + u:v509*1]
    shrq_mi u:v511 d:v2754.i^0 #32
    movq_mr d:v2756.i u:v2754                ; a move until ireduce aliases (Q8)
    movl_rm d:v517.i u:v2756
    leaq_rm d:v526.i [u:v270 + u:v517*1]
    gpr_uninitialized_value d:v600.i
    xorl_rm u:v600 d:v529.i^0 u:v600
    cmpq_mi_sxb u:v517 #0
    cmoveq_rm u:v526 d:v530.i^0 u:v529
    cmpq_mi_sxb u:v530 #0
    jmp_cond.ne -> block18(), block20()
```

Blocks 18 and 19 follow suit: `movq_mr` (the move), `movslq_rm`, `cmpq_rm`
and `jmp_cond.ne`; `leaq_rm d:v552.i [u:v2844 + 1]`, `andq_rm u:v552
d:v569.i^0 u:v454`, `jmp_known -> block16(v569)`.

What step 5's rules would change (not measured): CL folds `iadd x (ishl y k)`,
k ≤ 3, into `[x + y*2^k]` whatever y's use count (inst.isle:600-621), so with
`imul v2844, 8` canonicalized to `ishl` (Q9) this load and block50's
`load.i32 v590` (`[v328 + v2844*8 + 4]`) both absorb v509 and `mov rdi,rbx;
shl rdi,3` leaves the loop; `is_nonzero_cmp` (inst.isle:4028) makes `cmp r,0`
a `test r,r`; the ireduce moves become vreg aliases.

### 4.4 Goldens, parser, verifier

- **Printers and parsers** share blocks, operands, edges and edits between
  x64 and a64 (whose printer moves out of be/testdata/a64isel/vcode.honk).
- **Goldens**: `be/testdata/x64/vcode/<case>.clif` with `.vcode` (after isel)
  and `.alloc` (after ra), as a64's `vcode_check` (be/a64/test_isel.honk:580)
  does for `.vcode`; `print(parse(t)) == t` on every golden; `brk_*.vcode`
  cases the verifier must reject, as be/opt's `brk_` goldens.
- **Hooks**: `isel` and `regalloc` join `--print-after` (ARCHITECTURE §1.4).
- **L3 verifier** (after `ra::verify`): Asm operands match the DSL row
  (count, use/def, reuse, fixed registers, each vreg's register file);
  immediates fit the row's form; amodes are well formed (index not rsp, scale
  1/2/4/8, 32-bit offsets, slot and pool indices exist); each flags consumer
  directly follows its producer; one terminator per block, its targets the
  block's edges; `seq.*` operands match today's MOp shape. It runs after isel
  in tests, on every parsed file, and under a debug switch beside ra::check,
  which runs on every x64 compile (be/x64/emit_obj.honk:75-80,
  driver/stage_x64.honk:278-281).
- **L4**: ra::check, a64 included.

## 5. Migration

Every commit keeps isel_test (interpreter against native runs under ra and
alloc_spill, be/x64/isel_test.honk:1-10), be/ra's tests, the encoder goldens
(be/testdata/x64/encodings.txt) and the a64 simulator tests green.
"Byte-identical": each function's .text from be/testdata/x64/isel/*.clif and
bench/honk/*.honk, old honkc against new, compared by a script.

- **3a. Operand model.** `kind` + `pos`, late-use builders, `Class.Vector`;
  ra::verify, live, scan, check and test_exec handle late uses; new ra cases
  (test_cases, test_rand). No selector emits them: byte-identical.
- **3b. ra::check on a64.** be/a64/emit.honk:436 allocates unchecked; check
  as x64 does. Byte-identical; any failure is a finding, fixed separately.
- **3c. Text over today's MOps** for x64 and a64: printers, parsers, round
  trips, goldens, the verifier with per-MOp shapes. No codegen change.
- **3d. The switch.** MInst becomes pseudo kinds + `Asm(AsmOp)` + `seq.*`;
  1:1 rows (§2.4) take their adopted form in DSL operand order, the rest keep
  today's operands and emission. Target byte-identical: encoders are reused,
  and operand order is free to RA2 (mod.rs:888-893) but not proven free to
  the linear scan, the known risk. Goldens re-blessed here.
- **3e. Seq splitting**, a family per commit (compare and branch, select,
  setcc, overflow, div, shifts, bits, float, vector), each mapping to CL's
  pseudo where CL has one. Bytes change; each commit lists its byte diffs on
  the corpus. Step 3 or step 5: Q10.

Step 4: a validated L3 pass splits critical edges (emission elides empty
edge blocks and places the rest last, as today); the RA2 port is a third
`Alloc` beside Ra and Spill (demand/be_x64_isel.honk:272-275) behind the
adapted ra::check. Step 5: CL's lowering driver and rules, family by family,
replacing `seq.*`, judged by icount; then a64.

**a64** gets 3a, 3b and 3c in step 3; its MOps (demand/be_a64_isel.honk:87-131)
stay until step 5's "then a64". It has its own scratch registers (x16, v31:
be/a64/isel.honk:41-42) and no edge splitting, so Q3, Q5 and Q6 apply to it.

## 6. Questions and risks

- **Q1. Vector class.** RA2 gives each class its own `PReg`s (lib.rs:95-125),
  so an xmm register cannot be both Float and Vector; CL's x64 leaves Vector
  unused and spills Float vregs in 16 bytes (abi.rs:917-927, 1366); honkc
  spills floats in 8 outside functions with vectors (emit.honk:35, 98). Is the
  class for parity only, and are Float slots 16 bytes, per-function 8/16, or
  sized per vreg by an extended port?
- **Q2.** Add `Limit(n)` and fixed-nonallocatable for parity, though unused?
- **Q3. Scratch.** RA2 allows a reserved per-class scratch usable inside an
  instruction (lib.rs:1557-1571); CL reserves none (abi.rs:1343-1391).
  honkc's emitters use r11/xmm15 at about 150 sites. Keep them reserved, or
  free them and give sequences vreg temps as CL does?
- **Q4. Division traps.** CL's faulting `div`/`idiv` needs a SIGFPE route to
  the trap table that honkc's runtime lacks (only the isel harness catches
  SIGFPE: be/testdata/x64/isel/harness.h:44). Adopt that, or keep explicit
  checks (`CheckedSDivSeq`, test and `TrapIf`)?
- **Q5. Edit annotations.** RA2's edits name no vreg; ra::check verifies
  `Edit.vreg`/`src`. Port RA2's set-of-vregs checker (checker.rs:9-90) into
  ra::check, or have the port annotate edits?
- **Q6. `param_locs`** (frameless.honk:71) has no RA2 counterpart: derive it
  from the allocation in the client, or extend the port's Output?
- **Q7. Encoding.** The DSL's encoding columns as data with one table-driven
  encoder, or each AsmOp mapped to honkc's hand encoders (x64_enc.honk,
  x64_sse.honk, x64_vec.honk)? Each row gets an encodings.txt id either way.
- **Q8. Moves.** RA2 has no move kind; CL aliases vregs (vcode.rs:501-560).
  Drop `InsnKind.Move` with the linear scan, or keep it as an ignored hint?
- **Q9. Canonical forms.** CL's amode rules match `ishl` (inst.isle:615-621);
  honkc's IR keeps `imul x, 2^k` (the loop above), which its isel folds
  (isel_fold.honk:88-104). CL's mid-end rewrite as a validated be/opt pass,
  or a Honk rule beside the ported ones?
- **Q10.** Seq splitting (3e) in step 3, so step 4 allocates only the
  adopted set, or as the start of step 5?
- **Q11. Float constants.** CL builds them through a GPR (inst.isle:2310-2312)
  or reads the pool when sunk (x64/lower/isle.rs:429-438); honkc always reads
  its pool. Port CL's rules as written?
- **Q12.** Where today's sequence differs from CL's (VMul32 `pmuludq` against
  `pmulld`, narrow mulhi, VWiden by `punpck` against `pmovsx`), take CL's
  rule, judged by icount?
- **Q13. Block order.** CL lowers in RPO with loops grouped and edge blocks
  placed (machinst/blockorder.rs:199-233), the linear order RA2 splits along;
  honkc's VCode follows IR layout (be/x64/emit_order.honk:33 reorders at
  emission). Adopt CL's order, in step 4 or 5?
- **Q14.** Does "then a64" adopt CL's aarch64 MInst the same way, or keep
  honkc's a64 MOps under ported rules?

Risks: honkc's own compile time and memory with a large AsmOp enum; CL moves
fast, so the port pins b738a892 and cites each rule's line; the step-2b probe
lives in emission and is rewritten when step 5 replaces isel.

## 7. Decisions (2026-11-28)

Craig: backend internals are the implementor's choice, judged by speed
("the backend optimizer doesn't change semantics so I just want the fastest
possible"). After a falsification round, these settle §6 and amend §5. Where
they conflict with the sections above, this section wins; the sections are
corrected as each step lands.

- **Order: the allocator first.** The regalloc2 port reads only ra::Func and
  Target (be_ra:1-7) and `Alloc` already selects allocators, so it needs
  nothing from 3a or 3c–3e. Order: 3b (ra::check on a64), then step 4, then
  3c–3e and step 5. Critical edges are split inside the port's adapter, and
  edits in split blocks map back onto `edge_edits` (be_ra:240-248); no L3
  pass. Late uses wait for a selector that emits them. 3d then lands under
  regalloc2, where operand order is free, so the Store/StoreRet order hazard
  of the linear scan does not arise.
- **Q1: no Vector class.** Spill-slot size is per function (8, or 16 when the
  function has vectors), as regalloc2's `spillslot_size` allows.
  ARCHITECTURE §4's "a vector class" is dropped.
- **Q5: annotate edits.** The port fills `Edit.vreg` from regalloc2's
  `to_vreg`, plus block-param sources, so ra::check keeps checking values.
- **returns_twice:** functions that call one get no spill-slot sharing.
- **Clobbers:** a64 removes its fixed-def registers from the clobber set, as
  x64 does (regalloc2 forbids def/clobber overlap).
- **Q3:** r11 and xmm15 stay scratch until the port runs; then measured.
- **Q4:** explicit division checks stay (no SIGFPE route; failures are
  observable).
- **Q7:** hand encoders stay; AsmOp names are the forms honkc emits
  (`movzbl_rm`, `movl_mr`, `xorpd_a`, ...). ShiftImm on I8/I16, Move (elided
  when from == to) and TailCall (SysV, StoreTailArg) are seq/H pseudos.
- **Q9:** relax isel_fold's single-use/same-block test now, measured.
- **Q2, Q6, Q8, Q10–Q14:** decided when their step is reached, by icount and
  time; none blocks step 4.
- `VCode.vec` (or its derivation) is printed in the L3 decls.

## 8. Honk-to-honk calls (2026-11-28)

ARCHITECTURE §4a: direct calls between the module's own functions need not
follow SysV, since honkc sees both ends. What is built (be/x64/ipra.honk,
emit_obj.honk), and what is next.

**Order.** `compile_module` allocates functions callees first: the strongly
connected components of the direct-call graph (Call and ReturnCall with a
body), in the order `beopt::components` (be/opt/callorder.honk, Tarjan)
gives. Code is kept per function and added to `.text` in function order, so
layout does not change.

**Clobber masks (IPRA).** Each function gets a mask over ra's registers: the
caller-saved registers its allocation writes outside dead ends, what its
calls that return clobber, its tail calls' callees' masks, and r11/xmm15
(the emitter's scratch). A direct call of a function whose mask is known
clobbers only that mask (`narrow_clobbers`, after isel, on ra::Func), so its
callers keep values in the registers it does not touch. Callee-saved
registers are still pushed by whoever writes them, so a function's
convention seen from outside (exports, function pointers, the C runtime)
is SysV's: masks change only what callers assume. Indirect and external
calls keep SysV's whole caller-saved set. As LLVM's -enable-ipra.

**Recursive components.** Their masks cannot come from their own
allocation. Instead a component preserves, besides SysV's callee-saved
registers, the argument registers every call within it passes the caller's
own incoming argument in unchanged (or nothing in), that no member returns
a result in and that no returning call of a member clobbers
(`preserved_args`). Members are allocated with those registers callee-saved
and preferred last (`preserving`), so a member that writes one saves it;
callers inside the component then keep pass-through arguments (bintrees'
pool and tops pointers, tree's key and pool) where they arrived across the
recursive call, with no push, pop or move. A preserved register some
member still writes (a temporary, or a fixed def such as imul's rdx) would
cost a push and a pop on every call, so it is dropped and the members
allocated again, at most four times. The component's mask is SysV's
caller-saved set less the registers left. (A guessed mask widened to a
fixpoint was tried first: every member's own temporaries land in caller-
saved registers, so it converged to SysV's set and changed nothing.)

**Argument homes.** A pass-through argument whose SysV register some
member writes (interp's eval computes `% 1000003` with imul, which writes
rdx) would be saved and moved at every call. When every member is only
called directly (not named `gs_`, never a `sym_addr`; `called_only`), such
arguments arrive in callee-saved registers instead (`home_args`): arguments
are grouped by the value they carry around the component (a call passing
the caller's own argument joins the two), a group some call passes
anything else as, or holding two arguments of one member, stays, and each
other group gets one of r12, r13, r14, r15, rbx. `rehome` rewrites the
Fixed registers of the members' args instructions and of every direct call
and tail call into them after isel; the component is then settled again.
Members never write a home (the value is the same throughout), so it is
neither saved nor moved; a caller outside the component puts the argument
there. Homes for arguments that stay put anyway made callers worse
(bintrees +3.8%), so only groups whose SysV registers are not preserved
move. icount per op: calc -14.4%, interp -9.2%, sexp -3.5%, tree -1.0%,
bintrees unchanged.

**What saving needs (ra).** `ra::dead_end`: a cold block ending in a Ret
(a trap) never returns, so callee-saved registers written there or on edges
into it are not saved (gs_ovf's arguments no longer force pushes of rdi,
rsi, rdx); `ra::arrives`: the entry's Fixed argument defs write nothing.
Both apply to ion's `callee_saved` and to ra::check's check of it.

**Validation.** ra::check runs on each allocation against the function's
own Target (with its preserved registers callee-saved) and narrowed
clobbers. After allocation each function's mask is re-derived from its code
and its callees' final masks; a function clobbering more than its callers
were told, or calling something that clobbers a register it preserves,
aborts the build.

**Measured** (icount per op, base 308e89a95): non-recursive masks alone
changed no benchmark row (hot callees are inlined or recursive); preserved
arguments: bintrees 2362024 to 2049624 (-13.2%), tree 708246 to 655391
(-7.5%), interp 294460 to 287901 (-2.2%), calc 4302.7 to 4188.0 (-2.7%);
sexp unchanged. Keeping written preserved registers (saving them in the
callee) instead was worse: calc +1.9%.

**Tops by value** (be/opt/tops_args.honk, a module step after the
functions' pipelines, then a tidy of the functions it changed: mem2reg,
fold and dce, cse, dead slots). A function only the module's own code calls
directly (not `gs_*`, no `sym_addr`, no return_call either way), with one
Tops parameter used only as the address of its 8-byte word and as a call
argument, at most one result and fewer than six integer parameters (the top
must arrive in a register), takes the word's value as an extra last
argument and returns its final value as an extra last result. In its body
the word lives in a cache slot: its loads and stores at p use the cache; a
call passing p on to such a function passes and takes the cache; anything
that could reach the word another way synchronizes with memory: other
calls (publish, then reload), loads and stores through addresses not made
from a top, a stack slot or the header parameter's 16 bytes (publish;
stores reload after), and, in a module where a failed check can be
handled (a catch region, a contained worker or child run, a stack
budget), traps and stack checks (publish only: the handler's code may
read the word). Elsewhere a failure ends the process, so they need none;
together with stack checks made by the guard fault (be/x64/stkguard.honk)
that leaves bintrees' make no store of its top at all. Callers passing any other
pointer load the word before the call and store the returned top after it.
The validator re-derives each call's top and its store, each return's
cache, and the publication before each access that could reach the word.
Medians of 11 interleaved runs against main: bintrees 0.855, interp 0.966,
calc 0.982, sexp 0.996, tree 1.023 (build's returned top lives across a
`mul` that clobbers rdx and is spilled; results in other registers would
fix it).

**Next, in order of measured promise.**

1. *No alignment padding* where no SysV call follows: a function whose
   subtree (outside dead ends) calls only such functions, has no vector
   code and no 16-aligned stack slot needs no 16-byte frame; dead-end calls
   into the C runtime (gs_ovf, gs_stack_check_fail) realign rsp first.
   Built and measured (bintrees -2.7%, calc -1.5%, interp -0.6%), held for
   docs/findings/stack-budget-test-frame-size.md: a test expects 1000
   activations not to fit 4 KiB. The `/ {Foreign}` row, lowered to a
   function-level fact at L1 to L2, would say where external calls are
   reachable, cross-checked against the call-graph summary.
2. *Per-callee argument and result registers* beyond recursive
   components' pass-through arguments: from where a callee's own
   allocation wants them (the entry shuffles), and results in more than
   rax and rdx.
3. *A publication only on a stack check's failure path*, for modules
   where a failure can be handled: there tops by value still store the top
   before every stack check.
