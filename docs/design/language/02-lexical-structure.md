# 2. Lexical structure and syntax style

The syntax follows C and Rust: `{}` blocks, `//` and `/* */` comments (block comments nest), semicolon-terminated statements, postfix type annotations (`x: T`). Identifiers match `[A-Za-z_][A-Za-z0-9_]*`. Outside literals and comments, source is ASCII except the evidence marks `⚠️` and `🎲` (proofs §4.7). A UTF-8 byte-order mark at the start of a source file is ignored.

## 2.1 Source frontmatter

A `.honk` file may open with a `---` line, a sequence of `key: value` entries (optional trailing commas or newlines) using Honk literals (strings `"..."`, raw multiline strings `"""..."""`, integers, booleans, arrays `[...]`, and records `{ key: value, ... }`), and a closing `---` line before declarations.

Frontmatter is parsed by the standard lexer and literal parser and carries module build metadata, specification links (`spec`), and test oracles (`expect`, `stdout`, `stderr`, `exit`, `line`, `column`, `message`, `warnings`); tools and test runners ignore keys they do not recognize.

## 2.2 Literals

* **Integer**: decimal, `0x` hex, and `0b` binary; the full unsigned 64-bit range is accepted in each (a value above `i64.max` is a `u64` constant, §6.2). Numeric literals may contain `_` digit separators and may end with a numeric type suffix (`i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64` on integer literals; `f32`, `f64` on float or decimal literals). Character literals `'a'` are integer constants.
* **Float**: with `.` and/or a decimal exponent (`1.5`, `2.5e-3`); C99-style hex floats with a mandatory binary exponent (`0x1.8p3`). A `.` starts a fraction only when a digit follows, so `1..2` lexes as a range.
* **String**: `"..."`, with escapes `\n \t \r \0 \\ \" \' \xNN` (two hex digits). A `"..."`, `f"..."`, or `'...'` literal ends on its line: a raw line break inside one is a compile error, and multiline text is a raw string.
* **Interpolated string**: `f"..."`, a string with the same escapes in which `{` opens an expression ended by its matching `}` (braces inside the expression's own string and character literals do not count), and `{{` and `}}` are literal braces outside expressions (§3.7).
* **Raw string**: `"""..."""`: no escapes, and the next `"""` ends it. On one line, its text is what lies between the delimiters (`"""a "quoted" C:\path"""`). For a multiline string, the opening `"""` must end its line. The closing `"""` must start its line after any indentation. The content is the lines between them, joined by `\n`, with the closing delimiter's indentation removed from each line. Every content line must start with that indentation; a whitespace-only line may be shorter and then becomes empty. The line breaks immediately after the opening delimiter and before the closing delimiter are excluded. To include a final newline, add an empty content line before the closing delimiter. Source line endings are normalized to `\n`.

  ```honk
  let usage = """
      usage: honk [options] file.honk
        -o file.c   write C instead of running it
      """;      // "usage: honk [options] file.honk\n  -o file.c   write C ..."
  ```
* `null`: the empty value of any optional type `T?` (§3.8).
* `self`: inside a struct or variant literal, the value that literal is constructing (for non-optional relative-reference fields, §3.9, §4.2); inside an enum's `invariant`, the enum value itself (proofs §4.1).

## 2.3 Expressions and statements

The language is **expression-oriented**: `if`, `match`, `block` and a bare `{ ... }` block are expressions; a block's value is its trailing expression. Assignment and `++`/`--` are *statements*, not expressions. A trailing construct that cannot supply a value is a statement rather than the block's value. Such constructs are an `if` without a final `else` (including an `else if` chain) or with a branch that cannot supply a value, a `match` with an arm that cannot, a `loop` none of whose `break`s carries a value (§6.4), and a block or scope ending in one of those. A function whose result type is inferred, and a function value's body, may therefore end in one of them and produce nothing.

**Statement termination**: Expression statements end with `;`. A statement that *is* a block-ended construct needs no `;`: `if`, `match`, `block`, the loops, `guard … else { }`, a nested `fn`, a call with a trailing function block (§7.6), or an expression with `by` evidence (proofs §4.7). Such a statement ends at its closing `}` (or the `)` of a concise evidence call). Operators never continue it (`foo(1) { x => x }` followed by `-x;` is two statements), and using one as an *operand* requires parens (`let v = (if c { 1 } else { 2 }) + 3;`). A redundant `;` after a block is harmless. Trailing commas are allowed in every comma-separated bracketed list: struct/array literals, call arguments, parameter and generic lists, field lists, match arms.

## 2.4 Type syntax and qualification

Type syntax is postfix throughout: `T[k]` array of T, `T&` reference to T, `T[:]` slice of T, `T?` optional T, `T&<u8>` relative reference, `T&<u8 in pool>` relative reference measured from a named pool, `Shape..` variable-mode ADT. The prefixes are the rights `const`, `const append`, `append`, and `excl` (§9.6) and `tracked` (proofs §4.1). `const` alone qualifies the first reference or slice built on the base type, counting those a type parameter stands for (`const T` with `T` bound to `u8[:]` is `const u8[:]`, and so is `const A` for `type A = u8[:];`), and `const append`, `append`, and `excl` its first `&` postfix (§9.6): `const T&` and `const T[:]` are a reference and a slice through which the pointee, or the elements, cannot be written (§9.5), `const append u8[>..]&` is a reference that may grow its array without modifying existing elements, and `append Node[>..]&` is one that may both modify elements and grow its array. To qualify an outer reference or slice, parenthesize the inner type, as in `const (u8[:])&`.

`ns::name` names a declaration of namespace `ns` (§11.1) wherever a declaration can be named: a type, a call, a global, or a `return … from` target. `::name` explicitly names a global declaration. The `::` token is distinct from `.`, so `image::Shape.Circle` is the variant of a namespaced enum.

## 2.5 Evaluation order

Evaluation order is left-to-right everywhere: operands, arguments, and field initializers (fixed-size named struct fields written out of declaration order require the inverted initializers and any omitted defaults between them to be pure and check-free; variable-size fields require declaration order so in-place offsets are known, §4.2). Overlapping copies have memmove semantics.

An earlier by-value operand is read before a later operand executes; a reference or slice retains its address or view, not a snapshot of its contents. Indexing and slicing sample the receiver's region and length before their index or bounds run. Assignment resolves the destination first; compound assignment also reads its old value before the right-hand side. Whole-resizable assignment clears before constructing (§4.4).

The grammar and precedence table are in §14.
