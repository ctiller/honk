# --init-stack's value syntax

`docs/design/07.1-commands.md` takes "a decimal integer from 1 to 2^46", which the compilers
read differently: `check --init-stack +5 <file>` reads as 5 in honk0
(status 1, `Check::stack`) and is a usage error in honkc (status 2,
"invalid argument: +5"). Fix: say whether a sign is allowed, and make the
other compiler agree.
