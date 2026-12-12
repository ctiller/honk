import Honk
import Kernel
import X64m
import X64enc
import Step
import MovRR
import Disp
/-!
A store and a load through a base register: what `honkc`'s encoder writes
for `mov [b + disp], r` and `mov r, [b + disp]` (`x64::mov_mr` and
`mov_rm` with `Mem.Base`, honkc/be/x64/x64_enc.honk), run by the machine
model, writes the register to memory through `x64m::write_mem`, or reads
it through `x64m::read_mem`, and passes the instruction (`mov_mr_stores`,
`mov_rm_loads`).

The claims are for every integer width, every pair of registers, every
displacement that fits 32 bits (the encoder takes no other), and every
machine that takes a step and has the bytes at its `rip`.

The displacement is not known, so three things differ from `MovRR.lean`.
The encoder chooses among three forms by it (none, a byte, four bytes),
and its tests are rewritten from the hypotheses before the kernel runs the
rest (`mov_mr_bytes8`, `mov_mr_bytes32`). The window holds unknown bytes,
which the kernel carries through the decoder (`mov_mr_runs8`,
`mov_mr_runs32`). And lemmas about bit vectors say the decoder makes the
displacement of those bytes (`Disp.lean`). What `x64m::read_mem` and
`write_mem` do to a machine's memory is not unfolded here.
-/
namespace Proofs
open Honk

/-- `x64::mov_mr` on an empty buffer: register `r`, at width `t`, to the memory at register `b` plus `disp`. -/
def movMR (t : x64.Ty) (b r : Fin 16) (disp : I 64) : M x64.Code :=
  x64.mov_mr {} t (x64.Mem.Base (gpr b) disp) (gpr r)

/-- The bytes of a store with a one-byte displacement: those of the same store with displacement 1,
the last replaced. -/
def store8 (t : x64.Ty) (b r : Fin 16) (x : U 8) : List (U 8) := (bytesOf (movMR t b r (I.lit 64 1))).dropLast ++ [x]

/-- The size in bytes of a width, as `machine/x64` counts it. -/
def sizeOf : x64.Ty → I 64
  | .I8 => I.lit 64 1
  | .I16 => I.lit 64 2
  | .I32 => I.lit 64 4
  | _ => I.lit 64 8

/-- A store of register `r` to the memory at `a`, in the model's words. -/
def stored (t : x64.Ty) (r : Fin 16) (a : x64m.Addr) (len : Nat) (m : x64m.Machine) : M x64m.Machine := do
  let v ← x64m.get_reg m (I.lit 64 r.val) (sizeOf t) true
  let (ok, m1) ← x64m.write_rm m a (sizeOf t) true (U.add m.rip (U.lit 64 len)) v
  if !ok then pure m1 else pure { m1 with rip := U.add m.rip (U.lit 64 len) }

/-- With a displacement that is not zero and fits a byte, `x64::mov_mr` writes `store8`. -/
theorem mov_mr_bytes8 (t : x64.Ty) (ht : gprWidth t) : ∀ (b r : Fin 16) (disp : I 64),
    x64.fits8 disp = .ok true → x64.fits_i32 disp = .ok true → (disp == I.lit 64 0) = false →
    movMR t b r disp = .ok { bytes := ⟨store8 t b r (low8 disp)⟩ } := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  (intro b r disp h8 h32 hz
   simp only [movMR, x64.mov_mr, x64.enc_rm, x64.amode, x64.mem_ok, x64.disp_mode, h8, h32, hz]
   revert b r
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   kernel_rfl)

/-- By running: `store8` with any last byte decodes, and what it decodes to, executed on any
machine, is the store. -/
theorem mov_mr_runs8 (t : x64.Ty) (ht : gprWidth t) :
    ∀ (b r : Fin 16) (x : U 8) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    decodes (fetchOf base (store8 t b r x) tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base (store8 t b r x) tl otl h ho)) =
      stored t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := disp8Of x }
        (store8 t b r x).length m := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

/-- What `x64m::get_reg` gives of a register at a width (with a REX prefix, or outside spl..dil). -/
def lowBits : x64.Ty → U 64 → U 64
  | .I8, x => U.and x (U.lit 64 0xff)
  | .I16, x => U.and x (U.lit 64 0xffff)
  | .I32, x => U.and x (U.lit 64 0xffffffff)
  | _, x => x

