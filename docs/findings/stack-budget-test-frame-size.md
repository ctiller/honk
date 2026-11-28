# A stack-budget test that depends on the native frame size

`tests/coverage/cgn_program_stack_no_params.honk` expects `depth(1000)` to
overflow a program's `stack(1 << 12)` budget (exit 70), on the reasoning that
"a thousand activations do not fit 4 KiB". 10-compilation-model.md says
"Frame-size and stack measurement are target- and implementation-defined".

On x64, honkc self-inlines `depth` once (two levels per native call) and a
backend change that drops SysV's 16-byte frame alignment where no SysV call
returns (held back; a sequel to be/MACHINE.md §8) leaves `depth` with no frame at
all: 500 native activations of 8 bytes, 4000 bytes, which fit 4096. The
program then prints "b" and exits 0. The change is held back for this test
only (it cuts bintrees' instructions by 2.7% more).

Questions: is the expected overflow a property of the language (then what
makes 1000 activations exceed 4 KiB whatever the frame size?), or of today's
frames (then may the test use a depth no implementation can fit, such as
`depth(100000)` under `stack(1 << 12)`)?
