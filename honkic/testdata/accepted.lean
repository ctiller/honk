import Honk

namespace «t»

set_option linter.unusedVariables false

def «LIMIT» : (Honk.I 64) := (Honk.I.lit 64 (16))

def «BIG» : (Honk.U 64) := (Honk.U.lit 64 18446744073709551615)

def «NEWLINE» : (Honk.U 8) := (Honk.U.lit 8 10)

def «LOW» : (Honk.I 8) := (Honk.I.lit 8 (-128))

def «MASK» : (Honk.U 8) := (Honk.U.not (Honk.U.lit 8 0))

def «TABLE» : (Vector (Honk.U 8) 4) := (#v[(Honk.U.lit 8 1), (Honk.U.lit 8 2), (Honk.U.lit 8 97), «NEWLINE»] : (Vector (Honk.U 8) 4))

def «ZEROS» : (Vector (Honk.I 64) 16) := (Vector.replicate 16 (Honk.I.lit 64 (0)))

inductive «Color» where
  | «Red»
  | «Green»
  | «end»
  deriving DecidableEq, Repr, Inhabited

structure «Pair» where
  «a» : (Honk.I 64)
  «b» : (Honk.I 64) := (Honk.I.lit 64 (2))
  deriving DecidableEq, Repr, Inhabited

inductive «Shape» where
  | «Dot»
  | «Round» («r» : (Honk.I 64))
  | «Flat» («w» : (Honk.I 64)) («open» : «Pair»)
  deriving DecidableEq, Repr, Inhabited

structure «State» where
  «regs» : (Vector (Honk.U 64) 4) := (Vector.replicate 4 (Honk.U.lit 64 0))
  «mem» : (Array (Honk.U 8))
  «log» : (Array «Pair») := (#[] : (Array «Pair»))
  «at» : (Honk.I 64) := (Honk.I.lit 64 (-1))
  «color» : «Color» := «Color».«Green»
  «pair» : «Pair» := ({ «a» := (Honk.I.lit 64 (1)), «b» := (Honk.I.lit 64 (2)) } : «Pair»)
  «shape» : «Shape» := «Shape».«Dot»
  «on» : Bool := true
  deriving DecidableEq, Repr, Inhabited

def «have» : (Honk.I 64) := (Honk.I.lit 64 (5))

def «from» : (Honk.I 64) := (Honk.I.lit 64 (7))

structure «Words» where
  «have_» : (Honk.I 64)
  «b» : (Honk.I 64) := «have»
  «forall» : (Honk.I 64) := (Honk.I.lit 64 (2))
  deriving DecidableEq, Repr, Inhabited

structure «Nest» where
  «from_» : (Honk.I 64)
  «q» : «Pair» := ({ «a» := «from», «b» := (Honk.I.lit 64 (2)) } : «Pair»)
  deriving DecidableEq, Repr, Inhabited

inductive «fun» where
  | «at»
  | «end»
  deriving DecidableEq, Repr, Inhabited

def «signed» («x» : (Honk.I 64)) («y» : (Honk.I 32)) : Honk.M (Honk.I 64) := do
  let t_3 ← Honk.I.add «x» (Honk.I.widen 64 «y»)
  let t_4 ← Honk.I.sub «x» (Honk.I.lit 64 (1))
  let t_5 ← Honk.I.mul t_3 t_4
  let t_6 ← Honk.I.div t_5 (Honk.I.widen 64 «y»)
  let t_7 ← Honk.I.rem t_6 (Honk.I.lit 64 (7))
  return t_7

def «unsigned» («x» : (Honk.U 32)) («y» : (Honk.U 64)) : Honk.M (Honk.U 64) := do
  let t_3 ← Honk.U.div (Honk.U.mul (Honk.U.add (Honk.U.widen 64 «x») «y») (Honk.U.sub «y» (Honk.U.lit 64 1))) «y»
  let t_4 ← Honk.U.rem t_3 (Honk.U.lit 64 7)
  return (Honk.U.or (Honk.U.and t_4 (Honk.U.lit 64 255)) (Honk.U.xor (Honk.U.widen 64 «x») (Honk.U.not «y»)))

def «shifts» («x» : (Honk.U 64)) («n» : (Honk.U 64)) : Honk.M (Honk.U 64) := do
  return (Honk.U.or (Honk.U.shl (Honk.U.lit 64 1) «n») (Honk.U.shr «x» (Honk.U.lit 64 3)))

def «negated» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let t_2 ← Honk.I.neg «x»
  let t_3 ← Honk.I.add t_2 (Honk.I.lit 64 (-3))
  let t_4 ← Honk.I.add t_3 (Honk.I.lit 64 (0))
  return t_4

def «compared» («x» : (Honk.U 8)) («y» : (Honk.I 64)) : Honk.M Bool := do
  return ((((Honk.I.lt (Honk.U.widenI 64 «x») «y») && (Honk.U.le «x» (Honk.U.lit 8 3))) || ((Honk.I.lt (Honk.I.lit 64 (4)) «y») && (Honk.I.le «y» (Honk.I.lit 64 (5))))) || ((((Honk.U.widenI 64 «x») == «y») && («x» != (Honk.U.lit 8 2))) && (!(Honk.I.lt «y» (Honk.I.lit 64 (0))))))

def «converted» («x» : (Honk.I 64)) («y» : (Honk.U 8)) : Honk.M ((Honk.I 32) × (Honk.U 64) × (Honk.I 64) × (Honk.U 16)) := do
  let t_3 ← Honk.I.toI 32 «x»
  return (t_3, (Honk.I.wrapU 64 «x»), (Honk.U.widenI 64 «y»), (Honk.U.lit 16 3))

def «widened» («y» : (Honk.U 8)) : Honk.M (Honk.I 64) := do
  let mut «z» : (Honk.U 32) := (Honk.U.widen 32 «y»)
  let mut «sum» : (Honk.I 64) := (Honk.U.widenI 64 «z»)
  let t_4 ← Honk.I.add «sum» (Honk.U.widenI 64 «y»)
  «sum» := t_4
  return «sum»

def «constants»  : Honk.M (Honk.U 64) := do
  let mut «small» : (Honk.I 64) := (Honk.I.lit 64 (3))
  let mut «large» : (Honk.U 64) := (Honk.U.lit 64 9223372036854775808)
  return (Honk.U.add (Honk.U.add «large» (Honk.U.lit 64 1)) (Honk.U.mul (Honk.U.lit 64 2) (Honk.U.lit 64 3)))

def «arrays» («xs» : (Array (Honk.U 8))) («ys» : (Vector (Honk.I 64) 4)) : Honk.M (Honk.I 64) := do
  let mut «n» : (Array (Honk.U 8)) := (#[] : (Array (Honk.U 8)))
  let mut «z» : (Array (Honk.U 8)) := (Array.replicate (Honk.I.lit 64 (3)).bv.toNat (Honk.U.lit 8 0))
  let t_5 ← Honk.idxV «ys» (Honk.I.lit 64 (0))
  let mut «one» : (Vector (Honk.I 64) 1) := (#v[t_5] : (Vector (Honk.I 64) 1))
  let t_7 ← Honk.I.sub (Honk.I.lit 64 (4)) (Honk.I.lit 64 (1))
  let t_8 ← Honk.idxV «ys» t_7
  let t_9 ← Honk.I.add t_8 (Honk.lenA «xs»)
  return t_9

def «first» («xs» : (Array (Honk.U 8))) : Honk.M (Honk.U 8) := do
  let t_2 ← Honk.idxA «xs» (Honk.I.lit 64 (0))
  return t_2

def «slices» («xs» : (Array (Honk.U 8))) («ys» : (Vector (Honk.U 8) 4)) : Honk.M ((Honk.U 8) × (Honk.U 8) × (Honk.U 8) × (Honk.U 8)) := do
  let r_3 ← «first» «xs»
  let t_4 ← Honk.sliceA «ys».toArray (Honk.I.lit 64 (0)) (Honk.I.lit 64 (2))
  let r_5 ← «first» t_4
  let t_6 ← Honk.sliceA «xs» (Honk.I.lit 64 (1)) (Honk.I.lit 64 (2))
  let r_7 ← «first» t_6
  let r_8 ← «first» «ys».toArray
  return (r_3, r_5, r_7, r_8)

def «structs» («p» : «Pair») («s» : «State») : Honk.M («Pair» × Bool) := do
  return (({ «b» := «p».«a», «a» := «s».«pair».«b» } : «Pair»), ((«p» == «s».«pair») && («s».«color» == «Color».«end»)))

def «variants» («x» : (Honk.I 64)) («p» : «Pair») : Honk.M («Shape» × «Shape») := do
  return ((«Shape».«Flat» «x» «p»), «Shape».«Dot»)

def «chosen» («c» : Bool) («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «pure» : (Honk.I 64) := (if «c» then «x» else (if (Honk.I.lt (Honk.I.lit 64 (3)) «x») then (Honk.I.lit 64 (2)) else (Honk.I.lit 64 (3))))
  let mut v_7 : (Honk.I 64) := default
  if «c» then
    let t_4 ← Honk.I.add «x» (Honk.I.lit 64 (1))
    let mut «y» : (Honk.I 64) := t_4
    let t_6 ← Honk.I.mul «y» (Honk.I.lit 64 (2))
    v_7 := t_6
  else
    v_7 := «pure»
  return v_7

def «mixed» («c» : Bool) («x» : (Honk.U 8)) : Honk.M (Honk.I 64) := do
  return (if «c» then (Honk.U.widenI 64 «x») else (Honk.I.lit 64 (30)))

def «matched» («s» : «Shape») («c» : «Color») : Honk.M (Honk.I 64) := do
  let mut «n» : (Honk.I 64) := (match «c» with | .«Red» | .«end» => (Honk.I.lit 64 (1)) | .«Green» => (Honk.I.lit 64 (2)))
  let mut v_9 : (Honk.I 64) := default
  match «s» with
  | .«Dot» =>
    v_9 := «n»
  | .«Round» «at_4_r» =>
    let t_5 ← Honk.I.add «at_4_r» (Honk.I.lit 64 (1))
    v_9 := t_5
  | .«Flat» «f_6_w» «f_6_open» =>
    let mut «a» : (Honk.I 64) := «f_6_open».«a»
    let t_8 ← Honk.I.add «a» «f_6_w»
    v_9 := t_8
  return v_9

def «ignored» («s» : «Shape») : Honk.M Bool := do
  return (match «s» with | .«Round» _ => true | _ => false)

def «lazy» («xs» : (Array (Honk.U 8))) («i» : (Honk.I 64)) : Honk.M Bool := do
  let mut sc_4 := (Honk.I.lt «i» (Honk.lenA «xs»))
  if sc_4 then
    let t_3 ← Honk.idxA «xs» «i»
    sc_4 := (t_3 == (Honk.U.lit 8 0))
  let mut sc_7 := sc_4
  if !sc_7 then
    let mut sc_6 := («i» == (Honk.I.lit 64 (0)))
    if sc_6 then
      let t_5 ← Honk.idxA «xs» (Honk.I.lit 64 (0))
      sc_6 := (t_5 == (Honk.U.lit 8 1))
    sc_7 := sc_6
  return sc_7

def «places» («s» : «State») («i» : (Honk.I 64)) : Honk.M «State» := do
  let mut «s» := «s»
  let t_4 ← Honk.setV «s».«regs» «i» (Honk.U.lit 64 1)
  «s» := { «s» with «regs» := t_4 }
  let t_5 ← Honk.I.add «i» (Honk.I.lit 64 (1))
  let t_6 ← Honk.idxV «s».«regs» t_5
  let t_9 ← Honk.I.add «i» (Honk.I.lit 64 (1))
  let t_10 ← Honk.setV «s».«regs» t_9 (Honk.U.add t_6 (Honk.U.lit 64 2))
  «s» := { «s» with «regs» := t_10 }
  «s» := { «s» with «pair» := { «s».«pair» with «a» := (Honk.I.lit 64 (3)) } }
  let t_11 ← Honk.I.add «s».«pair».«a» (Honk.I.lit 64 (1))
  «s» := { «s» with «pair» := { «s».«pair» with «a» := t_11 } }
  let t_12 ← Honk.idxA «s».«log» «i»
  let t_13 ← Honk.I.sub t_12.«b» (Honk.I.lit 64 (1))
  let t_15 ← Honk.idxA «s».«log» «i»
  let t_16 ← Honk.setA «s».«log» «i» { t_15 with «b» := t_13 }
  «s» := { «s» with «log» := t_16 }
  «s» := { «s» with «mem» := («s».«mem».push (Honk.U.lit 8 7)) }
  «s» := { «s» with «log» := («s».«log».push ({ «a» := «i» } : «Pair»)) }
  «s» := { «s» with «at» := (Honk.lenA «s».«mem») }
  return «s»

def «selects» («c» : Bool) («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  let mut «y» : (Honk.I 64) := (Honk.I.lit 64 (0))
  «y» := if «c» then (Honk.I.lit 64 (1)) else «y»
  «y» := if «c» then (Honk.I.lit 64 (2)) else (Honk.I.lit 64 (3))
  «y» := if «c» then (Honk.I.and «y» (Honk.I.lit 64 (1))) else «x»
  if «c» then
    let t_5 ← Honk.I.add «y» (Honk.I.lit 64 (1))
    «y» := t_5
  if «c» then
    «x» := «y»
  else
    if (Honk.I.lt (Honk.I.lit 64 (0)) «y») then
      «x» := (Honk.I.lit 64 (2))
    else
      «y» := (Honk.I.lit 64 (1))
      «x» := (Honk.I.lit 64 (3))
  if «c» then
    pure ()
  return «x»

def «loops» («xs» : (Array (Honk.U 8))) («ys» : (Vector (Honk.I 64) 4)) : Honk.M (Honk.I 64) := do
  let mut «total» : (Honk.I 64) := (Honk.I.lit 64 (0))
  let mut «i» : (Honk.I 64) := (Honk.I.lit 64 (0))
  let mut done_5 := false
  for _ in Honk.whileTurns do
    if !(Honk.I.lt «i» (Honk.I.lit 64 (10))) then
      done_5 := true
      break
    let t_6 ← Honk.I.add «i» (Honk.I.lit 64 (1))
    «i» := t_6
    if («i» == (Honk.I.lit 64 (3))) then
      continue
    for «j» in Honk.irange (Honk.I.lit 64 (0)) «i» do
      if (Honk.I.lt (Honk.I.lit 64 (5)) «j») then
        break
      let t_8 ← Honk.I.add «total» «j»
      «total» := t_8
    if (Honk.I.lt (Honk.I.lit 64 (100)) «total») then
      done_5 := true
      break
  if !done_5 then
    throw Honk.Abort.fuel
  for «x» in «xs» do
    for «y» in «ys».toArray do
      let t_11 ← Honk.I.add «total» «y»
      «total» := t_11
    let t_12 ← Honk.I.add «total» (Honk.U.widenI 64 «x»)
    «total» := t_12
  let mut done_13 := false
  for _ in Honk.whileTurns do
    if !true then
      done_13 := true
      break
    let mut done_14 := false
    for _ in Honk.whileTurns do
      if !true then
        done_14 := true
        break
      done_14 := true
      break
    if !done_14 then
      throw Honk.Abort.fuel
    done_13 := true
    break
  if !done_13 then
    throw Honk.Abort.fuel
  return «total»

def «sets» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  «x» := (Honk.I.lit 64 (1))
  return «x»

def «add» («x» : (Honk.I 64)) («y» : (Honk.I 64)) : Honk.M ((Honk.I 64) × (Honk.I 64)) := do
  let mut «x» := «x»
  let t_3 ← Honk.I.add «x» «y»
  «x» := t_3
  return («x», «x»)

def «dispatches» («s» : «Shape») («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  match «s» with
  | .«Dot» =>
    let p_3 ← «sets» «x»
    «x» := p_3
  | .«Round» «r_4_r» =>
    let (r_5, p_6) ← «add» «x» «r_4_r»
    «x» := p_6
  | .«Flat» «f_7_w» «f_7_open» =>
    let (r_8, p_9) ← «add» «x» (Honk.I.lit 64 (1))
    «x» := p_9
  match «s» with
  | .«Dot» =>
    pure ()
  | .«Round» «r_10_r» =>
    «x» := «r_10_r»
  | _ =>
    let p_11 ← «sets» «x»
    «x» := p_11
  let t_12 ← Honk.I.add «x» (Honk.I.lit 64 (1))
  «x» := t_12
  return «x»

def «match_at_the_end» («s» : «Shape») («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  let mut v_5 : Unit := default
  match «s» with
  | .«Dot» =>
    let p_3 ← «sets» «x»
    «x» := p_3
    v_5 := ()
  | _ =>
    let p_4 ← «sets» «x»
    «x» := p_4
    v_5 := ()
  return «x»

def «checks» («x» : (Honk.I 64)) : Honk.M Unit := do
  if !(Honk.I.lt (Honk.I.lit 64 (0)) «x») then
    throw Honk.Abort.contract
  let t_2 ← Honk.I.add «x» (Honk.I.lit 64 (1))
  if !(Honk.I.lt (Honk.I.lit 64 (1)) t_2) then
    throw Honk.Abort.contract
  let t_3 ← Honk.I.add «x» (Honk.I.lit 64 (1))
  let mut «after» : (Honk.I 64) := t_3
  return ()

def «falls_off» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  if (Honk.I.lt (Honk.I.lit 64 (0)) «x») then
    return (Honk.I.lit 64 (1))
  else
    return (Honk.I.lit 64 (2))
  throw Honk.Abort.unreachable

def «both» («x» : (Honk.I 64)) («y» : (Honk.I 64)) : Honk.M ((Honk.I 64) × Bool) := do
  let mut «x» := «x»
  let t_3 ← Honk.I.add «x» «y»
  «x» := t_3
  return («x», (Honk.I.lt (Honk.I.lit 64 (0)) «x»))

def «forwards» («s» : «State») : Honk.M ((Honk.I 64) × Bool × «State») := do
  let mut «s» := «s»
  let p_2 ← «sets» «s».«at»
  «s» := { «s» with «at» := p_2 }
  let (r_3, p_4) ← «add» «s».«pair».«a» «LIMIT»
  «s» := { «s» with «pair» := { «s».«pair» with «a» := p_4 } }
  let (r_5, p_6) ← «add» «s».«at» (Honk.I.lit 64 (2))
  «s» := { «s» with «at» := p_6 }
  let t_7 ← Honk.I.add r_3 r_5
  let mut «n» : (Honk.I 64) := t_7
  let (r_9, r_10) ← «both» «n» «s».«at»
  let mut «sum» := r_9
  let mut «ok» : Bool := false
  let (r_13, r_14) ← «both» «sum» (Honk.I.lit 64 (1))
  «s» := { «s» with «at» := r_13 }
  «ok» := r_14
  let (r_15, r_16) ← «both» «sum» «n»
  return (r_15, r_16, «s»)

def «place_first» («xs» : (Vector (Honk.I 64) 4)) («i» : (Honk.I 64)) («d» : (Honk.I 64)) : Honk.M (Vector (Honk.I 64) 4) := do
  let mut «xs» := «xs»
  let t_6 ← Honk.idxV «xs» «i»
  let t_7 ← Honk.I.div (Honk.I.lit 64 (1)) «d»
  let t_8 ← Honk.setV «xs» «i» t_7
  «xs» := t_8
  let t_10 ← Honk.setV «xs» «i» «d»
  «xs» := t_10
  return «xs»

def «if_at_its_width» («c» : Bool) («a» : (Honk.U 8)) («b» : (Honk.U 8)) : Honk.M (Honk.I 64) := do
  let mut «y» : (Honk.I 64) := (Honk.U.widenI 64 (Honk.U.add (if «c» then «a» else «b») (Honk.U.lit 8 1)))
  return «y»

def «if_shifted» («c» : Bool) («a» : (Honk.U 8)) («b» : (Honk.U 8)) : Honk.M (Honk.I 64) := do
  return (Honk.U.widenI 64 (Honk.U.shl (if «c» then «a» else «b») (Honk.U.lit 8 4)))

def «not_of_an_if» («c» : Bool) («a» : (Honk.U 8)) («b» : (Honk.U 8)) : Honk.M (Honk.I 64) := do
  return (Honk.U.widenI 64 (Honk.U.not (if «c» then «a» else «b»)))

def «added_to_a_sum» («x» : (Honk.I 64)) («c» : Bool) («a» : (Honk.U 8)) («b» : (Honk.U 8)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  let t_5 ← Honk.I.add «x» (Honk.U.widenI 64 (Honk.U.add (if «c» then «a» else «b») «b»))
  «x» := t_5
  return «x»

def «unit_tail» («c» : Bool) («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  let mut v_5 : Unit := default
  if «c» then
    let p_3 ← «sets» «x»
    «x» := p_3
    v_5 := ()
  else
    let p_4 ← «sets» «x»
    «x» := p_4
    v_5 := ()
  return «x»

def «fib_rec» (depth' : Nat) («n» : (Honk.I 64)) («calls» : (Honk.I 64)) : Honk.M ((Honk.I 64) × (Honk.I 64)) :=
  match depth' with
  | 0 => throw Honk.Abort.fuel
  | depth'1 + 1 => do
    let mut «calls» := «calls»
    let t_3 ← Honk.I.add «calls» (Honk.I.lit 64 (1))
    «calls» := t_3
    if (Honk.I.lt «n» (Honk.I.lit 64 (2))) then
      return («n», «calls»)
    let t_4 ← Honk.I.sub «n» (Honk.I.lit 64 (1))
    let (r_5, p_6) ← «fib_rec» depth'1 t_4 «calls»
    «calls» := p_6
    let t_7 ← Honk.I.sub «n» (Honk.I.lit 64 (2))
    let (r_8, p_9) ← «fib_rec» depth'1 t_7 «calls»
    «calls» := p_9
    let t_10 ← Honk.I.add r_5 r_8
    return (t_10, «calls»)

def «fib» («n» : (Honk.I 64)) («calls» : (Honk.I 64)) : Honk.M ((Honk.I 64) × (Honk.I 64)) :=
  «fib_rec» Honk.callDepth «n» «calls»

def «shadows» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «y» : (Honk.I 64) := «x»
  let t_3 ← Honk.I.add «y» (Honk.I.lit 64 (1))
  let mut x_4 : (Honk.I 64) := t_3
  if (Honk.I.lt (Honk.I.lit 64 (3)) x_4) then
    let mut y_5 : (Honk.I 64) := x_4
  return x_4

def «lean_words» («end» : (Honk.I 64)) («fun» : «Pair») : Honk.M (Honk.I 64) := do
  let mut «then» : (Honk.I 64) := «end»
  let mut end_4 : (Honk.I 64) := «then»
  let t_5 ← Honk.I.add end_4 «fun».«a»
  return t_5

def «sorry» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let t_2 ← Honk.I.add «x» (Honk.I.lit 64 (1))
  return t_2

def «nomatch» («mutual» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let r_2 ← «sorry» «mutual»
  return r_2

def «exists» («scoped» : (Honk.I 64)) («macro_rules» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let t_3 ← Honk.I.add «scoped» «macro_rules»
  let mut «set_option» : (Honk.I 64) := t_3
  let mut «w» : «Words» := ({ «have_» := «set_option» } : «Words»)
  let mut «n» : «Nest» := ({ «from_» := (Honk.I.lit 64 (1)) } : «Nest»)
  let t_7 ← Honk.I.mul «w».«b» (Honk.I.lit 64 (1000))
  let t_8 ← Honk.I.mul «w».«have_» (Honk.I.lit 64 (10))
  let t_9 ← Honk.I.add t_7 t_8
  let t_10 ← Honk.I.add t_9 «w».«forall»
  let t_11 ← Honk.I.mul «n».«q».«a» (Honk.I.lit 64 (100000))
  let t_12 ← Honk.I.add t_10 t_11
  return t_12

def «initialize» («k» : «fun») : Honk.M (Honk.I 64) := do
  return (match «k» with | .«at» => (Honk.I.lit 64 (1)) | .«end» => (Honk.I.lit 64 (2)))

def «generalizing_rec» (depth' : Nat) («n» : (Honk.I 64)) («depth_» : (Honk.I 64)) («depth_1» : (Honk.I 64)) : Honk.M (Honk.I 64) :=
  match depth' with
  | 0 => throw Honk.Abort.fuel
  | depth'1 + 1 => do
    if («n» == (Honk.I.lit 64 (0))) then
      let t_4 ← Honk.I.add «depth_» «depth_1»
      return t_4
    let t_5 ← Honk.I.sub «n» (Honk.I.lit 64 (1))
    let r_6 ← «generalizing_rec» depth'1 t_5 «depth_» «depth_1»
    let t_7 ← Honk.I.add r_6 (Honk.I.lit 64 (1))
    return t_7

def «generalizing» («n» : (Honk.I 64)) («depth_» : (Honk.I 64)) («depth_1» : (Honk.I 64)) : Honk.M (Honk.I 64) :=
  «generalizing_rec» Honk.callDepth «n» «depth_» «depth_1»

end «t»