/-- The store: the low `t` bits of register `r` written by `x64m::write_mem` at register `b` plus
`disp`; where the write succeeds, `rip` passes the instruction; nothing else differs. -/
def storeMem (t : x64.Ty) (b r : Fin 16) (disp : I 64) (len : Nat) (m : x64m.Machine) : M x64m.Machine := do
  let (ok, m1) ← x64m.write_mem m (U.add (I.wrapU 64 disp) m.regs[b]) (sizeOf t) (lowBits t m.regs[r])
  if !ok then pure m1 else pure { m1 with rip := U.add m.rip (U.lit 64 len) }

theorem get_reg_low (t : x64.Ty) (ht : gprWidth t) : ∀ (r : Fin 16) (m : x64m.Machine),
    x64m.get_reg m (I.lit 64 r.val) (sizeOf t) true = .ok (lowBits t m.regs[r]) := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> (intro m; kernel_rfl)

theorem base_addr : ∀ (b : Fin 16) (d : I 64) (m : x64m.Machine) (next : U 64),
    x64m.effective_addr m { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := d } next =
      .ok (U.add (I.wrapU 64 d) m.regs[b]) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> (intro d m next; kernel_rfl)

theorem write_rm_mem (m : x64m.Machine) (a : x64m.Addr) (h : a.is_mem = true) (size : I 64) (rex : Bool)
    (next v : U 64) :
    x64m.write_rm m a size rex next v = (do
      let addr ← x64m.effective_addr m a next
      x64m.write_mem m addr size v) := by
  unfold x64m.write_rm
  simp [h]

theorem stored_store (t : x64.Ty) (ht : gprWidth t) (b r : Fin 16) (d : I 64) (len : Nat) (m : x64m.Machine) :
    stored t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := d } len m =
      storeMem t b r d len m := by
  unfold stored storeMem
  rw [get_reg_low t ht r m]
  simp only [ok_bind]
  rw [write_rm_mem m { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := d } rfl, base_addr b d m]
  simp only [ok_bind]

/-- For every width `t` of a general register, registers `b` and `r`, displacement `disp` that
is not zero and fits a byte, and machine `m` that takes a step and has at its `rip` the bytes
`x64::mov_mr` writes for the store: one `x64m::step` is `storeMem`: the low `t` bits of `r`
written by `x64m::write_mem` at `b` plus `disp`, `rip` past the instruction where the write
succeeds, one unit of fuel spent, and nothing else. -/
theorem mov_mr_stores8 (t : x64.Ty) (ht : gprWidth t) (b r : Fin 16) (disp : I 64)
    (h8 : x64.fits8 disp = .ok true) (h32 : x64.fits_i32 disp = .ok true) (hz : (disp == I.lit 64 0) = false)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movMR t b r disp))) :
    succeeds (movMR t b r disp) = true ∧
    x64m.step m = storeMem t b r disp (bytesOf (movMR t b r disp)).length (spent m) := by
  have hb := mov_mr_bytes8 t ht b r disp h8 h32 hz
  have hbytes : bytesOf (movMR t b r disp) = store8 t b r (low8 disp) := by rw [hb]; rfl
  refine ⟨by rw [hb]; rfl, ?_⟩
  rw [hbytes] at hc ⊢
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨hd, hx⟩ := mov_mr_runs8 t ht b r (low8 disp) (spent m) m.rip tl otl h ho
  rw [step_decoded m _ hs hw hd, hx, disp8_low8 disp h8, stored_store t ht]

/-- By running: a store with displacement zero decodes, and is the store. (Where the base is rbp or
r13 the encoder writes a displacement byte of zero; the decoder reads it as zero.) -/
theorem mov_mr_runs0 (t : x64.Ty) (ht : gprWidth t) :
    ∀ (b r : Fin 16) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    succeeds (movMR t b r (I.lit 64 0)) = true ∧
    decodes (fetchOf base (bytesOf (movMR t b r (I.lit 64 0))) tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base (bytesOf (movMR t b r (I.lit 64 0))) tl otl h ho)) =
      stored t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := I.lit 64 0 }
        (bytesOf (movMR t b r (I.lit 64 0))).length m := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro m base tl otl h ho; refine ⟨?_, ?_, ?_⟩ <;> kernel_rfl)

