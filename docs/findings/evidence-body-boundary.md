# Which braces stop expression evidence

`docs/design/04.8-evidence-scope.md` says expression evidence "does not
reach into `{ ... }` bodies" without listing them. Each of these has two
readings:

```honk
(match k { 0 => a[i], _ => 0 })⚠️   // is the arm list a body?
S { f: a[i] }⚠️                     // are struct-literal braces a body?
f"{a[i]}"⚠️                         // are interpolation braces a body?
```

Fix: name the stopping constructs exhaustively (blocks and the bodies of
`if`, `match` arms, loops, nested functions, function blocks, handlers),
saying whether literal and interpolation braces stop it.
