# `honkfmt --check` on stdin prints formatted output and exits 0

Tools §7.7 (`docs/design/07.7-formatting.md`) specifies that `honkfmt --check`
with no paths prints `<stdin>` and exits 1 when standard input is not in
canonical form (and exits 0 when canonical), and that explicitly named files
are formatted regardless of extension.

`honkfmt` currently prints the formatted text and exits 0 on non-canonical
stdin under `--check`. Fix `honkfmt` to emit `<stdin>` and exit 1 on
non-canonical stdin under `--check`, and add tool cases under `tests/tools/`
covering `--check` on stdin and formatting an explicitly named non-`.honk`
file.
