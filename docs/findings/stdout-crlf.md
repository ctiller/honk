# Exact stdout and `\r\n`

`docs/rules/testing.md`: ok-case stdout is compared "exactly", yet every runner reads
`\r\n` as `\n` first; a case expecting `hi\n` passes on output `hi\r\n`.
