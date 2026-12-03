#!/usr/bin/env python3
"""Create disposable localhost credentials and verify the Honk RSA signature."""
import argparse
import datetime
import ipaddress
import os
from pathlib import Path
import subprocess
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import rsa, padding
from cryptography.x509.oid import NameOID


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('executable')
    p.add_argument('output', type=Path)
    args = p.parse_args()
    args.output.mkdir(mode=0o700, parents=True, exist_ok=True)
    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    numbers = key.private_numbers()
    raw = numbers.public_numbers.n.to_bytes(256, 'big') + numbers.d.to_bytes(256, 'big')
    key_path = args.output / 'localhost.key'
    fd = os.open(key_path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, 'wb') as f:
        f.write(raw)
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


if __name__ == '__main__':
    main()