/-- The store with displacement zero. -/
theorem mov_mr_stores0 (t : x64.Ty) (ht : gprWidth t) (b r : Fin 16)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movMR t b r (I.lit 64 0)))) :
    succeeds (movMR t b r (I.lit 64 0)) = true ∧
    x64m.step m = storeMem t b r (I.lit 64 0) (bytesOf (movMR t b r (I.lit 64 0))).length (spent m) := by
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨he, hd, hx⟩ := mov_mr_runs0 t ht b r (spent m) m.rip tl otl h ho
  exact ⟨he, by rw [step_decoded m _ hs hw hd, hx, stored_store t ht]⟩

/-- `x64::mov_rm` on an empty buffer: the memory at register `b` plus `disp`, at width `t`, to register `r`. -/
def movRM (t : x64.Ty) (r b : Fin 16) (disp : I 64) : M x64.Code :=
  x64.mov_rm {} t (gpr r) (x64.Mem.Base (gpr b) disp)

/-- The bytes of a load with a one-byte displacement: those of the same load with displacement 1,
the last replaced. -/
def load8 (t : x64.Ty) (r b : Fin 16) (x : U 8) : List (U 8) := (bytesOf (movRM t r b (I.lit 64 1))).dropLast ++ [x]

/-- A load of the memory at `a` into register `r`, in the model's words. -/
def loaded (t : x64.Ty) (r : Fin 16) (a : x64m.Addr) (len : Nat) (m : x64m.Machine) : M x64m.Machine := do
  let (v, ok, m1) ← x64m.read_rm m a (sizeOf t) true (U.add m.rip (U.lit 64 len))
  if !ok then pure m1 else do
    let m2 ← x64m.set_reg m1 (I.lit 64 r.val) (sizeOf t) true v
    pure { m2 with rip := U.add m.rip (U.lit 64 len) }

theorem mov_rm_bytes8 (t : x64.Ty) (ht : gprWidth t) : ∀ (r b : Fin 16) (disp : I 64),
    x64.fits8 disp = .ok true → x64.fits_i32 disp = .ok true → (disp == I.lit 64 0) = false →
    movRM t r b disp = .ok { bytes := ⟨load8 t r b (low8 disp)⟩ } := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  (intro r b disp h8 h32 hz
   simp only [movRM, x64.mov_rm, x64.enc_rm, x64.amode, x64.mem_ok, x64.disp_mode, h8, h32, hz]
   revert r b
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   kernel_rfl)

theorem mov_rm_runs8 (t : x64.Ty) (ht : gprWidth t) :
    ∀ (r b : Fin 16) (x : U 8) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    decodes (fetchOf base (load8 t r b x) tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base (load8 t r b x) tl otl h ho)) =
      loaded t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := disp8Of x }
        (load8 t r b x).length m := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

/-- What `x64m::set_reg` leaves in a register that held `old`, given `v`, at a width. -/
def writeLow : x64.Ty → U 64 → U 64 → U 64
  | .I8, old, v => U.or (U.and old (U.lit 64 0xffffffffffffff00)) (U.and v (U.lit 64 0xff))
  | .I16, old, v => U.or (U.and old (U.lit 64 0xffffffffffff0000)) (U.and v (U.lit 64 0xffff))
  | .I32, _, v => U.and v (U.lit 64 0xffffffff)
  | _, _, v => v

theorem set_reg_low (t : x64.Ty) (ht : gprWidth t) : ∀ (r : Fin 16) (m : x64m.Machine) (v : U 64),
    x64m.set_reg m (I.lit 64 r.val) (sizeOf t) true v = .ok { m with regs := m.regs.set r (writeLow t m.regs[r] v) } := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> (intro m v; kernel_rfl)

theorem read_rm_mem (m : x64m.Machine) (a : x64m.Addr) (h : a.is_mem = true) (size : I 64) (rex : Bool)
    (next : U 64) :
    x64m.read_rm m a size rex next = (do
      let addr ← x64m.effective_addr m a next
      x64m.read_mem m addr size) := by
  unfold x64m.read_rm
  simp [h]

