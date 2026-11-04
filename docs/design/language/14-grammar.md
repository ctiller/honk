# 14. Grammar

```text
sourcefile := frontmatter? program
frontmatter:= "---" eol frontentry* "---" eol
frontentry := ident ":" frontval ("," | eol)?
frontval   := literal | "[" (frontval ("," frontval)* ","?)? "]" | "{" frontentry* "}"

program    := namespace? topdecl*
namespace  := "namespace" ident ";"
topdecl    := import | "pub"? (struct | enum | typealias | fndecl
            | effectdecl | handlerdecl | globaldecl) | externblock

import     := "import" "."? ident ("." ident)* ";" | "import" ident "from" strlit ";"
declname   := ident | ident "::" ident | "::" ident
qname      := ident | ident "::" ident | "::" ident
poolpath   := qname ("." ident)*

struct     := "tracked"? "root"? "struct" declname generics? "{" fieldlist? dischreq? "}"
dischreq   := "discharge" "requires" expr ";"
enum       := "tracked"? "enum" declname generics? "{" variant ("," variant)* ","? "}"
variant    := ident ("{" fieldlist? dischreq? "}")?
fieldlist  := field ("," field)* ","?
field      := ("let" | "const")? ident ":" type ("=" expr)? | "pad" intlit?
typealias  := "type" declname "=" type ";"
generics   := "<" ident (":" type)? ("," ident (":" type)?)* ","? ">"

effectdecl := "effect" declname generics? "{" effectmember* "}"
effectmember := "fn" ident generics? "(" params? ")" ("->" rettypes)? contract* ";"
handlerdecl:= "handler" declname ("(" params? ")")? "for" qname tyargs? "{" handlermember* "}"
handlermember := "fn" ident "(" params? ")" blockexpr

fndecl     := verifiedattr? fnqual* fnkind declname generics?
              "(" params? ")" ("->" rettypes)? ("/" "{" effectlist? "}")?
              contract* (blockexpr | ("=" strlit)? ";")
fnkind     := "fn" | "thread_fn"
fnqual     := "property"? "spec" | "proof" | "checkfree" | "export" strlit?
            | "extern" strlit? | "simd" | "inline" | "recursive"
verifiedattr := "verified" ("(" ident ("," ident)* ","? ")")?
effectlist := qname tyargs? ("," qname tyargs?)* ","?
contract   := ("requires" | "ensures" | "decreases") expr ";"?

externblock:= "extern" strlit "{" externmember* "}"
externmember := "fn" declname "(" params? ")" ("->" rettypes)? ("=" strlit)? ";"

params     := param ("," param)* ","?
param      := "var"? "tracked"? ident (":" type ("=" expr)?)?
rettypes   := type ("," type)*
globaldecl := ("let" | "var" | "const") declname (":" type)? ("=" expr)? ";"

type       := "const"? "tracked"? (prim | qname tyargs? | "(" type ")") postfix*
            | "const"? indextype | type "where" expr
indextype  := ("u8" | "u16" | "u32" | "u64" | "i64") ("in" | "upto") poolpath
prim       := "bool" | "varint" | "i8" | "i16" | "i32" | "i64"
            | "u8" | "u16" | "u32" | "u64" | "f32" | "f64"
            | "fn" ("(" types? ")" ("->" (type | "(" types ")"))?)?
types      := type ("," type)*
tyargs     := "<" type ("," type)* ","? ">"
uint       := "u8" | "u16" | "u32" | "u64" | "varint"
postfix    := "[" expr "]" | "[" uint? "]" | "[" ".." expr? "]"
            | "[" ">" ".." "<"? "]" | "[" ":" "]"
            | "&" ("<" uint ("in" poolpath)? ">")? | "?" | ".." | "." ident
            | "/" (qname tyargs? | "{" effectlist? "}")

stmt       := fndecl | decl | assign | incdec | guardstmt | deferstmt
            | contractstmt | assertstmt | calcstmt | revealstmt | exprstmt
decl       := ("let" | "var" | "const") identlist (":" type)? (("=" | ".=") exprlist)? ";"
identlist  := ident ("," ident)*
exprlist   := expr ("," expr)*
assign     := lvalue ("," lvalue)+ "=" exprlist ";" | lvalue assignop expr ";"
lvalue     := postfixe
assignop   := "=" | ".=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>="
incdec     := lvalue ("++" | "--") ";"
exprstmt   := expr ";"?
guardstmt  := "guard" expr ("else" blockexpr | ";")
deferstmt  := "defer" (blockexpr | assign | incdec | exprstmt)
contractstmt := ("invariant" | "decreases") expr ";"
assertstmt := "assert" expr ("by" blockexpr)? ";"
calcstmt   := "calc" "{" calcstep* "}"
calcstep   := expr? ("==" | "<=" | "<" | ">=" | ">") expr ("by" blockexpr)? ";"
revealstmt := ("reveal" | "hide") qname ";"

expr       := withexpr | proofexpr | control | binary
withexpr   := "with" (qname ("(" args? ")")? | qname tyargs? "{" handlermember* "}") blockexpr
proofexpr  := expr "by" blockexpr

control    := ifexpr | matchexpr | blockexpr | loops | jumps
ifexpr     := "if" expr blockexpr ("else" (ifexpr | blockexpr))?
loops      := ("while" expr | "for" forbind "in" iter | constfor | "loop") blockexpr
forbind    := "&"? ident (":" type)? ("," ident (":" type)?)?
iter       := expr | expr ".." expr
constfor   := "const" "for" "<" ident ("," ident)* ","? ">" "in" constiter
constiter  := ("fields" | "variants" | "types") tyargs | arraylit
jumps      := "return" exprlist? ("from" qname)? | "break" expr? | "continue"
matchexpr  := "match" expr "{" matchitem ("," matchitem)* ","? "}"
matchitem  := arm | constfor "{" arm ("," arm)* ","? "}"
arm        := pattern "=>" expr
pattern    := ident "&"? ident | item ("," item)* | "_"
item       := bound (".." bound)?
bound      := "-"? (intlit | qname)
blockexpr  := "block"? "{" stmt* expr? "}"

binary     := (precedence climbing; tightest to loosest)
   postfixe:= primary ("(" args ")" trailingblock?
            | "[" sliceargs "]" | "." ident | "as" "!"? type)*
   unary   := ("-" | "!" | "~" | "&") unary | postfixe
   levels  := * / %  ->  + -  ->  << >>  ->  &  ->  ^  ->  |
            ->  < <= > >=  ->  == != .== .!=  ->  &&  ->  ||
primary    := literal | qname | "null" | "self" | "(" expr ")"
            | arraylit | structlit | genericcall
literal    := intlit | floatlit | strlit | "true" | "false"
genericcall:= qname tyargs "(" args ")" trailingblock?
trailingblock := "{" (params "=>")? stmt* expr? "}"
sliceargs  := expr | slicebound? ".." slicebound?
slicebound := "^"? expr
args       := (expr ("," expr)* ","?)?
arraylit   := "[" (exprlist ","? | expr ";" expr | ".." expr)? "]"
structlit  := (qname tyargs? | varianttype) "{" (fieldinits | fieldinits? "..")? "}"
varianttype:= qname tyargs? "." ident
fieldinits := fieldinit ("," fieldinit)* ","?
fieldinit  := (ident ":")? expr | constfor "{" fieldinits "}"
```

### Parsing disambiguation rules

* **Block ambiguities**: struct literals and trailing blocks are forbidden in
  `if`, `while`, `for`, `match`, and `guard` scrutinees.
* **Statement endings**: block-ended statements (`}`) need no `;` (§2.3).
* **Generic call vs `<`**: `f<` commits to type arguments only before `(`, `{`,
  `.ident {`, or in `const for` iterators (`fields<...>`, `variants<...>`,
  `types<...>`, §6.5, §7.7); otherwise `<` is comparison.
* **Relative references**: `T&<u8>` tokenizes as `&` `<` in type context only.
* **Ranges**: `a..b` exists only in `for` headers, slice brackets, and `match` arms.
* **Function types**: multiple return types in function types require parentheses:
  `fn(i64) -> (i64, bool)`.
* **Optionals**: `T&?` normalizes to `T?`; `T??` is a compile error.
* **Contextual keywords**: `from`, `where`, and `by` remain valid identifiers;
  `return E from f` is recognized by the identifier following `from`.
