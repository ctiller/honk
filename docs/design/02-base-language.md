# 2. Base Language

## 2.1 Syntax, frontmatter, and lexical rules

* **Source frontmatter**: a `.honk` file may open with a `---` line, a
  sequence of `key: value` entries (optional trailing commas or newlines)
  using Honk literals (strings `"..."`, raw multiline strings
  `"""..."""`, integers, booleans, arrays `[...]`, and records
  `{ key: value, ... }`), and a closing `---` line before declarations.
  Frontmatter is parsed by the standard lexer and literal parser and
  carries module build metadata, specification links (`spec`), and test
  oracles (`expect`, `stdout`, `wrong_stdout`, `stderr`, `exit`,
  `line`, `column`, `message`).
* **ASCII syntax**: operators are ASCII (`->`, `=>`, `&&`, `||`, `!`,
  `!=`, `<=`, `>=`).
* **Comments**: `//` line comments and nesting `/* ... */` block comments.
* **Expressions and statements**: `if`, `match`, `block`, and `{ ... }`
  blocks are expressions whose value is their trailing expression.
  Assignment (`=`, compound assignments) and `++`/`--` are statements.
* **Evaluation order**: left-to-right across operands, arguments, and
  initializers.

## 2.2 Types and size classes

Every type belongs to one of four size classes:

* **`fixed`**: compile-time constant byte size after monomorphization
  (`i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32`, `f64`,
  `bool`, fixed arrays `T[k]`, references `T&`, slices `T[:]`, relative
  references `T&<u8>`, fixed structs and enums).
* **`variable`**: size chosen at construction time and frozen thereafter
  (`T[]`, variable ADTs `Shape..`, `varint` fields). A variable value may
  be buried under later allocations on the same data stack once its
  construction completes.
* **`resizable`**: size may change after construction:
  * **Grow-only (`T[>..]`)**: elements never move; interior references and
    slices remain valid across `push` and `append`; shrinking (`pop`,
    `clear`, `resize` downward) is rejected while any reference or slice
    into the array may be live.
  * **Grow-shrink (`T[>..<]`)**: may grow and shrink freely; interior
    references and slices may not live across operations that can shrink
    it.
  * **Capacity-limited (`T[..k]`, `T[..]`)**: bounded in-place capacity.
* **`root`**: `root struct`, grouping independently stored fields under
  one owning local or global declaration.

Postfix type modifiers are `T&` (reference), `T[:]` (slice), `T?`
(optional), `T[k]`, `T[]`, `T[>..]`, `T[>..<]`, `T[..k]`, and `T&<U>`
(relative reference). Prefix `const` qualifies the first reference or
slice built on the base type (`const T&`, `const T[:]`), forbidding writes
through that view.

## 2.3 Memory model and static safety

* **Native stack and `N` data stacks**: fixed-size locals live in
  registers or on the native call stack; variable and resizable values
  live on `N` statically assigned bump-pointer data stacks reserved in
  virtual address space and committed on demand.
* **At most one live resizable per data stack**: a resizable value sits at
  the top of its assigned stack for its entire lifetime; disjoint
  lifetimes reuse stacks; a resizable value cannot be held live across a
  call into its own recursive cycle.
* **In-place construction and NRVO**: non-fixed return values and
  initializers are constructed directly in their receiving storage
  (`let x = f()`, `v.push(f())`, `g(f())`).
* **Static reference, writability, and shrink checking**: the compiler
  tracks reference roots, writability provenance (`const`), and active
  views into resizable containers statically, with no run-time reference
  counts. Where the static flow analysis cannot discharge an obligation
  alone, an explicit proof block (`by { ... }`) discharges it in `honkc`.

## 2.4 Functions, generics, `defer`, and `return from`

* **Free functions and UFCS**: `x.f(a)` resolves as `f(x, a)` after
  checking fields and built-in members.
* **Monomorphic specialization**: generic parameters (`fn f<T>(x: T)` or
  untyped parameters) and static function values (`fn foo<F: fn(i64)>(a: i64)`)
  are specialized per unique combination of type arguments, reference
  roots, writability provenances, static function values, effect handlers,
  and destination stacks.
* **`defer`**: `defer stmt;` or `defer { ... }` executes when its
  enclosing block exits by normal completion, `break`, `continue`,
  `return`, or `return ... from`, innermost first.
* **`return ... from`**: `return val from target_fn` unwinds intermediate
  frames back to the lexically enclosing `target_fn`, running intermediate
  `defer` blocks and restoring data-stack watermarks.
