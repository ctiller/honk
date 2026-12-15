# Assigning a fresh string to a `const u8[:]` variable

`var s = "";` makes `s` a `const u8[:]` (string literals,
`docs/design/language/09.5-writability.md`). Then:

```honk
var s = "";
s = f"{1}";   // or s = mk(); with fn mk() -> u8[>..]
print(s);
```

honki accepts both forms and prints `1`, at top level and inside `for`,
`if` or `while` bodies. honkc rejects them: "storing a reference rooted at
<temporary>, which does not outlive the destination (§9.2)".

For `s = mk()` the spec answers: `03.10-slices.md` says "Slicing a
temporary is an error (`let s: const u8[:] = make();`, §9.2)"; §9.2
Temporaries lists call results, and only callees and inner scopes of the
statement may hold a view of one. honki rejects `let s: const u8[:] =
mk();` but accepts `s = mk();`, which deviates from that text.

For the interpolated literal, §9.2's list of temporary-making forms does
not name it, and §9.2 records temporary roots as design debt. Its
`take(if c { f"a{n}" } else { f"b" })` example treats a branch's string as
ending with the branch, and §3.7 says the literal is constructed "directly
at its destination". honki accepts `let s: const u8[:] = f"{1}";` but
rejects `let s: const u8[:] = f"{1}"[..];` ("binding s to a slice rooted
at a temporary"), though §3.10's implicit conversion is that `[..]`.

Question: is an interpolated literal a temporary under §9.2, so that
storing it in an existing `const u8[:]` variable is an error?
