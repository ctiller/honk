# Function-value store case points at whitespace

`tests/errors_tc/spec_depth_function_value.honk` expects its rejection at
25:35, the space between `H` and `{` in `hs.push(H { s: it })`: no token
starts there. The store it describes is of the block's parameter `it`,
which starts at 25:41; `honk0` and `honkc` both report 25:41, as `honki`
does, and the sibling cases `tests/errors_tc/spec_depth_nested_fn.honk`
and `tests/errors_tc/spec_depth_global.honk` put the same store at the
stored parameter (17:46).

Fix: set `column: 41`.
