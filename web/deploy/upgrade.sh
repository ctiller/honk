#!/bin/sh
# Replace only the server executable, retaining the previous binary for rollback.
# Run as root after validating the candidate against the installed credentials:
#   sh web/deploy/upgrade.sh /path/to/tested/honk-https
# Socket activation starts the new binary for subsequent connections; existing
# connections finish with the previous executable. No socket restart is needed.
set -eu
if [ "$#" -ne 1 ]; then
    echo 'usage: upgrade.sh <tested-server-executable>' >&2
    exit 2
fi
if [ "$(id -u)" -ne 0 ]; then
    echo 'server upgrade requires root' >&2
    exit 1
fi
candidate=$(realpath -- "$1")
directory=/srv/honk-site/bin
test -f "$candidate"
test -x "$candidate"
test -f "$directory/honk-https"
systemctl is-active --quiet honk-site.socket
staged=$(mktemp "$directory/.honk-https.XXXXXX")
previous=$(mktemp "$directory/.honk-https-backup.XXXXXX")
trap 'rm -f -- "$staged" "$previous"' EXIT HUP INT TERM
install -m 0755 "$candidate" "$staged"
install -m 0755 "$directory/honk-https" "$previous"
mv -f -- "$previous" "$directory/honk-https.previous"
mv -f -- "$staged" "$directory/honk-https"
echo 'Server upgraded. Previous executable: /srv/honk-site/bin/honk-https.previous'
