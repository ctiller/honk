#!/bin/sh
# Boots the hypervisor under QEMU with KVM and nested SVM (an AMD host),
# the guest a Linux bzImage and a busybox initramfs; serial on stdio.
# QEMU exits (s << 1) | 1 for the low byte s of the hypervisor's status: 85
# when the guest's init reports success (0x2a). Statuses of 0x100 and over
# (a guest reset, the hypervisor stopping the guest) share low bytes with
# guest statuses; the serial log names the reason.
#   KERNEL   a bzImage (required)
#   BUSYBOX  a static busybox (default /usr/bin/busybox)
#   INIT     the guest's /init (default tools/init; tools/init-spin tests
#            that the hypervisor takes the CPU back from a spinning guest)
# python3 builds the initramfs (tools/mkinitrd.py).
#   QEMU     qemu-system-x86_64 (default from PATH)
#   QEMU_ARGS extra QEMU options, e.g. -L for its firmware directory
#   OVMF     a directory with OVMF_CODE_4M.fd and OVMF_VARS_4M.fd
#            (default /usr/share/OVMF)
#   OUT      as for build.sh; T the timeout in seconds (default 120)
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
OUT=${OUT:-$root/target/os-hv}
KERNEL=${KERNEL:?set KERNEL to a bzImage}
QEMU=${QEMU:-qemu-system-x86_64}
OVMF=${OVMF:-/usr/share/OVMF}
cp "$KERNEL" "$OUT/esp/vmlinuz"
python3 -I "$here/tools/mkinitrd.py" "${BUSYBOX:-/usr/bin/busybox}" "${INIT:-$here/tools/init}" "$OUT/esp/initrd"
cp "$OVMF/OVMF_VARS_4M.fd" "$OUT/vars.fd"  # fresh: no boot entries left from other runs
exec timeout "${T:-120}" "$QEMU" $QEMU_ARGS -accel kvm -cpu host -m 1024 -nographic -no-reboot \
    -nodefaults -serial stdio -display none \
    -drive "if=pflash,format=raw,readonly=on,file=$OVMF/OVMF_CODE_4M.fd" \
    -drive "if=pflash,format=raw,file=$OUT/vars.fd" \
    -drive "if=none,id=esp,format=raw,readonly=on,file=fat:$OUT/esp" \
    -device virtio-blk-pci,drive=esp \
    -device isa-debug-exit,iobase=0xf4,iosize=0x04
