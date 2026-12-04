#!/usr/bin/env python3
"""Convert an issued PEM certificate and RSA key for the Honk TLS server.

Requires Python cryptography for provisioning only. The server uses Honk crypto.
Run again after each certificate renewal, using a new output directory, and
install the resulting server.key and chain.der together before accepting new
connections. Manual DNS validation does not provide automatic renewal.
"""
import argparse
import datetime
import os
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import rsa


def export(private_key, fullchain, output, domains):
    key = serialization.load_pem_private_key(private_key.read_bytes(), password=None)
    if not isinstance(key, rsa.RSAPrivateKey) or key.key_size != 2048:
        raise ValueError('the Honk server requires an RSA-2048 private key')
    numbers = key.private_numbers()
    if numbers.public_numbers.e != 65537:
        raise ValueError('the Honk server requires RSA public exponent 65537')
    certs = x509.load_pem_x509_certificates(fullchain.read_bytes())
    if (not certs or not isinstance(certs[0].public_key(), rsa.RSAPublicKey)
            or certs[0].public_key().public_numbers() != numbers.public_numbers):
        raise ValueError('leaf certificate does not match the private key')
    now = datetime.datetime.now(datetime.timezone.utc)
    for cert in certs:
        if not cert.not_valid_before_utc <= now < cert.not_valid_after_utc:
            raise ValueError('certificate chain contains a certificate outside its validity period')
    names = certs[0].extensions.get_extension_for_class(
        x509.SubjectAlternativeName).value.get_values_for_type(x509.DNSName)
    if any(domain not in names for domain in domains):
        raise ValueError('certificate does not cover every requested domain')
    chain = b''.join(cert.public_bytes(serialization.Encoding.DER) for cert in certs)
    if len(chain) > 12000:
        raise ValueError('certificate chain exceeds the Honk server limit')
    raw = (numbers.public_numbers.n.to_bytes(256, 'big')
           + numbers.d.to_bytes(256, 'big'))
    output.mkdir(mode=0o700)
    for name, data in [('server.key', raw), ('chain.der', chain)]:
        fd = os.open(output / name, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as handle:
            handle.write(data)
    print(f'Credentials exported to {output}')
    print(f'Certificate expires: {certs[0].not_valid_after_utc.isoformat()}')
    print('Renew the certificate and reinstall both credential files before expiry.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--private-key', required=True, type=Path)
    parser.add_argument('--fullchain', required=True, type=Path)
    parser.add_argument('--domain', required=True, action='append')
    parser.add_argument('--output', required=True, type=Path,
                        help='new directory; its parent must exist')
    args = parser.parse_args()
    export(args.private_key, args.fullchain, args.output, args.domain)


if __name__ == '__main__':
    main()
