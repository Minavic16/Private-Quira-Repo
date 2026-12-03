#!/usr/bin/env bash
# Rehearse or perform a Quira PostgreSQL restore into an EMPTY database.
#
# The script refuses to write into a database that already contains application
# tables. Create a fresh database first, for example:
#
#   createdb quira_restore_rehearsal
#   scripts/restore-postgres.sh \
#     --backup backups/quira-20261203T000000Z.dump \
#     --database-url postgres://quira@db.example/quira_restore_rehearsal
#
# It never drops a database, role or schema.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: restore-postgres.sh [options]

Options:
  --backup FILE          Backup file created by backup-postgres.sh (required)
  --database-url URL     EMPTY target database (default: $DATABASE_URL)
  --skip-checksum        Allow a backup with no .sha256 sidecar (not advised)
  -h, --help             Show this help

The checksum sidecar is verified when present. The target must contain no
application tables; this script never drops or overwrites existing data.
EOF
}

backup=""
database_url="${DATABASE_URL:-}"
skip_checksum="false"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --backup)
      backup="${2:?--backup needs a value}"
      shift 2
      ;;
    --database-url)
      database_url="${2:?--database-url needs a value}"
      shift 2
      ;;
    --skip-checksum)
      skip_checksum="true"
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [ -z "$backup" ]; then
  echo "--backup is required" >&2
  exit 2
fi
if [ ! -f "$backup" ]; then
  echo "backup file not found: $backup" >&2
  exit 2
fi
if [ -z "$database_url" ]; then
  echo "DATABASE_URL is required (or pass --database-url)" >&2
  exit 2
fi

for command in pg_restore psql sha256sum; do
  if ! command -v "$command" >/dev/null 2>&1; then
    echo "required command not found: $command" >&2
    exit 2
  fi
done

checksum_file="${backup}.sha256"
if [ -f "$checksum_file" ]; then
  expected="$(awk 'NR == 1 {print $1}' "$checksum_file")"
  actual="$(sha256sum "$backup" | awk '{print $1}')"
  if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
    echo "checksum mismatch for $backup" >&2
    exit 1
  fi
  echo "checksum verified"
elif [ "$skip_checksum" != "true" ]; then
  echo "checksum sidecar missing: ${checksum_file}" >&2
  echo "re-run with --skip-checksum only for a deliberately unchecked restore" >&2
  exit 1
fi

table_count="$(psql "$database_url" --no-psqlrc --tuples-only --no-align \
  --set=ON_ERROR_STOP=1 \
  --command="SELECT count(*) FROM information_schema.tables WHERE table_schema NOT IN ('pg_catalog', 'information_schema');")"

if [ "$table_count" != "0" ]; then
  echo "target database is not empty (${table_count} application tables); refusing to restore" >&2
  echo "create a fresh database and point --database-url at it" >&2
  exit 1
fi

echo "restoring ${backup} into an empty database"
pg_restore \
  --exit-on-error \
  --single-transaction \
  --no-owner \
  --no-privileges \
  --dbname="$database_url" \
  "$backup"

migration_count="$(psql "$database_url" --no-psqlrc --tuples-only --no-align \
  --set=ON_ERROR_STOP=1 \
  --command='SELECT count(*) FROM quira_migrations;')"
latest_migration="$(psql "$database_url" --no-psqlrc --tuples-only --no-align \
  --set=ON_ERROR_STOP=1 \
  --command='SELECT version FROM quira_migrations ORDER BY version DESC LIMIT 1;')"

echo "restore complete: ${migration_count} migrations, latest ${latest_migration}"
