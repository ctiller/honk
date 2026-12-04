#!/bin/sh
# First installation as the serving user, without sudo:
#   sh web/deploy/install-user.sh /path/to/bundle /path/to/exported-credentials
# The socket listens on 9443; forward public TCP 443 to this port. The user's
# systemd manager must have lingering enabled to serve after logout and reboot.
set -eu
if [ "$#" -ne 2 ]; then
    echo 'usage: install-user.sh <bundle> <exported-credentials>' >&2
    exit 2
fi
if [ "$(id -u)" -eq 0 ]; then
    echo 'run as the serving user, without sudo' >&2
    exit 1
fi
bundle=$(realpath -- "$1")
credentials=$(realpath -- "$2")
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
site="$HOME/.local/share/honk-site"
state="$HOME/.local/state/honk-site"
units="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
for file in bin/honk-https web/site/index.html web/site/style.css web/site/spec.html web/site/mascot.webp web/site/favicon.ico web/site/tour.html web/site/status.html web/site/honk.pdf LICENSE; do
    test -f "$bundle/$file"
done
test -f "$credentials/server.key"
test -f "$credentials/chain.der"
test "$(wc -c < "$credentials/server.key")" -eq 512
test "$(wc -c < "$credentials/chain.der")" -gt 0
test "$(wc -c < "$credentials/chain.der")" -le 12000
for path in "$site" "$state/credentials" "$units/honk-site.socket" "$units/honk-site@.service"; do
    if [ -e "$path" ] || [ -L "$path" ]; then
        echo "refusing to replace existing installation: $path" >&2
        exit 1
    fi
done
systemctl --user show-environment >/dev/null
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT HUP INT TERM
cp -- "$here/user/honk-site.socket" "$scratch/"
sed 's|ExecStart=%h/.local/share/honk-site/bin/honk-https|ExecStart=/usr/bin/true|' \
    "$here/user/honk-site@.service" > "$scratch/honk-site@.service"
systemd-analyze --user verify "$scratch/honk-site.socket" "$scratch/honk-site@.service"
install -d -m 0755 "$site" "$site/bin" "$site/web" "$site/web/site" "$units"
install -m 0755 "$bundle/bin/honk-https" "$site/bin/honk-https"
for file in index.html style.css spec.html mascot.webp favicon.ico tour.html status.html honk.pdf; do
    install -m 0644 "$bundle/web/site/$file" "$site/web/site/$file"
done
install -m 0644 "$bundle/LICENSE" "$site/LICENSE"
install -d -m 0700 "$state" "$state/credentials" "$state/logs"
if [ ! -e "$state/logs/access.jsonl" ]; then
    install -m 0600 /dev/null "$state/logs/access.jsonl"
fi
install -m 0600 "$credentials/server.key" "$state/credentials/server.key"
install -m 0600 "$credentials/chain.der" "$state/credentials/chain.der"
(umask 077; head -c 32 /dev/urandom > "$state/credentials/ticket.key")
install -m 0644 "$here/user/honk-site.socket" "$units/honk-site.socket"
install -m 0644 "$here/user/honk-site@.service" "$units/honk-site@.service"
systemd-analyze --user verify "$units/honk-site.socket" "$units/honk-site@.service"
install -m 0755 "$here/rotate-access.py" "$site/bin/rotate-access.py"
install -m 0644 "$here/user/honk-site-logs.service" "$units/honk-site-logs.service"
install -m 0644 "$here/user/honk-site-logs.timer" "$units/honk-site-logs.timer"
systemctl --user daemon-reload
systemctl --user enable --now honk-site-logs.timer
systemctl --user enable --now honk-site.socket
echo 'User-owned Honk HTTPS socket enabled on port 9443.'
if [ "$(loginctl show-user "$(id -un)" -p Linger --value)" != yes ]; then
    echo 'Enable lingering for this user before relying on service across logout/reboot.' >&2
fi
