# `FileInfo.mode`: permission bits or mode bits

`docs/design/03.5-platform-effects.md` says `mode` is a file's "permission
bits as POSIX numbers them". POSIX defines file permission bits as the nine
owner/group/other bits (0777), and file mode bits as those plus S_ISUID,
S_ISGID and S_ISVTX (07777). os's default `Fs::stat` returns
`st_mode & 07777`: `/tmp` gives 1023 (0o1777), and a 4755 file gives 2541.
No case pins either reading (`tests/stdlib/stdlib_os_stat.honk` tests only
bit 0o200).

Options: say "mode bits (07777)", or keep "permission bits" and mask 0777
(and add a sticky-directory case).
