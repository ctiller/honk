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

def «p_1_r» : (Honk.I 64) := (Honk.I.lit 64 (100))

def «signed» («x» : (Honk.I 64)) («y» : (Honk.I 32)) : Honk.M (Honk.I 64) := do
  let «t'3» ← Honk.I.add «x» (Honk.I.widen 64 «y»)
  let «t'4» ← Honk.I.sub «x» (Honk.I.lit 64 (1))
  let «t'5» ← Honk.I.mul «t'3» «t'4»
  let «t'6» ← Honk.I.div «t'5» (Honk.I.widen 64 «y»)
  let «t'7» ← Honk.I.rem «t'6» (Honk.I.lit 64 (7))
  return «t'7»

def «unsigned» («x» : (Honk.U 32)) («y» : (Honk.U 64)) : Honk.M (Honk.U 64) := do
  let «t'3» ← Honk.U.div (Honk.U.mul (Honk.U.add (Honk.U.widen 64 «x») «y») (Honk.U.sub «y» (Honk.U.lit 64 1))) «y»
  let «t'4» ← Honk.U.rem «t'3» (Honk.U.lit 64 7)
  return (Honk.U.or (Honk.U.and «t'4» (Honk.U.lit 64 255)) (Honk.U.xor (Honk.U.widen 64 «x») (Honk.U.not «y»)))

def «shifts» («x» : (Honk.U 64)) («n» : (Honk.U 64)) : Honk.M (Honk.U 64) := do
  return (Honk.U.or (Honk.U.shl (Honk.U.lit 64 1) «n») (Honk.U.shr «x» (Honk.U.lit 64 3)))

def «negated» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let «t'2» ← Honk.I.neg «x»
  let «t'3» ← Honk.I.add «t'2» (Honk.I.lit 64 (-3))
  let «t'4» ← Honk.I.add «t'3» (Honk.I.lit 64 (0))
  return «t'4»

def «compared» («x» : (Honk.U 8)) («y» : (Honk.I 64)) : Honk.M Bool := do
  return ((((Honk.I.lt (Honk.U.widenI 64 «x») «y») && (Honk.U.le «x» (Honk.U.lit 8 3))) || ((Honk.I.lt (Honk.I.lit 64 (4)) «y») && (Honk.I.le «y» (Honk.I.lit 64 (5))))) || ((((Honk.U.widenI 64 «x») == «y») && («x» != (Honk.U.lit 8 2))) && (!(Honk.I.lt «y» (Honk.I.lit 64 (0))))))

def «converted» («x» : (Honk.I 64)) («y» : (Honk.U 8)) : Honk.M ((Honk.I 32) × (Honk.U 64) × (Honk.I 64) × (Honk.U 16)) := do
  let «t'3» ← Honk.I.toI 32 «x»
  return («t'3», (Honk.I.wrapU 64 «x»), (Honk.U.widenI 64 «y»), (Honk.U.lit 16 3))

def «widened» («y» : (Honk.U 8)) : Honk.M (Honk.I 64) := do
  let mut «z» : (Honk.U 32) := (Honk.U.widen 32 «y»)
  let mut «sum» : (Honk.I 64) := (Honk.U.widenI 64 «z»)
  let «t'4» ← Honk.I.add «sum» (Honk.U.widenI 64 «y»)
  «sum» := «t'4»
  return «sum»

def «constants»  : Honk.M (Honk.U 64) := do
  let mut «small» : (Honk.I 64) := (Honk.I.lit 64 (3))
  let mut «large» : (Honk.U 64) := (Honk.U.lit 64 9223372036854775808)
  return (Honk.U.add (Honk.U.add «large» (Honk.U.lit 64 1)) (Honk.U.mul (Honk.U.lit 64 2) (Honk.U.lit 64 3)))

def «arrays» («xs» : (Array (Honk.U 8))) («ys» : (Vector (Honk.I 64) 4)) : Honk.M (Honk.I 64) := do
  let mut «n» : (Array (Honk.U 8)) := (#[] : (Array (Honk.U 8)))
  let mut «z» : (Array (Honk.U 8)) := (Array.replicate (Honk.I.lit 64 (3)).bv.toNat (Honk.U.lit 8 0))
  let «t'5» ← Honk.idxV «ys» (Honk.I.lit 64 (0))
  let mut «one» : (Vector (Honk.I 64) 1) := (#v[«t'5»] : (Vector (Honk.I 64) 1))
  let «t'7» ← Honk.I.sub (Honk.I.lit 64 (4)) (Honk.I.lit 64 (1))
  let «t'8» ← Honk.idxV «ys» «t'7»
  let «t'9» ← Honk.I.add «t'8» (Honk.lenA «xs»)
  return «t'9»

def «first» («xs» : (Array (Honk.U 8))) : Honk.M (Honk.U 8) := do
  let «t'2» ← Honk.idxA «xs» (Honk.I.lit 64 (0))
  return «t'2»

def «slices» («xs» : (Array (Honk.U 8))) («ys» : (Vector (Honk.U 8) 4)) : Honk.M ((Honk.U 8) × (Honk.U 8) × (Honk.U 8) × (Honk.U 8)) := do
  let «r'3» ← «first» «xs»
  let «t'4» ← Honk.sliceA «ys».toArray (Honk.I.lit 64 (0)) (Honk.I.lit 64 (2))
  let «r'5» ← «first» «t'4»
  let «t'6» ← Honk.sliceA «xs» (Honk.I.lit 64 (1)) (Honk.I.lit 64 (2))
  let «r'7» ← «first» «t'6»
  let «r'8» ← «first» «ys».toArray
  return («r'3», «r'5», «r'7», «r'8»)

def «structs» («p» : «Pair») («s» : «State») : Honk.M («Pair» × Bool) := do
  return (({ «b» := «p».«a», «a» := «s».«pair».«b» } : «Pair»), ((«p» == «s».«pair») && («s».«color» == «Color».«end»)))

def «variants» («x» : (Honk.I 64)) («p» : «Pair») : Honk.M («Shape» × «Shape») := do
  return ((«Shape».«Flat» «x» «p»), «Shape».«Dot»)

def «chosen» («c» : Bool) («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «calc» : (Honk.I 64) := (if «c» then «x» else (if (Honk.I.lt (Honk.I.lit 64 (3)) «x») then (Honk.I.lit 64 (2)) else (Honk.I.lit 64 (3))))
  let mut «v'7» : (Honk.I 64) := default
  if «c» then
    let «t'4» ← Honk.I.add «x» (Honk.I.lit 64 (1))
    let mut «y» : (Honk.I 64) := «t'4»
    let «t'6» ← Honk.I.mul «y» (Honk.I.lit 64 (2))
    «v'7» := «t'6»
  else
    «v'7» := «calc»
  return «v'7»

def «mixed» («c» : Bool) («x» : (Honk.U 8)) : Honk.M (Honk.I 64) := do
  return (if «c» then (Honk.U.widenI 64 «x») else (Honk.I.lit 64 (30)))

def «matched» («s» : «Shape») («c» : «Color») : Honk.M (Honk.I 64) := do
  let mut «n» : (Honk.I 64) := (match «c» with | .«Red» | .«end» => (Honk.I.lit 64 (1)) | .«Green» => (Honk.I.lit 64 (2)))
  let mut «v'9» : (Honk.I 64) := default
  match «s» with
  | .«Dot» =>
    «v'9» := «n»
  | .«Round» «at'4'r» =>
    let «t'5» ← Honk.I.add «at'4'r» (Honk.I.lit 64 (1))
    «v'9» := «t'5»
  | .«Flat» «f'6'w» «f'6'open» =>
    let mut «a» : (Honk.I 64) := «f'6'open».«a»
    let «t'8» ← Honk.I.add «a» «f'6'w»
    «v'9» := «t'8»
  return «v'9»

def «ignored» («s» : «Shape») : Honk.M Bool := do
  return (match «s» with | .«Round» _ => true | _ => false)

def «lazy» («xs» : (Array (Honk.U 8))) («i» : (Honk.I 64)) : Honk.M Bool := do
  let mut «sc'4» := (Honk.I.lt «i» (Honk.lenA «xs»))
  if «sc'4» then
    let «t'3» ← Honk.idxA «xs» «i»
    «sc'4» := («t'3» == (Honk.U.lit 8 0))
  let mut «sc'7» := «sc'4»
  if !«sc'7» then
    let mut «sc'6» := («i» == (Honk.I.lit 64 (0)))
    if «sc'6» then
      let «t'5» ← Honk.idxA «xs» (Honk.I.lit 64 (0))
      «sc'6» := («t'5» == (Honk.U.lit 8 1))
    «sc'7» := «sc'6»
  return «sc'7»

def «places» («s» : «State») («i» : (Honk.I 64)) : Honk.M «State» := do
  let mut «s» := «s»
  let «t'4» ← Honk.setV «s».«regs» «i» (Honk.U.lit 64 1)
  «s» := { «s» with «regs» := «t'4» }
  let «t'5» ← Honk.I.add «i» (Honk.I.lit 64 (1))
  let «t'6» ← Honk.idxV «s».«regs» «t'5»
  let «t'9» ← Honk.I.add «i» (Honk.I.lit 64 (1))
  let «t'10» ← Honk.setV «s».«regs» «t'9» (Honk.U.add «t'6» (Honk.U.lit 64 2))
  «s» := { «s» with «regs» := «t'10» }
  «s» := { «s» with «pair» := { «s».«pair» with «a» := (Honk.I.lit 64 (3)) } }
  let «t'11» ← Honk.I.add «s».«pair».«a» (Honk.I.lit 64 (1))
  «s» := { «s» with «pair» := { «s».«pair» with «a» := «t'11» } }
  let «t'12» ← Honk.idxA «s».«log» «i»
  let «t'13» ← Honk.I.sub «t'12».«b» (Honk.I.lit 64 (1))
  let «t'15» ← Honk.idxA «s».«log» «i»
  let «t'16» ← Honk.setA «s».«log» «i» { «t'15» with «b» := «t'13» }
  «s» := { «s» with «log» := «t'16» }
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
    let «t'5» ← Honk.I.add «y» (Honk.I.lit 64 (1))
    «y» := «t'5»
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
  let mut «done'5» := false
  for _ in Honk.whileTurns do
    if !(Honk.I.lt «i» (Honk.I.lit 64 (10))) then
      «done'5» := true
      break
    let «t'6» ← Honk.I.add «i» (Honk.I.lit 64 (1))
    «i» := «t'6»
    if («i» == (Honk.I.lit 64 (3))) then
      continue
    for «j» in Honk.irange (Honk.I.lit 64 (0)) «i» do
      if (Honk.I.lt (Honk.I.lit 64 (5)) «j») then
        break
      let «t'8» ← Honk.I.add «total» «j»
      «total» := «t'8»
    if (Honk.I.lt (Honk.I.lit 64 (100)) «total») then
      «done'5» := true
      break
  if !«done'5» then
    throw Honk.Abort.fuel
  for «x» in «xs» do
    for «y» in «ys».toArray do
      let «t'11» ← Honk.I.add «total» «y»
      «total» := «t'11»
    let «t'12» ← Honk.I.add «total» (Honk.U.widenI 64 «x»)
    «total» := «t'12»
  let mut «done'13» := false
  for _ in Honk.whileTurns do
    if !true then
      «done'13» := true
      break
    let mut «done'14» := false
    for _ in Honk.whileTurns do
      if !true then
        «done'14» := true
        break
      «done'14» := true
      break
    if !«done'14» then
      throw Honk.Abort.fuel
    «done'13» := true
    break
  if !«done'13» then
    throw Honk.Abort.fuel
  return «total»

def «sets» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  «x» := (Honk.I.lit 64 (1))
  return «x»

def «add» («x» : (Honk.I 64)) («y» : (Honk.I 64)) : Honk.M ((Honk.I 64) × (Honk.I 64)) := do
  let mut «x» := «x»
  let «t'3» ← Honk.I.add «x» «y»
  «x» := «t'3»
  return («x», «x»)

def «dispatches» («s» : «Shape») («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  match «s» with
  | .«Dot» =>
    let «p'3» ← «sets» «x»
    «x» := «p'3»
  | .«Round» «r'4'r» =>
    let («r'5», «p'6») ← «add» «x» «r'4'r»
    «x» := «p'6»
  | .«Flat» «f'7'w» «f'7'open» =>
    let («r'8», «p'9») ← «add» «x» (Honk.I.lit 64 (1))
    «x» := «p'9»
  match «s» with
  | .«Dot» =>
    pure ()
  | .«Round» «r'10'r» =>
    «x» := «r'10'r»
  | _ =>
    let «p'11» ← «sets» «x»
    «x» := «p'11»
  let «t'12» ← Honk.I.add «x» (Honk.I.lit 64 (1))
  «x» := «t'12»
  return «x»

def «match_at_the_end» («s» : «Shape») («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  let mut «v'5» : Unit := default
  match «s» with
  | .«Dot» =>
    let «p'3» ← «sets» «x»
    «x» := «p'3»
    «v'5» := ()
  | _ =>
    let «p'4» ← «sets» «x»
    «x» := «p'4»
    «v'5» := ()
  return «x»

def «checks» («x» : (Honk.I 64)) : Honk.M Unit := do
  if !(Honk.I.lt (Honk.I.lit 64 (0)) «x») then
    throw Honk.Abort.contract
  let «t'2» ← Honk.I.add «x» (Honk.I.lit 64 (1))
  if !(Honk.I.lt (Honk.I.lit 64 (1)) «t'2») then
    throw Honk.Abort.contract
  let «t'3» ← Honk.I.add «x» (Honk.I.lit 64 (1))
  let mut «after» : (Honk.I 64) := «t'3»
  return ()

def «falls_off» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  if (Honk.I.lt (Honk.I.lit 64 (0)) «x») then
    return (Honk.I.lit 64 (1))
  else
    return (Honk.I.lit 64 (2))
  throw Honk.Abort.unreachable

def «both» («x» : (Honk.I 64)) («y» : (Honk.I 64)) : Honk.M ((Honk.I 64) × Bool) := do
  let mut «x» := «x»
  let «t'3» ← Honk.I.add «x» «y»
  «x» := «t'3»
  return («x», (Honk.I.lt (Honk.I.lit 64 (0)) «x»))

def «forwards» («s» : «State») : Honk.M ((Honk.I 64) × Bool × «State») := do
  let mut «s» := «s»
  let «p'2» ← «sets» «s».«at»
  «s» := { «s» with «at» := «p'2» }
  let («r'3», «p'4») ← «add» «s».«pair».«a» «LIMIT»
  «s» := { «s» with «pair» := { «s».«pair» with «a» := «p'4» } }
  let («r'5», «p'6») ← «add» «s».«at» (Honk.I.lit 64 (2))
  «s» := { «s» with «at» := «p'6» }
  let «t'7» ← Honk.I.add «r'3» «r'5»
  let mut «n» : (Honk.I 64) := «t'7»
  let («r'9», «r'10») ← «both» «n» «s».«at»
  let mut «sum» := «r'9»
  let mut «ok» : Bool := false
  let («r'13», «r'14») ← «both» «sum» (Honk.I.lit 64 (1))
  «s» := { «s» with «at» := «r'13» }
  «ok» := «r'14»
  let («r'15», «r'16») ← «both» «sum» «n»
  return («r'15», «r'16», «s»)

def «place_first» («xs» : (Vector (Honk.I 64) 4)) («i» : (Honk.I 64)) («d» : (Honk.I 64)) : Honk.M (Vector (Honk.I 64) 4) := do
  let mut «xs» := «xs»
  let «t'6» ← Honk.idxV «xs» «i»
  let «t'7» ← Honk.I.div (Honk.I.lit 64 (1)) «d»
  let «t'8» ← Honk.setV «xs» «i» «t'7»
  «xs» := «t'8»
  let «t'10» ← Honk.setV «xs» «i» «d»
  «xs» := «t'10»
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
  let «t'5» ← Honk.I.add «x» (Honk.U.widenI 64 (Honk.U.add (if «c» then «a» else «b») «b»))
  «x» := «t'5»
  return «x»

def «unit_tail» («c» : Bool) («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «x» := «x»
  let mut «v'5» : Unit := default
  if «c» then
    let «p'3» ← «sets» «x»
    «x» := «p'3»
    «v'5» := ()
  else
    let «p'4» ← «sets» «x»
    «x» := «p'4»
    «v'5» := ()
  return «x»

def «fib'rec» (depth' : Nat) («n» : (Honk.I 64)) («calls» : (Honk.I 64)) : Honk.M ((Honk.I 64) × (Honk.I 64)) :=
  match depth' with
  | 0 => throw Honk.Abort.fuel
  | depth'1 + 1 => do
    let mut «calls» := «calls»
    let «t'3» ← Honk.I.add «calls» (Honk.I.lit 64 (1))
    «calls» := «t'3»
    if (Honk.I.lt «n» (Honk.I.lit 64 (2))) then
      return («n», «calls»)
    let «t'4» ← Honk.I.sub «n» (Honk.I.lit 64 (1))
    let («r'5», «p'6») ← «fib'rec» depth'1 «t'4» «calls»
    «calls» := «p'6»
    let «t'7» ← Honk.I.sub «n» (Honk.I.lit 64 (2))
    let («r'8», «p'9») ← «fib'rec» depth'1 «t'7» «calls»
    «calls» := «p'9»
    let «t'10» ← Honk.I.add «r'5» «r'8»
    return («t'10», «calls»)

def «fib» («n» : (Honk.I 64)) («calls» : (Honk.I 64)) : Honk.M ((Honk.I 64) × (Honk.I 64)) :=
  «fib'rec» Honk.callDepth «n» «calls»

def «shadows» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «y» : (Honk.I 64) := «x»
  let «t'3» ← Honk.I.add «y» (Honk.I.lit 64 (1))
  let mut «x'4» : (Honk.I 64) := «t'3»
  if (Honk.I.lt (Honk.I.lit 64 (3)) «x'4») then
    let mut «y'5» : (Honk.I 64) := «x'4»
  return «x'4»

def «lean_words» («end» : (Honk.I 64)) («fun» : «Pair») : Honk.M (Honk.I 64) := do
  let mut «then» : (Honk.I 64) := «end»
  let mut «end'4» : (Honk.I 64) := «then»
  let «t'5» ← Honk.I.add «end'4» «fun».«a»
  return «t'5»

def «sorry» («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let «t'2» ← Honk.I.add «x» (Honk.I.lit 64 (1))
  return «t'2»

def «nomatch» («mutual» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let «r'2» ← «sorry» «mutual»
  return «r'2»

def «exists» («scoped» : (Honk.I 64)) («macro_rules» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let «t'3» ← Honk.I.add «scoped» «macro_rules»
  let mut «set_option» : (Honk.I 64) := «t'3»
  let mut «w» : «Words» := ({ «have_» := «set_option» } : «Words»)
  let mut «n» : «Nest» := ({ «from_» := (Honk.I.lit 64 (1)) } : «Nest»)
  let «t'7» ← Honk.I.mul «w».«b» (Honk.I.lit 64 (1000))
  let «t'8» ← Honk.I.mul «w».«have_» (Honk.I.lit 64 (10))
  let «t'9» ← Honk.I.add «t'7» «t'8»
  let «t'10» ← Honk.I.add «t'9» «w».«forall»
  let «t'11» ← Honk.I.mul «n».«q».«a» (Honk.I.lit 64 (100000))
  let «t'12» ← Honk.I.add «t'10» «t'11»
  return «t'12»

def «initialize» («k» : «fun») : Honk.M (Honk.I 64) := do
  return (match «k» with | .«at» => (Honk.I.lit 64 (1)) | .«end» => (Honk.I.lit 64 (2)))

def «generalizing'rec» (depth' : Nat) («n» : (Honk.I 64)) («depth_» : (Honk.I 64)) («depth_1» : (Honk.I 64)) : Honk.M (Honk.I 64) :=
  match depth' with
  | 0 => throw Honk.Abort.fuel
  | depth'1 + 1 => do
    if («n» == (Honk.I.lit 64 (0))) then
      let «t'4» ← Honk.I.add «depth_» «depth_1»
      return «t'4»
    let «t'5» ← Honk.I.sub «n» (Honk.I.lit 64 (1))
    let «r'6» ← «generalizing'rec» depth'1 «t'5» «depth_» «depth_1»
    let «t'7» ← Honk.I.add «r'6» (Honk.I.lit 64 (1))
    return «t'7»

def «generalizing» («n» : (Honk.I 64)) («depth_» : (Honk.I 64)) («depth_1» : (Honk.I 64)) : Honk.M (Honk.I 64) :=
  «generalizing'rec» Honk.callDepth «n» «depth_» «depth_1»

def «renamed» («x_4» : (Honk.I 64)) («x» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «r» : (Honk.I 64) := (Honk.I.lit 64 (0))
  if (Honk.I.lt (Honk.I.lit 64 (0)) «x») then
    let mut «x'4» : (Honk.I 64) := (Honk.I.lit 64 (2))
    let «t'5» ← Honk.I.add «x_4» «x'4»
    «r» := «t'5»
  return «r»

def «payload_beside» («s» : «Shape») («t_1» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let mut «r_2» : (Honk.I 64) := (Honk.I.lit 64 (5))
  let mut «v'8» : (Honk.I 64) := default
  match «s» with
  | .«Round» «p'4'r» =>
    let «t'5» ← Honk.I.add «p'4'r» «p_1_r»
    let «t'6» ← Honk.I.add «t'5» «t_1»
    let «t'7» ← Honk.I.add «t'6» «r_2»
    «v'8» := «t'7»
  | _ =>
    «v'8» := (Honk.I.lit 64 (0))
  return «v'8»

def «counts'rec» (depth' : Nat) («n» : (Honk.I 64)) : Honk.M (Honk.I 64) :=
  match depth' with
  | 0 => throw Honk.Abort.fuel
  | depth'1 + 1 => do
    if («n» == (Honk.I.lit 64 (0))) then
      return (Honk.I.lit 64 (0))
    let «t'2» ← Honk.I.sub «n» (Honk.I.lit 64 (1))
    let «r'3» ← «counts'rec» depth'1 «t'2»
    let «t'4» ← Honk.I.add «r'3» (Honk.I.lit 64 (1))
    return «t'4»

def «counts» («n» : (Honk.I 64)) : Honk.M (Honk.I 64) :=
  «counts'rec» Honk.callDepth «n»

def «counts_rec» («n» : (Honk.I 64)) : Honk.M (Honk.I 64) := do
  let «r'2» ← «counts» «n»
  let «t'3» ← Honk.I.mul «r'2» (Honk.I.lit 64 (10))
  return «t'3»

end «t»
