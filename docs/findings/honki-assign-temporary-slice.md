# Assigning a fresh string to a `const u8[:]` variable

`var s = "";` makes `s` a `const u8[:]` (string literals,
`docs/design/language/09.5-writability.md`). Then:

```honk
var s = "";
s = f"{1}";   // or s = mk(); with fn mk() -> u8[>..]
print(s);
```

honki accepts this and prints `1`, at top level and inside `for`, `if` or
`while` bodies. It also accepts `let s: const u8[:] = f"{1}";`, but it
rejects `let s: const u8[:] = mk();` ("rooted at <temporary>"). honkc
rejects all four forms: "storing a reference rooted at <temporary>, which
does not outlive the destination (§9.2)".

`docs/design/language/03.10-slices.md` says "Slicing a temporary is an
error (`let s: const u8[:] = make();`, §9.2)". Language §9.2 Temporaries
says a temporary lasts for the rest of its statement, and only callees and
inner scopes of that statement may hold a view of it. The interpolated
literal is not in §9.2's list of temporary-making forms, but §9.2's
`take(if c { f"a{n}" } else { f"b" })` example treats a branch's string as
ending with the branch. §3.7 says an interpolated literal is constructed
"directly at its destination", and a slice cannot hold the string.

Question: is an interpolated literal or call result given to an existing
`const u8[:]` variable an error, as honkc says, or does it store a view of
storage that outlives the statement?
