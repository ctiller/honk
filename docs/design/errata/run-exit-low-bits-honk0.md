# honk0 run does not keep the low 8 bits of an exit code

Tools §7.3 has `run` exit with the low 8 bits of the program's exit code,
but `honk0 run` exits 0 for -3 and 255 for 300 and 256, though the binary
`honk0 build` makes exits 253 for -3; no tool case covers the rule. Fix:
make `honk0 run` keep the low 8 bits, and add a run tool case.