/-- The load: `x64m::read_mem` at register `b` plus `disp`; where the read succeeds, register `r`
takes the value at width `t` and `rip` passes the instruction; nothing else differs. -/
def loadMem (t : x64.Ty) (r b : Fin 16) (disp : I 64) (len : Nat) (m : x64m.Machine) : M x64m.Machine := do
  let (v, ok, m1) ← x64m.read_mem m (U.add (I.wrapU 64 disp) m.regs[b]) (sizeOf t)
  if !ok then pure m1
  else pure { m1 with regs := m1.regs.set r (writeLow t m1.regs[r] v), rip := U.add m.rip (U.lit 64 len) }

theorem loaded_load (t : x64.Ty) (ht : gprWidth t) (r b : Fin 16) (d : I 64) (len : Nat) (m : x64m.Machine) :
    loaded t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := d } len m =
      loadMem t r b d len m := by
  unfold loaded loadMem
  rw [read_rm_mem m { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := d } rfl, base_addr b d m]
  simp only [ok_bind, set_reg_low t ht]

/-- For every width `t` of a general register, registers `r` and `b`, displacement `disp` that
is not zero and fits a byte, and machine `m` that takes a step and has at its `rip` the bytes
`x64::mov_rm` writes for the load: one `x64m::step` is `loadMem`: `x64m::read_mem` at `b` plus
`disp`, and where the read succeeds `r` takes the value at width `t` and `rip` passes the
instruction; one unit of fuel is spent, and nothing else differs. -/
theorem mov_rm_loads8 (t : x64.Ty) (ht : gprWidth t) (r b : Fin 16) (disp : I 64)
    (h8 : x64.fits8 disp = .ok true) (h32 : x64.fits_i32 disp = .ok true) (hz : (disp == I.lit 64 0) = false)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movRM t r b disp))) :
    succeeds (movRM t r b disp) = true ∧
    x64m.step m = loadMem t r b disp (bytesOf (movRM t r b disp)).length (spent m) := by
  have hb := mov_rm_bytes8 t ht r b disp h8 h32 hz
  have hbytes : bytesOf (movRM t r b disp) = load8 t r b (low8 disp) := by rw [hb]; rfl
  refine ⟨by rw [hb]; rfl, ?_⟩
  rw [hbytes] at hc ⊢
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨hd, hx⟩ := mov_rm_runs8 t ht r b (low8 disp) (spent m) m.rip tl otl h ho
  rw [step_decoded m _ hs hw hd, hx, disp8_low8 disp h8, loaded_load t ht]

/-- By running: a load with displacement zero decodes, and is the load. -/
theorem mov_rm_runs0 (t : x64.Ty) (ht : gprWidth t) :
    ∀ (r b : Fin 16) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    succeeds (movRM t r b (I.lit 64 0)) = true ∧
    decodes (fetchOf base (bytesOf (movRM t r b (I.lit 64 0))) tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base (bytesOf (movRM t r b (I.lit 64 0))) tl otl h ho)) =
      loaded t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := I.lit 64 0 }
        (bytesOf (movRM t r b (I.lit 64 0))).length m := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro m base tl otl h ho; refine ⟨?_, ?_, ?_⟩ <;> kernel_rfl)

/-- The load with displacement zero. -/
theorem mov_rm_loads0 (t : x64.Ty) (ht : gprWidth t) (r b : Fin 16)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movRM t r b (I.lit 64 0)))) :
    succeeds (movRM t r b (I.lit 64 0)) = true ∧
    x64m.step m = loadMem t r b (I.lit 64 0) (bytesOf (movRM t r b (I.lit 64 0))).length (spent m) := by
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨he, hd, hx⟩ := mov_rm_runs0 t ht r b (spent m) m.rip tl otl h ho
  exact ⟨he, by rw [step_decoded m _ hs hw hd, hx, loaded_load t ht]⟩

/-- The bytes of a store with a four-byte displacement: those of the same store with displacement
1000, the last four replaced. -/
def store32 (t : x64.Ty) (b r : Fin 16) (x0 x1 x2 x3 : U 8) : List (U 8) :=
  (bytesOf (movMR t b r (I.lit 64 1000))).take ((bytesOf (movMR t b r (I.lit 64 1000))).length - 4) ++ [x0, x1, x2, x3]

