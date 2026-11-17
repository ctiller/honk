# `hoisted_branch_check`'s shared check

`tests/optimizer/hoisted_branch_check.honk`: a later tail-loop check gives
the same exit and stdout, so the else arm's shared check is unevidenced.
