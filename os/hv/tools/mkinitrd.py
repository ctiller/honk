# Writes a gzip'd newc cpio initramfs: busybox, its applet links, and /init.
import gzip, os, sys
busybox, init, out = sys.argv[1], sys.argv[2], sys.argv[3]
ents = []
ino = [1]
def add(name, mode, data=b""):
    ino[0] += 1
    ents.append((name, mode, data, ino[0]))
for d in ["bin", "sbin", "dev", "proc", "sys", "tmp", "etc"]:
    add(d, 0o040755)
add("bin/busybox", 0o100755, open(busybox, "rb").read())
for a in ["sh", "ls", "cat", "echo", "mount", "uname", "dd", "printf", "sleep", "poweroff",
          "reboot", "dmesg", "ps", "free", "date", "seq", "head", "true", "grep"]:
    add("bin/" + a, 0o120777, b"busybox")
add("init", 0o100755, open(init, "rb").read())
buf = bytearray()
def rec(name, mode, data, i):
    nb = name.encode() + b"\0"
    h = "070701" + "".join("%08x" % v for v in
        [i, mode, 0, 0, 1, 0, len(data), 0, 0, 0, 0, len(nb), 0])
    buf.extend(h.encode() + nb)
    while len(buf) % 4: buf.append(0)
    buf.extend(data)
    while len(buf) % 4: buf.append(0)
for e in ents: rec(*e)
rec("TRAILER!!!", 0, b"", 0)
open(out, "wb").write(gzip.compress(bytes(buf), 9))
