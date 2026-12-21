#!/bin/sh
# Comprueba que el servicio `backup` produce copias restaurables, sin tocar la base de datos real:
# restaura la última copia en una base de datos temporal y mira que tenga las migraciones.
#   ./backup-check.sh
# COMPOSE permite otro proyecto o archivo de variables (por defecto, el de producción).
set -eu
cd "$(dirname "$0")"
compose="${COMPOSE:-docker compose -f compose.prod.yml}"
dir="${BACKUP_DIR:-./backups}"
fail() { echo "FALLO: $*" >&2; exit 1; }

i=0
until ls "$dir"/*.dump >/dev/null 2>&1; do
	i=$((i + 1))
	[ "$i" -lt 60 ] || fail "no hay copias en $dir"
	sleep 2
done
latest="$(ls -t "$dir"/*.dump | head -n1)"
echo "copia: $latest"

db_sh() { $compose exec -T db sh -c "$1"; }
db_sh 'dropdb --if-exists -U "$POSTGRES_USER" restore_check && createdb -U "$POSTGRES_USER" restore_check'
db_sh 'pg_restore --no-owner --exit-on-error -U "$POSTGRES_USER" -d restore_check' < "$latest"
applied="$(db_sh 'psql -U "$POSTGRES_USER" -d restore_check -tAc "SELECT count(*) FROM _sqlx_migrations WHERE success"' | tr -d '[:space:]')"
db_sh 'dropdb -U "$POSTGRES_USER" restore_check'
[ "${applied:-0}" -gt 0 ] || fail "la copia restaurada no tiene migraciones"
echo "ok: la copia se restaura ($applied migraciones)"
