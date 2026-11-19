# §7.7 contradicts itself on blanks in comments and raw strings

`docs/design/07.7-formatting.md` keeps "the comments' text" and ends lines
"without trailing blanks". honkfmt strips `// note   ` to `// note`,
re-indents a moved block comment's later lines, and keeps a raw string
line's trailing blanks, as its value requires; `residue` in
`honkfmt/demand/fmt.honk` ignores blanks inside comments. Say that a
comment's trailing blanks and a moved block comment's indentation may
change, and that raw string lines keep their blanks.
