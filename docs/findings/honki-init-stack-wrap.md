# honki's --init-stack wraps an out-of-range value

`docs/design/07.1-commands.md` says `--init-stack` takes 1 to 2^46 and anything else is a usage error, but
`honki/driver/main.honk`'s `parse_lit` wraps on u64 overflow: `honki run --init-stack
18446744073709551621` runs with a budget of 5 (a `Check::stack` failure,
exit 1) instead of exiting 2. Fix: reject a literal that overflows u64.
