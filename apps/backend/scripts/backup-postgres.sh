#!/usr/bin/env bash
set -euo pipefail

# Daily PostgreSQL backup script for Debian STB.
# Example crontab (02:30 WIB daily):
#   30 2 * * * /opt/kerso-tandhok/scripts/backup-postgres.sh >> /var/log/kerso-backup.log 2>&1

BACKUP_DIR="${BACKUP_DIR:-/opt/kerso-tandhok/backups}"
CONTAINER_NAME="${CONTAINER_NAME:-kerso-tandhok-prod-postgres}"
DB_USER="${POSTGRES_USER:-postgres}"
DB_NAME="${POSTGRES_DB:-kerso_tandhok}"
RETENTION_DAYS="${RETENTION_DAYS:-14}"

mkdir -p "$BACKUP_DIR"

TIMESTAMP="$(date +%Y-%m-%d_%H-%M-%S)"
OUT_FILE="${BACKUP_DIR}/${DB_NAME}_${TIMESTAMP}.sql.gz"

docker exec "$CONTAINER_NAME" pg_dump -U "$DB_USER" "$DB_NAME" | gzip > "$OUT_FILE"

# Prune backups older than RETENTION_DAYS
find "$BACKUP_DIR" -type f -name "${DB_NAME}_*.sql.gz" -mtime +"$RETENTION_DAYS" -delete

echo "[$(date -Iseconds)] Backup saved: ${OUT_FILE}"
