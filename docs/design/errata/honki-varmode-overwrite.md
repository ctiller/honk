# honki overwrites a variable, non-resizable variant

honki accepts `var x: L.. = L.Cell { v: 4 }; x = L.Cell { v: 5 };` where
`L` is variable but not resizable (`Many { xs: u8[] }`); language §3.5
forbids overwriting a variant in place unless the ADT is resizable, and
honk0 and honkc reject it.
