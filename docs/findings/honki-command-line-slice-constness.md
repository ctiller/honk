# Command-line strings are stored in writable slice slots

`honki/driver/main.honk` declares `args: const u8[:][:]` at line 76,
then declares `pos: u8[:][>..]` at line 84 and pushes `args[i]` at
line 106. `docs/design/language/11.1-modules-and-globals.md` specifies
main's argument type; `docs/design/language/09.5-writability.md` forbids
storing its read-only strings in writable slice slots.

A compiler that preserves main's declared parameter type rejects that push:
`storing a read-only slice of type const u8[:] in a slot of type u8[:]`.
The existing main lowering masks this by binding args to the mutable array
returned by its implementation helper. The corrected lowering passes
`tests/programs/main_args_forwarded.honk` but exposes this driver error
when building `honki/driver/main.honk`.

Declare `pos: const u8[:][>..]`; its consumers only read the strings.
