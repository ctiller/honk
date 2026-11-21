# A store summary misses a parameter a nested function assigns to a captured local

`honki/check/storesum.honk` builds a function's store summary from the
names its stored values mention and the locals their initializers name;
an assignment a nested function makes to a captured local is not one.
Language §7.5 and §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`):
after `grab()` runs, `t` views `s`, so storing `t` into `kept` stores a view
rooted at the caller's argument, which must outlive `kept`. honki accepts
both programs below (`honki check` exits 0) and `honki run` reports
"honki: stuck", reading the released `word`:

```honk
struct Fragment { text: const u8[:] }
fn choose(s: const u8[:], kept: Fragment[>..]&) {
    var t: const u8[:] = "x";
    fn grab() -> bool { t = s; true }
    kept.push(Fragment { text: if grab() { t } else { "b" } });
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var kept: Fragment[>..] = [];
    { var word: u8[>..] = []; word.append("goose"); choose(word[..], kept); }
    print(f"{kept[0].text}");
}
import os;
```

and the same with `text: { let q = grab(); t }`. Each needs a reject
case. Fix: treat a captured local a nested function of the same top
function assigns as an alias of what that assignment's value names.
