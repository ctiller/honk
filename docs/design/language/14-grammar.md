# 14. Grammar

```text
sourcefile := frontmatter? module
frontmatter := "---" eol frontentry* "---" eol
frontentry := ident ":" frontval ("," | eol)?
frontval := literal | "[" (frontval ("," frontval)* ","?)? "]" | "{" frontentry* "}"

module := namespace? topdecl*
namespace := "namespace" ident ";"
topdecl := import | verifiedattr ";" | "pub"? (struct | enum | typealias
  | fndecl | programdecl | proofdecl | capdecl | capgroup | handlerdecl
  | globaldecl) | externblock

import := "import" "."? ident ("." ident)* ";" | "import" ident "from" strlit ";"
declname := ident | ident "::" ident | "::" ident
qname := ("::" | "super" "::")? ident ("::" ident)* (tyargs "::" ident)?     (x, ns::x, ::x, super::C::m, C::m, C<T>::m, ns::C::m)
poolpath := qname tyargs? "." ident     (a capability or capability parameter, or super::C, then a pool member)

struct := "tracked"? "root"? "struct" declname generics? (";" | "{" fieldlist? structtail* "}")
structtail := "invariant" expr ";" | dischreq | ".."
dischreq := "discharge" "requires" expr ";"
enum := "tracked"? "enum" declname generics? "{" variant ("," variant)* ","? ("invariant" expr ";")* "}"
variant := ident ("{" fieldlist? ("invariant" expr ";")* dischreq? "}")?
fieldlist := field ("," field)* ","?
field := ("let" | "spec")? ident ":" type ("=" expr)? | "pad" intlit?
typealias := "type" declname generics? "=" type ";"
generics := "<" gparam ("," gparam)* ","? ">"
gparam := ident (":" type)? ("=" (type | gval))? | "{" ident (":" type)? "}"     (§7.6: {F} function-value; effects §3.7: G: Cap capability/handler; §7.7: x: T value generic)

capdecl := "capability" declname generics? "{" capmember* "}"
capmember := verifiedattr? ("fn" | "effect") ident generics? "(" params? ")" ("->" rettypes)?
  exclmember? contract* (";" | blockexpr)
exclmember := "excl" ("(" ident ("," ident)* ","? ")")?
capgroup := "capability" declname "=" "{" rowlist? "}" ";"
handlerdecl := "handler" declname generics? ("(" params? ")")? "for" qname tyargs? "{" handlermember* "}"
handlermember := ("fn" | "effect") ident generics? "(" params? ")" ("->" rettypes)? contract* blockexpr

fndecl := verifiedattr? fnqual? "fn" declname generics?
  "(" params? ")" ("->" rettypes)? ("/" "{" rowlist? "}")?
  contract* (blockexpr ("by" blockexpr ";"? )? | "by" blockexpr ";"? | ("=" strlit)? ";")
fnqual := "property"? "spec" | "export" strlit? | "extern" strlit?
  (an "extern" fndecl's row, if written, is "/" "{" "}", as in externmember)
programdecl := "program" declname generics? "(" params? ")" ("->" rettypes)?
  "/" "{" rowlist? "}" ("stack" "(" expr ")")? blockexpr ("by" blockexpr)?
proofdecl := verifiedattr? "proof" (declname generics?)? "(" params? ")"
  contract* (expr contract*)? ("by" blockexpr)? ";"?
verifiedattr := "verified" ("(" ident ("," ident)* ","? ")")?
rowlist := rowitem ("," rowitem)* ","?
rowitem := exclmember? qname tyargs?
contract := ("requires" | "ensures") expr ";"? | "decreases" expr ("by" blockexpr)? ";"?

externblock := "extern" strlit "{" externmember* "}"
externmember := "fn" declname "(" params? ")" ("->" rettypes)?
  ("/" "{" "}")? ("=" strlit)? ";"

params := param ("," param)* ","?
param := "var"? ident (":" type ("=" expr)?)?
rettypes := type ("," type)*
globaldecl := ("let" | "atomic") declname (":" type)? "=" expr ";"

type := lifetime? right? "tracked"? (prim | qname tyargs? | "(" type ")") postfix*
  | "const"? indextype | type "where" expr
lifetime := "'" ident     (§9.7: lifetime label, e.g. 'a, 'b)
right := "const" "append"? | "append" | "excl"     ("const append", "append", and "excl" qualify the first "&" postfix; T? counts as T&?)
indextype := ("u8" | "u16" | "u32" | "u64" | "i64") ("in" | "upto") poolpath
prim := "(" ")" | "bool" | "varint" | "i8" | "i16" | "i32" | "i64"
  | "u8" | "u16" | "u32" | "u64" | "f32" | "f64" | "int" | "nat" | "real"
  | "fn" ("(" types? ")" ("->" (type | "(" types ")"))? ("/" "{" rowlist? "}")?)?
types := type ("," type)*
tyargs := "<" genarg ("," genarg)* ","? ">"
genarg := type | gval
gval := literal | "-" (intlit | floatlit) | structlit | "(" expr ")"     (§7.7, §14.1: compound value expressions are parenthesized)
uint := "u8" | "u16" | "u32" | "u64" | "varint"
postfix := "[" expr "]" | "[" uint? "]" | "[" ".." expr? "]"
  | "[" ">" ".." "<"? "]" | "[" ":" "]"
  | "&" ("<" uint ("in" poolpath)? ">")? | "?" | ".." | "." ident
intlit := ([0-9] [0-9_]* | "0x" [0-9A-Fa-f_]+ | "0b" [01_]+) intsuffix?     (§2.2)
floatlit := ([0-9] [0-9_]* ("." [0-9_]+)? ([eE] [+-]? [0-9_]+)?
  | ("0x" | "0X") [0-9A-Fa-f_]+ ("." [0-9A-Fa-f_]+)? [pP] [+-]? [0-9_]+) floatsuffix?     (§2.2)
intsuffix := "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64"
floatsuffix := "f32" | "f64"
charlit := "'" ... "'"      (§2.2: a character literal, an integer constant)
```

Statements, expressions, and disambiguation rules continue in
[§14.1](14.1-statements-and-expressions.md).
