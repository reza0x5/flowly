#!/bin/sh
# Saves the database to backups/. Usage: scripts/backup.sh
set -eu
cd "$(dirname "$0")/.."
umask 077
mkdir -p backups
file="backups/flowly-$(date +%Y%m%d-%H%M%S).dump"
trap 'rm -f "$file.part"' EXIT

docker compose exec -T db sh -c \
  'pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Fc --no-owner --no-acl' > "$file.part"
# An unreadable file must never pass as a backup.
docker compose exec -T db pg_restore --list < "$file.part" > /dev/null
mv "$file.part" "$file"
echo "Backup tersimpan: $file"
