// The hand-written aarch64 harness every test module is linked with
// (ld.lld): an entry point, so the executable is complete, and the
// functions the test modules declare without a body. A declared
// function's stub is `udf #257`, the interpreter's code for calling
// one (ir::RUN_EXTERN), so the simulator's outcome matches.
        .text
        .globl  _start
        .type   _start, %function
_start:
        mov     x0, #0
        mov     x8, #93         // exit(0)
        svc     #0

        .weak   ext             // weak: a module may define its own ext
        .type   ext, %function
ext:
        udf     #257
