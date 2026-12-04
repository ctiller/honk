#!/usr/bin/env python3
"""Create disposable localhost credentials and verify the Honk RSA signature."""
import argparse
import datetime
import hashlib
import ipaddress
import os
from pathlib import Path
import subprocess
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import rsa, padding, utils
from cryptography.x509.oid import NameOID


def write_key(path, key):
    numbers = key.private_numbers()
    raw = numbers.public_numbers.n.to_bytes(256, 'big') + numbers.d.to_bytes(256, 'big')
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, 'wb') as f:
        f.write(raw)


def differential(executable, output, initial_key):
    checks = 0
    for index in range(4):
        key = initial_key if index == 0 else rsa.generate_private_key(public_exponent=65537, key_size=2048)
        path = output / f'differential-{index}.key'
        write_key(path, key)
        for case in range(6):
            digest = hashlib.sha256(f'RSA differential {index}/{case}'.encode()).digest()
            salt = [bytes(32), bytes([255]) * 32, bytes(range(32)), bytes([0x55]) * 32,
                    bytes([0xaa]) * 32, os.urandom(32)][case]
            result = subprocess.run([executable, str(path), digest.hex(), salt.hex()],
                                    check=True, capture_output=True, text=True, timeout=120)
            signature = bytes.fromhex(result.stdout.strip())
            key.public_key().verify(signature, digest,
                                    padding.PSS(mgf=padding.MGF1(hashes.SHA256()), salt_length=32),
                                    utils.Prehashed(hashes.SHA256()))
            checks += 1
        result = subprocess.run([executable, str(path), 'corrupt'], check=True,
                                capture_output=True, text=True, timeout=120)
        assert result.stdout.strip() == 'REJECT', 'corrupted exponent released a signature'
        checks += 1
    print(f'{checks} RSA differential and corrupted-key rejection checks passed')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('executable')
    p.add_argument('output', type=Path)
    args = p.parse_args()
    args.output.mkdir(mode=0o700, parents=True, exist_ok=True)
    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    key_path = args.output / 'localhost.key'
    write_key(key_path, key)
    name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, 'localhost')])
    now = datetime.datetime.now(datetime.timezone.utc)
    cert = (x509.CertificateBuilder().subject_name(name).issuer_name(name)
            .public_key(key.public_key()).serial_number(x509.random_serial_number())
            .not_valid_before(now - datetime.timedelta(minutes=5))
            .not_valid_after(now + datetime.timedelta(days=2))
            .add_extension(x509.SubjectAlternativeName([x509.DNSName('localhost'),
                           x509.IPAddress(ipaddress.ip_address('127.0.0.1'))]), critical=False)
            .sign(key, hashes.SHA256()))
    (args.output / 'localhost.der').write_bytes(cert.public_bytes(serialization.Encoding.DER))
    (args.output / 'localhost.pem').write_bytes(cert.public_bytes(serialization.Encoding.PEM))
    p = subprocess.run([args.executable, str(key_path)], capture_output=True,
                       text=True, timeout=120, check=True)
    signature = bytes.fromhex(p.stdout.strip())
    key.public_key().verify(signature, b'Honk certificate verification test',
                            padding.PSS(mgf=padding.MGF1(hashes.SHA256()), salt_length=32), hashes.SHA256())
    print('RSA-PSS-SHA256 signature independently verified; disposable localhost certificate created')
    differential(args.executable, args.output, key)


if __name__ == '__main__':
    main()