theorem mov_mr_bytes32 (t : x64.Ty) (ht : gprWidth t) : ∀ (b r : Fin 16) (disp : I 64),
    x64.fits8 disp = .ok false → x64.fits_i32 disp = .ok true → (disp == I.lit 64 0) = false →
    movMR t b r disp = .ok { bytes := ⟨store32 t b r (low8 disp) (low8 (I.shr disp (I.lit 64 8)))
      (low8 (I.shr disp (I.lit 64 16))) (low8 (I.shr (I.shr disp (I.lit 64 16)) (I.lit 64 8)))⟩ } := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  (intro b r disp h8 h32 hz
   simp only [movMR, x64.mov_mr, x64.enc_rm, x64.amode, x64.mem_ok, x64.disp_mode, h8, h32, hz]
   revert b r
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   kernel_rfl)

theorem mov_mr_runs32 (t : x64.Ty) (ht : gprWidth t) :
    ∀ (b r : Fin 16) (x0 x1 x2 x3 : U 8) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    decodes (fetchOf base (store32 t b r x0 x1 x2 x3) tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base (store32 t b r x0 x1 x2 x3) tl otl h ho)) =
      stored t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := disp32Of x0 x1 x2 x3 }
        (store32 t b r x0 x1 x2 x3).length m := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 x2 x3 m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

/-- The store with a displacement that does not fit a byte and fits 32 bits. -/
theorem mov_mr_stores32 (t : x64.Ty) (ht : gprWidth t) (b r : Fin 16) (disp : I 64)
    (h8 : x64.fits8 disp = .ok false) (h32 : x64.fits_i32 disp = .ok true) (hz : (disp == I.lit 64 0) = false)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movMR t b r disp))) :
    succeeds (movMR t b r disp) = true ∧
    x64m.step m = storeMem t b r disp (bytesOf (movMR t b r disp)).length (spent m) := by
  have hb := mov_mr_bytes32 t ht b r disp h8 h32 hz
  have hbytes : bytesOf (movMR t b r disp) = store32 t b r (low8 disp) (low8 (I.shr disp (I.lit 64 8)))
      (low8 (I.shr disp (I.lit 64 16))) (low8 (I.shr (I.shr disp (I.lit 64 16)) (I.lit 64 8))) := by rw [hb]; rfl
  refine ⟨by rw [hb]; rfl, ?_⟩
  rw [hbytes] at hc ⊢
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨hd, hx⟩ := mov_mr_runs32 t ht b r _ _ _ _ (spent m) m.rip tl otl h ho
  rw [step_decoded m _ hs hw hd, hx, disp32_bytes disp h32, stored_store t ht]

/-- The bytes of a load with a four-byte displacement: those of the same load with displacement
1000, the last four replaced. -/
def load32 (t : x64.Ty) (r b : Fin 16) (x0 x1 x2 x3 : U 8) : List (U 8) :=
  (bytesOf (movRM t r b (I.lit 64 1000))).take ((bytesOf (movRM t r b (I.lit 64 1000))).length - 4) ++ [x0, x1, x2, x3]

theorem mov_rm_bytes32 (t : x64.Ty) (ht : gprWidth t) : ∀ (r b : Fin 16) (disp : I 64),
    x64.fits8 disp = .ok false → x64.fits_i32 disp = .ok true → (disp == I.lit 64 0) = false →
    movRM t r b disp = .ok { bytes := ⟨load32 t r b (low8 disp) (low8 (I.shr disp (I.lit 64 8)))
      (low8 (I.shr disp (I.lit 64 16))) (low8 (I.shr (I.shr disp (I.lit 64 16)) (I.lit 64 8)))⟩ } := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  (intro r b disp h8 h32 hz
   simp only [movRM, x64.mov_rm, x64.enc_rm, x64.amode, x64.mem_ok, x64.disp_mode, h8, h32, hz]
   revert r b
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   kernel_rfl)

theorem mov_rm_runs32 (t : x64.Ty) (ht : gprWidth t) :
    ∀ (r b : Fin 16) (x0 x1 x2 x3 : U 8) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    decodes (fetchOf base (load32 t r b x0 x1 x2 x3) tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base (load32 t r b x0 x1 x2 x3) tl otl h ho)) =
      loaded t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := disp32Of x0 x1 x2 x3 }
        (load32 t r b x0 x1 x2 x3).length m := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 x2 x3 m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

