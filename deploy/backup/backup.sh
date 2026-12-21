#!/bin/sh
# Copia de seguridad periódica de PostgreSQL (servicio `backup` de compose.prod.yml).
# Formato "custom" de pg_dump (comprimido; se restaura con pg_restore, ver deploy/restore.sh).
# Variables: PGHOST, PGUSER, PGPASSWORD, PGDATABASE, BACKUP_INTERVAL_HOURS (24), BACKUP_RETENTION_DAYS (14).
set -eu

interval_hours="${BACKUP_INTERVAL_HOURS:-24}"
retention_days="${BACKUP_RETENTION_DAYS:-14}"

backup() {
	stamp="$(date -u +%Y%m%dT%H%M%SZ)"
	file="/backups/${PGDATABASE}-${stamp}.dump"
	# Se escribe con otro nombre y se renombra al terminar: nunca queda una copia a medias con
	# el nombre definitivo.
	if pg_dump --format=custom --compress=6 --file="${file}.partial"; then
		mv "${file}.partial" "${file}"
		echo "backup: ${file} ($(du -h "${file}" | cut -f1))"
	else
		rm -f "${file}.partial"
		echo "backup: FALLÓ pg_dump" >&2
	fi
	find /backups -name "${PGDATABASE}-*.dump" -mtime "+${retention_days}" -print -delete
}

until pg_isready --quiet; do sleep 2; done
while true; do
	backup
	sleep $((interval_hours * 3600))
done
