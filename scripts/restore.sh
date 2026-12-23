#!/bin/sh
# Replaces the database with a backup. Usage: scripts/restore.sh backups/FILE.dump
set -eu
[ $# -eq 1 ] && [ -f "$1" ] || { echo "Cara pakai: $0 backups/FILE.dump" >&2; exit 1; }
dump="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
cd "$(dirname "$0")/.."

printf 'Semua data Flowly sekarang akan diganti dengan isi %s.\nKetik "ya" untuk lanjut: ' "$1"
read -r answer
[ "$answer" = ya ] || { echo "Dibatalkan."; exit 1; }

in_db() { docker compose exec -T db sh -c "$1"; }

docker compose stop app
# Whatever happens below, the app comes back with an intact database.
trap 'docker compose start app' EXIT
scripts/backup.sh

# Fill a second database first, so a broken file never touches the current one.
in_db 'dropdb -U "$POSTGRES_USER" --if-exists flowly_new && createdb -U "$POSTGRES_USER" flowly_new' < /dev/null
in_db 'pg_restore -U "$POSTGRES_USER" -d flowly_new --no-owner --no-acl --exit-on-error' < "$dump"
in_db 'dropdb -U "$POSTGRES_USER" --if-exists flowly_old &&
  psql -q -U "$POSTGRES_USER" -d postgres -v ON_ERROR_STOP=1 -1 \
    -c "ALTER DATABASE \"$POSTGRES_DB\" RENAME TO flowly_old" \
    -c "ALTER DATABASE flowly_new RENAME TO \"$POSTGRES_DB\"" &&
  dropdb -U "$POSTGRES_USER" flowly_old' < /dev/null

trap - EXIT
docker compose up -d --wait app
echo "Data berhasil dipulihkan."
