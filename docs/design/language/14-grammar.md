# 14. Grammar

```text
sourcefile := frontmatter? module
frontmatter := "---" eol frontentry* "---" eol
frontentry := ident ":" frontval ("," | eol)?
frontval := literal | "[" (frontval ("," frontval)* ","?)? "]" | "{" frontentry* "}"

module := namespace? topdecl*
namespace := "namespace" ident ";"
topdecl := import | verifiedattr ";" | "pub"? (struct | enum | typealias
  | fndecl | programdecl | proofdecl | effectdecl | effectgroup | handlerdecl
  | globaldecl) | externblock

import := "import" "."? ident ("." ident)* ";" | "import" ident "from" strlit ";"
declname := ident | ident "::" ident | "::" ident
qname := ident | ident "::" ident | "::" ident
poolpath := qname ("." ident)*

struct := "tracked"? "root"? "struct" declname generics? (";" | "{" fieldlist? structtail* "}")
structtail := "invariant" expr ";" | dischreq | ".."
dischreq := "discharge" "requires" expr ";"
enum := "tracked"? "enum" declname generics? "{" variant ("," variant)* ","? ("invariant" expr ";")* "}"
variant := ident ("{" fieldlist? dischreq? "}")?
fieldlist := field ("," field)* ","?
field := ("let" | "const" | "spec")? ident ":" type ("=" expr)? | "pad" intlit?
typealias := "type" declname "=" type ";"
generics := "<" ident (":" type)? ("," ident (":" type)?)* ","? ">"

effectdecl := "effect" declname generics? "{" effectmember* "}"
effectmember := "fn" ident generics? "(" params? ")" ("->" rettypes)?
  ("requires" ("resumption" | "termination"))? contract* (";" | blockexpr)
effectgroup := "effect" declname "=" "{" effectlist? "}" ";"
handlerdecl := "handler" declname ("(" params? ")")? "for" qname tyargs? "{" handlermember* "}"
handlermember := "fn" ident "(" params? ")" blockexpr

fndecl := verifiedattr? fnqual* "fn" declname generics?
  "(" params? ")" ("->" rettypes)? ("/" "{" effectlist? "}")?
  contract* (blockexpr ("by" blockexpr)? | "by" blockexpr | ("=" strlit)? ";")
fnqual := "property"? "spec" | "export" strlit? | "extern" strlit?
programdecl := "program" declname "(" params? ")" ("->" rettypes)?
  "/" "{" effectlist? "}" ("stack" "(" expr ")")? blockexpr
proofdecl := verifiedattr? "proof" (declname generics?)? "(" params? ")"
  contract* (expr contract*)? ("by" blockexpr)? ";"?
verifiedattr := "verified" ("(" ident ("," ident)* ","? ")")?
effectlist := qname tyargs? ("," qname tyargs?)* ","?
contract := ("requires" | "ensures" | "decreases") expr ";"?

externblock := "extern" strlit "{" externmember* "}"
externmember := "fn" declname "(" params? ")" ("->" rettypes)?
  ("/" "{" "}")? ("=" strlit)? ";"

params := param ("," param)* ","?
param := "var"? "tracked"? ident (":" type ("=" expr)?)?
rettypes := type ("," type)*
globaldecl := ("let" | "const" | "atomic") declname (":" type)? ("=" expr)? ";"

type := "const"? "tracked"? (prim | qname tyargs? | "(" type ")") postfix*
  | "const"? indextype | type "where" expr
indextype := ("u8" | "u16" | "u32" | "u64" | "i64") ("in" | "upto") poolpath
prim := "bool" | "varint" | "i8" | "i16" | "i32" | "i64"
  | "u8" | "u16" | "u32" | "u64" | "f32" | "f64"
  | "fn" ("(" types? ")" ("->" (type | "(" types ")"))?)?
types := type ("," type)*
tyargs := "<" type ("," type)* ","? ">"
uint := "u8" | "u16" | "u32" | "u64" | "varint"
postfix := "[" expr "]" | "[" uint? "]" | "[" ".." expr? "]"
  | "[" ">" ".." "<"? "]" | "[" ":" "]"
  | "&" ("<" uint ("in" poolpath)? ">")? | "?" | ".." | "." ident
  | "/" (qname tyargs? | "{" effectlist? "}")
```

Statements, expressions, and disambiguation rules continue in
[§14.1](14.1-statements-and-expressions.md).
