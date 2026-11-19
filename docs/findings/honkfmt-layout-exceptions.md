# honkfmt breaks three layout rules of §7.7

`docs/design/07.7-formatting.md` says a comment line is indented as the
line after it would be, `else` follows the `}` before it, and a multi-line
raw string or block comment moves with its line. honkfmt (d7eab09c) puts a
comment before a block's `}` one level inside it (`honkfmt/testdata/lines.out`),
keeps `else` on its own line when a comment lies between it and `}`, and
leaves a raw string's or block comment's lines in place when its line moves
left by more than their indentation (`let t = """` from 12 to 4 columns,
content at 2). State these exceptions in §7.7, or change honkfmt to match.
