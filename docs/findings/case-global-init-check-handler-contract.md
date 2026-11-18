# Global-initializer `Check` handler omits `contract`

`tests/globals/global_init_with_check_ok.honk` expects success, but its
`with Check { ... }` handler implements seven members and not
`contract`, which `docs/design/03.3-check-effect.md` declares among
`Check`'s eight. `docs/design/03-effects-and-lowering.md` §3.1 says a
handler "implements every member of a capability and no other", so the
program is invalid and `honki` rejects it ("handler for Check does not
implement contract") before reaching the compile-time evaluation the case
tests. Among the ok cases it is the only `Check` handler lacking
`contract`; the rejection cases `tests/coverage/eff_with_check_no_members.honk`
and `tests/effects/check_handler_incomplete_reject.honk` omit members on
purpose.

Fix: add `effect contract(msg: const u8[:]) { unwind -2 }` to the handler,
keeping the `-1` oracle.
