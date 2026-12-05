# Evidence followed by a block shares a line

`docs/design/07.7-formatting.md` requires each statement to start its own
line. Given `fn p() {} program main() / {} { 9 by p() {} }`, the formatter
keeps `9 by p() {}` on one line, although the evidence ends at `)` and
the empty block is a separate statement (§4.7 and language §2.3).

The braced form also leaves the next block on the evidence's closing
line: `9 by { p(); } {}` formats with `} {}`. A nonempty following block
likewise opens on the preceding evidence's line. This defect therefore
also affects existing braced evidence.

`honkfmt/fmt/reflow.honk` must distinguish a following standalone block
from an attached block and put the standalone statement on its own line.
Add both braced and concise golden cases, including empty blocks.
