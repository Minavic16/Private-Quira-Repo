#!/usr/bin/env bash
# Create a consistent logical backup of the Quira PostgreSQL database.
#
# This script does not choose a storage provider or encryption scheme. Ship the
# resulting files to encrypted, access-controlled storage and test restores
# regularly. See docs/DEPLOYMENT.md.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: backup-postgres.sh [options]

Options:
  --database-url URL     PostgreSQL URL to back up (default: $DATABASE_URL)
  --output-dir DIR       Directory for the dump and checksum (default: ./backups)
  --retention-days N     Delete matching dumps older than N days (default: 14)
  -h, --help             Show this help

The data page is streamed through pg_dump's custom format. Credentials are
supplied through the URL or libpq environment variables and are never logged.
EOF
}

database_url="${DATABASE_URL:-}"
output_dir="./backups"
retention_days="14"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --database-url)
      database_url="${2:?--database-url needs a value}"
      shift 2
      ;;
    --output-dir)
      output_dir="${2:?--output-dir needs a value}"
      shift 2
      ;;
    --retention-days)
      retention_days="${2:?--retention-days needs a value}"
      shift 2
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

if [ -z "$database_url" ]; then
  echo "DATABASE_URL is required (or pass --database-url)" >&2
  exit 2
fi

case "$retention_days" in
  ''|*[!0-9]*)
    echo "--retention-days must be a non-negative integer" >&2
    exit 2
    ;;
esac

for command in pg_dump sha256sum; do
  if ! command -v "$command" >/dev/null 2>&1; then
    echo "required command not found: $command" >&2
    exit 2
  fi
done

umask 077
mkdir -p "$output_dir"

timestamp="$(date -u +%Y%m%dT%H%M%SZ)"
dump_name="quira-${timestamp}.dump"
dump_path="${output_dir}/${dump_name}"

echo "writing ${dump_path}"
pg_dump \
  --format=custom \
  --no-owner \
  --no-privileges \
  --dbname="$database_url" \
  --file="$dump_path"

(
  cd "$output_dir"
  sha256sum "$dump_name" >"${dump_name}.sha256"
)

echo "checksum: $(cat "${dump_path}.sha256")"

if [ "$retention_days" -gt 0 ]; then
  find "$output_dir" -maxdepth 1 -type f -name 'quira-*.dump*' \
    -mtime "+${retention_days}" -print -delete
fi

echo "backup complete"
