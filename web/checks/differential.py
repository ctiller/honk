#!/usr/bin/env python3
"""Compare the compiled Honk primitives with independent cryptography oracles."""
import argparse
import random
import subprocess
from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey, X25519PublicKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('executable')
    args = ap.parse_args()
    rng = random.Random(9846)
    count = 0

    def run(op, *values):
        nonlocal count
        p = subprocess.run([args.executable, op, *(v.hex() for v in values)],
                           capture_output=True, text=True, timeout=10, check=True)
        count += 1
        return p.stdout.strip()

    for _ in range(32):
        secret, peer_secret = rng.randbytes(32), rng.randbytes(32)
        key = X25519PrivateKey.from_private_bytes(secret)
        peer = X25519PrivateKey.from_private_bytes(peer_secret).public_key()
        public = peer.public_bytes(Encoding.Raw, PublicFormat.Raw)
        assert run('x25519', secret, public) == key.exchange(peer).hex()
        assert run('x25519', secret, bytes([9]) + bytes(31)) == key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw).hex()
        # RFC 7748 ignores the high bit of the received u coordinate.
        masked = public[:31] + bytes([public[31] | 128])
        assert run('x25519', secret, masked) == key.exchange(peer).hex()

    for size in [0, 1, 15, 16, 17, 31, 32, 63, 64, 65, 255, 1024, 16384]:
        for aad_size in [0, 5, 16, 17]:
            key, nonce = rng.randbytes(32), rng.randbytes(12)
            aad, message = rng.randbytes(aad_size), rng.randbytes(size)
            reference = ChaCha20Poly1305(key).encrypt(nonce, message, aad)
            assert run('seal', key, nonce, aad, message) == reference.hex(), (size, aad_size)
            assert run('open', key, nonce, aad, reference) == message.hex()
            for index in sorted({0, len(reference) - 1, len(reference) - 16}):
                damaged = bytearray(reference)
                damaged[index] ^= 1
                assert run('open', key, nonce, aad, bytes(damaged)) == 'REJECT'
            assert run('open', key, nonce, aad + b'\x00', reference) == 'REJECT'
            wrong_nonce = bytes([nonce[0] ^ 1]) + nonce[1:]
            assert run('open', key, wrong_nonce, aad, reference) == 'REJECT'
    print(f'{count} X25519/AEAD differential and tamper checks passed')


if __name__ == '__main__':
    main()
