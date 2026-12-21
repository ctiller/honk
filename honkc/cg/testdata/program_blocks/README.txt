Programs that build and run themselves (language §11.3: each run is a program
of its own, on stacks of its own). Run from any directory with an already
built compiler, and optionally honki as the oracle:

python3 honkc/cg/testdata/program_blocks/run.py --honkc /abs/honkc [--honki /abs/honki]

Each case runs at c, x64 and ir, at -O0, -O1 and -O2.
self_run_deep runs one 40 and then 100 levels deep: the data stacks of each
run are a block of its own (the C wrapper's gs_program_block, be/lower's
gs_ir_program_stacks), so no count of the caller's stacks bounds the depth.
abort_nested aborts, and fails an index check, deep in nested runs: the
handler of Abort or of Check around the outermost run takes the failure
where it is, building its message on the caller's stacks; the blocks are released as the abort
unwinds, and the caller goes on and runs the program again.
No acceptance test, interpreter, or specification file is changed.
