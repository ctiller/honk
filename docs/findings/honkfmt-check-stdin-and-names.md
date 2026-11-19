# §7.7 leaves `--check` on standard input and non-`.honk` names open

`docs/design/07.7-formatting.md` has `--check` list files and exit 1 when
it lists one, and format "each `.honk` file named". `honkfmt --check` with
no paths prints the formatted text and exits 0 for non-canonical input, and
`honkfmt named.txt` rewrites that file. Options: `--check` on standard
input lists `<stdin>` and exits 1, or is a usage error; a named file is
formatted whatever its extension, or skipped unless it ends in `.honk`.
