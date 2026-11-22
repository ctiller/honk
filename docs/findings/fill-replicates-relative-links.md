# honki does not yet re-encode non-`self` relative links in fill literals

Language §3.9 (`docs/design/language/03.9-relative-references.md`) specifies
that fill literals `[v; n]` (§4.2) re-encode each replica's relative links
(`self` or outer targets) at that replica's own slot.

`tests/codegen/fill_evaluation.honk` (line 51: `grow.append([Node { tick(),
grow[0] }; 3])`) and `tests/typing/appended_literals.honk` (line 94:
`ns.append([Node { v: 4, next: ns[2] }; 2])`) cover this; `honki` currently
handles `self` fills but reports `does not define this yet` for outer-target
fills and non-fill appends there. Implement outer-target relative-link
re-encoding in `honki` so both cases pass.
