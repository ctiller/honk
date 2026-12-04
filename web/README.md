# Honk website

* [Site](site/index.html), [styles](site/style.css), [specification renderer](build_site.py)
* [HTTP server](server/main.honk), [HTTPS server](server/https.honk), [Linux sockets](net/net.honk)
* [TLS handshake](tls/handshake.honk), [record layer](tls/record.honk)
* [Key derivation](tls/kdf.honk), [X25519](tls/x25519.honk), [ChaCha20-Poly1305](tls/aead.honk), [RSA-PSS](tls/rsa.honk)
* [Build and packaging](build.py), [socket unit](deploy/honk-site.socket), [connection unit](deploy/honk-site@.service)
* [Certificate conversion](deploy/export_credentials.py), [first installation](deploy/install.sh), [server upgrade](deploy/upgrade.sh)
* [User installation without sudo](deploy/install-user.sh), [user HTTPS socket](deploy/user/honk-site.socket), [user connection service](deploy/user/honk-site@.service)
* [Known vectors](checks/crypto.honk), [differential checks](checks/differential.py), [RSA check](checks/rsa.py), [HTTPS checks](checks/https.py)
* [Native build and check runner](checks/run.py), [socket activation checks](checks/activation.py), [TLS state checks](checks/tls_state.py)
* [Server latency measurements](checks/latency.py)
* [Access records](server/access.honk), [logging checks](checks/access.py), [log rotation](deploy/rotate-access.py)
* [Session tickets](tls/ticket.honk), [resumption checks](checks/resumption.py)
