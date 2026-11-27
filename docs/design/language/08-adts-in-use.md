# 8. ADTs in use

## 8.1 match

```honk
match shape {
    Circle c => c.r * c.r * 3.14159,   // payload by value (a copy)
    Rect r   => r.w * r.h,
    Point    => 0.0,
}
match sexp {
    Sym &s   => use(&s.name),          // payload by reference (&-binder)
    List &l  => walk(l.kids),
}
match n { 0 => "zero", 1..10 => "small", _ => "big" }
match t { GROUND => "ground", world::GATE => "gate", LO..HI => "mid", _ => "other" }
match d { 0, 6 => "weekend", 1..6 => "weekday", _ => "no day" }
match dir { North, South => "vertical", East, West => "horizontal" }
```

* **Over ADTs**: a match is exhaustive over the variants. A `_ =>` wildcard is
  allowed, but never in a list. An arm names a variant and may bind its
  payload (`c: Shape.Circle` above), or lists several variants
  (`North, South =>`) and binds no payload, since their payloads differ in
  type. A payload-less variant's arm binds nothing (`D d =>` is an error).
  No variant is named twice.
* **Over integers** (any integer type): an arm is a constant, a half-open
  range, or a comma-separated list of them (`0, 6`, `1, 3..5, LAST`) that
  matches when any one of them does. `_` is required, and never in a
  list. Every pattern value must fit the scrutinee's type. The first arm
  that matches is taken. A constant or a range bound is an integer literal
  or a named constant, either one optionally negated: `GROUND`,
  `world::GATE`, `::GATE`, `LO..HI`, `-LIMIT..0`. A named constant is a
  global or local `let` whose initializer is a constant expression (§3.1) or an
  integer value generic parameter (§7.7), taken at that value; an array size may
  name the same kind of constant (§3.3, §11.1). The name resolves lexically (§11.1): a non-constant local, type
  parameter, or nested function of that name hides the outer constant and is not a
  constant, and an `atomic` global is not a constant. A bare name is a
  variant when the scrutinee is an ADT, and a constant when it is an
  integer; as a constant it binds nothing.
* **Selection and overlap**: every pattern must be able to select its arm.
  `_` is the last arm, and a value or range that earlier arms already match
  completely is an error (`1..5 => a, 3 => b`). Overlap is permitted as
  long as each pattern has unexhausted cases remaining:
  `0 => "none", 0..10 => "few"` routes 1..9 to its second arm. Within one
  arm, duplicate patterns and overlapping literals are errors; differently
  named constants may overlap if they alias the same underlying value.
* **Value vs reference binders**: arm binders are explicit about copy vs
  reference. `Circle c =>` binds the payload *by value*: a copy that cannot
  be written to, just as a `for` copy cannot (§6.5). A linear payload
  moves instead (§9.8). `Circle &c =>` (or
  `Circle& c =>`) binds the payload *by reference*.
* **Reference binding restrictions**: `&`-binders are legal only on
  **variable-mode** payloads (whether the scrutinee is a value or a
  reference). A fixed-mode value may be overwritten with another variant,
  including inside the arm, so references into its payload are forbidden
  (§3.5). Matching a fixed-mode ADT (even through a reference) offers
  by-value binding only. Matching a resizable ADT likewise provides
  by-value binding only, since whole assignment can replace its variant
  (§4.4). Such a binder of a non-fixed payload binds in place, never
  copying: matching a variable names that variable's storage, a borrow of
  it for the arm (so a whole assignment of the variable there conflicts with
  it, §9.6), and matching a temporary binds its payload directly. A variant can never be reassigned through an `&`-binder. A
  payload holding self-relative references binds by reference only (§3.9).
* **Arm expansions**: an arm list may hold `const for` expansions (§6.5)
  beside written arms; their arms flatten first and must obey all pattern
  rules.
* **Option narrowing**: `T?` narrows via `if r { ... }`, `guard`, or
  `assert r by { ... };` flow typing (§3.8).

## 8.2 Case functions

The cases of a `match` may instead be written as separate functions, each
taking one *variant type* in the same parameter position:

```honk
fn area(c: Shape.Circle) -> f64 { c.r * c.r * 3.14159 }
fn area(r: Shape.Rect) -> f64   { r.w * r.h }
fn area(p: Shape.Point) -> f64  { 0.0 }

let a = area(s);     // s: Shape — dispatches on the tag, like a match
```

* Variant types (`Shape.Circle`) are first-class types, usable directly and
  behind references (`Shape.Circle&`). ADT types form a shape hierarchy
  `Shape.Circle` < `Shape` (fixed mode) < `Shape..` (variable mode), and
  type unification selects the minimum shape required by an expression's or
  variable's initializers, branches, elements, and downstream uses (§4.2, §4.4,
  §6.4): a single variant stays `Shape.Circle` (and an array of a payload-carrying
  variant `[Shape.Circle { r: 1.0 }, Shape.Circle { r: 2.0 }]` stays
  `Shape.Circle[2]`, while payload-less variant elements `[K.Drop, K.Drop]`
  widen to `K[2]` since payload-less variant types cannot be array elements per
  §3.4) when only used as that variant, widens to `Shape` / `K[2]` when
  mixed with other fixed-size variants or passed to a `Shape` / `K` consumer,
  and widens to `Shape..` when a variable-size variant, an `&` payload binder,
  or a `Shape..` consumer requires variable mode.
* Calling an overload set with the ADT type (or a reference to it)
  performs tag dispatch via jump table. Exhaustiveness is checked as for
  `match`: every variant must have exactly one applicable overload, and
  return types must agree. All arms construct nonfixed results in the
  same destination (§4.3).
* Parameter types choose value transfer or reference as match binders do
  (`Shape.Circle` vs `Shape.Circle&`): a fixed-mode or resizable
  scrutinee dispatches only to by-value variant parameters (§3.5), and a
  payload holding self-relative references dispatches only to by-reference
  parameters (§3.9). By-value dispatch moves a linear resource (§9.8).
* Dispatch occurs on exactly one parameter position; multi-position
  dispatch is an error. Other parameters pass through unchanged.
* A dispatched call evaluates all arguments once before tag selection;
  parameter defaults (§7.1) are never substituted during tag dispatch, and
  calls relying on defaults to resolve dispatched overloads are errors.
* Case functions provide dynamic dispatch without vtables or inheritance,
  preserving whole-program exhaustiveness guarantees.