/-- The load with a displacement that does not fit a byte and fits 32 bits. -/
theorem mov_rm_loads32 (t : x64.Ty) (ht : gprWidth t) (r b : Fin 16) (disp : I 64)
    (h8 : x64.fits8 disp = .ok false) (h32 : x64.fits_i32 disp = .ok true) (hz : (disp == I.lit 64 0) = false)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movRM t r b disp))) :
    succeeds (movRM t r b disp) = true ∧
    x64m.step m = loadMem t r b disp (bytesOf (movRM t r b disp)).length (spent m) := by
  have hb := mov_rm_bytes32 t ht r b disp h8 h32 hz
  have hbytes : bytesOf (movRM t r b disp) = load32 t r b (low8 disp) (low8 (I.shr disp (I.lit 64 8)))
      (low8 (I.shr disp (I.lit 64 16))) (low8 (I.shr (I.shr disp (I.lit 64 16)) (I.lit 64 8))) := by rw [hb]; rfl
  refine ⟨by rw [hb]; rfl, ?_⟩
  rw [hbytes] at hc ⊢
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨hd, hx⟩ := mov_rm_runs32 t ht r b _ _ _ _ (spent m) m.rip tl otl h ho
  rw [step_decoded m _ hs hw hd, hx, disp32_bytes disp h32, loaded_load t ht]

theorem fits8_cases (disp : I 64) : x64.fits8 disp = .ok true ∨ x64.fits8 disp = .ok false := by
  have e : x64.fits8 disp = .ok (I.le (I.lit 64 (-128)) disp && I.le disp (I.lit 64 127)) := rfl
  rw [e]
  cases (I.le (I.lit 64 (-128)) disp && I.le disp (I.lit 64 127)) <;> simp

/-- For every width `t` of a general register, registers `b` and `r`, displacement `disp` that
fits 32 bits, and machine `m` that takes a step and has at its `rip` the bytes `x64::mov_mr`
writes for `mov [b + disp], r`: the encoder succeeds, and one `x64m::step` is `storeMem`: the low
`t` bits of `r` written by `x64m::write_mem` at `b` plus `disp`, `rip` past the instruction where
the write succeeds, one unit of fuel spent, and nothing else. -/
theorem mov_mr_stores (t : x64.Ty) (ht : gprWidth t) (b r : Fin 16) (disp : I 64)
    (h32 : x64.fits_i32 disp = .ok true)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movMR t b r disp))) :
    succeeds (movMR t b r disp) = true ∧
    x64m.step m = storeMem t b r disp (bytesOf (movMR t b r disp)).length (spent m) := by
  by_cases hz : disp = I.lit 64 0
  · subst hz
    exact mov_mr_stores0 t ht b r m hs hc
  · have hz' : (disp == I.lit 64 0) = false := beq_eq_false_iff_ne.mpr hz
    rcases fits8_cases disp with h8 | h8
    · exact mov_mr_stores8 t ht b r disp h8 h32 hz' m hs hc
    · exact mov_mr_stores32 t ht b r disp h8 h32 hz' m hs hc

/-- The same for the load `mov r, [b + disp]` that `x64::mov_rm` writes: one `x64m::step` is
`loadMem`: `x64m::read_mem` at `b` plus `disp`, and where the read succeeds `r` takes the value at
width `t` and `rip` passes the instruction; one unit of fuel is spent, and nothing else differs. -/
theorem mov_rm_loads (t : x64.Ty) (ht : gprWidth t) (r b : Fin 16) (disp : I 64)
    (h32 : x64.fits_i32 disp = .ok true)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movRM t r b disp))) :
    succeeds (movRM t r b disp) = true ∧
    x64m.step m = loadMem t r b disp (bytesOf (movRM t r b disp)).length (spent m) := by
  by_cases hz : disp = I.lit 64 0
  · subst hz
    exact mov_rm_loads0 t ht r b m hs hc
  · have hz' : (disp == I.lit 64 0) = false := beq_eq_false_iff_ne.mpr hz
    rcases fits8_cases disp with h8 | h8
    · exact mov_rm_loads8 t ht r b disp h8 h32 hz' m hs hc
    · exact mov_rm_loads32 t ht r b disp h8 h32 hz' m hs hc

end Proofs

#print axioms Proofs.mov_mr_stores
#print axioms Proofs.mov_rm_loads
