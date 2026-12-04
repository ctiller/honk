#!/bin/sh
# First installation only. Review, then run as root:
#   sh web/deploy/install.sh /path/to/bundle /path/to/exported-credentials
# Certificates must already be issued and converted by export_credentials.py.
# This installs the HTTPS socket on 443; existing HTTP services are untouched.
set -eu

if [ "$#" -ne 2 ]; then
    echo 'usage: install.sh <bundle> <exported-credentials>' >&2
    exit 2
fi
if [ "$(id -u)" -ne 0 ]; then
    echo 'service installation requires root' >&2
    exit 1
fi
bundle=$(realpath -- "$1")
credentials=$(realpath -- "$2")
for file in bin/honk-https web/site/index.html web/site/style.css web/site/spec.html web/site/mascot.webp web/site/favicon.ico web/site/tour.html web/site/status.html web/site/honk.pdf LICENSE systemd/honk-site.socket systemd/honk-site@.service; do
    test -f "$bundle/$file"
done
test -f "$credentials/server.key"
test -f "$credentials/chain.der"
test "$(wc -c < "$credentials/server.key")" -eq 512
test "$(wc -c < "$credentials/chain.der")" -gt 0
test "$(wc -c < "$credentials/chain.der")" -le 12000
for path in /srv/honk-site /etc/honk-site /etc/systemd/system/honk-site.socket /etc/systemd/system/honk-site@.service; do
    if [ -e "$path" ] || [ -L "$path" ]; then
        echo "refusing to replace existing installation: $path" >&2
        exit 1
    fi
done
command -v systemd-analyze >/dev/null
command -v systemctl >/dev/null
# The final executable does not exist yet. Check unit syntax with an existing
# executable, then verify the installed originals before enabling the socket.
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT HUP INT TERM
cp -- "$bundle/systemd/honk-site.socket" "$scratch/"
sed 's|ExecStart=/srv/honk-site/bin/honk-https|ExecStart=/usr/bin/true|' \
    "$bundle/systemd/honk-site@.service" > "$scratch/honk-site@.service"
systemd-analyze verify "$scratch/honk-site.socket" "$scratch/honk-site@.service"
install -d -m 0755 /srv/honk-site /srv/honk-site/bin /srv/honk-site/web /srv/honk-site/web/site
install -m 0755 "$bundle/bin/honk-https" /srv/honk-site/bin/honk-https
for file in index.html style.css spec.html mascot.webp favicon.ico tour.html status.html honk.pdf; do
    install -m 0644 "$bundle/web/site/$file" "/srv/honk-site/web/site/$file"
done
install -m 0644 "$bundle/LICENSE" /srv/honk-site/LICENSE
install -d -m 0700 /etc/honk-site
install -m 0600 "$credentials/server.key" /etc/honk-site/server.key
install -m 0600 "$credentials/chain.der" /etc/honk-site/chain.der
install -m 0644 "$bundle/systemd/honk-site.socket" /etc/systemd/system/honk-site.socket
install -m 0644 "$bundle/systemd/honk-site@.service" /etc/systemd/system/honk-site@.service
systemd-analyze verify /etc/systemd/system/honk-site.socket /etc/systemd/system/honk-site@.service
systemctl daemon-reload
systemctl enable --now honk-site.socket
echo 'Honk HTTPS socket enabled on port 443. Certificate renewal must be configured separately.'
