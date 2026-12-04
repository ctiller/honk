#!/bin/sh
# Replace only the server executable, retaining the previous binary for rollback.
# Run after validating the candidate against the installed credentials:
#   sh web/deploy/upgrade.sh --user /path/to/tested/honk-https
# Omit --user and run as root for the legacy system installation.
# Socket activation starts the new binary for subsequent connections; existing
# connections finish with the previous executable. No socket restart is needed.
set -eu
mode=system
if [ "${1:-}" = --user ]; then
    mode=user
    shift
fi
if [ "$#" -ne 1 ]; then
    echo 'usage: upgrade.sh [--user] <tested-server-executable>' >&2
    exit 2
fi
if [ "$mode" = system ] && [ "$(id -u)" -ne 0 ]; then
    echo 'system installation requires root; use --user for a user installation' >&2
    exit 1
fi
candidate=$(realpath -- "$1")
directory=/srv/honk-site/bin
if [ "$mode" = user ]; then
    if [ "$(id -u)" -eq 0 ]; then
        echo 'run --user as the serving user, without sudo' >&2
        exit 1
    fi
    directory="$HOME/.local/share/honk-site/bin"
fi
test -f "$candidate"
test -x "$candidate"
test -f "$directory/honk-https"
if [ "$mode" = user ]; then
    systemctl --user is-active --quiet honk-site.socket
else
    systemctl is-active --quiet honk-site.socket
fi
staged=$(mktemp "$directory/.honk-https.XXXXXX")
previous=$(mktemp "$directory/.honk-https-backup.XXXXXX")
trap 'rm -f -- "$staged" "$previous"' EXIT HUP INT TERM
install -m 0755 "$candidate" "$staged"
install -m 0755 "$directory/honk-https" "$previous"
mv -f -- "$previous" "$directory/honk-https.previous"
mv -f -- "$staged" "$directory/honk-https"
echo "Server upgraded. Previous executable: $directory/honk-https.previous"
