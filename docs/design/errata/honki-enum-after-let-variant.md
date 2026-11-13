# honki rejects a variant of an enum declared after a let

After `let geo = 1; ... enum geo { A, B }`, honki's `type_as_value` in
`honki/check/expr.honk` reports "geo is a type, not a value" at `geo.B`,
which names the enum's variant (language §11.1, §8). Fix: a variant's
qualifier is not a value use.
