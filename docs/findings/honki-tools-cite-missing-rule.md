# honki's tools cite rules and a proposal that are not there

`honki/tools/fuzz_gate.sh` says "Every step runs under a memory cap with
no swap (docs/rules/README.md)" and `honki/tools/metamorphic.py` that
"every run on this host is capped (rules/README.md)", but
`docs/rules/README.md` (and the rest of `docs/rules/`) says nothing about
memory caps or swap. `honki/tools/metamorphic.py` also opens with "the
proposal's D5-D7", which no file in the repository defines.

Fix: drop the citations (the caps are the scripts' own choice) and the
proposal reference, or have the owner add the rule they cite.
