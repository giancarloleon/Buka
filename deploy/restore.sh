#!/bin/sh
# Restaura una copia sobre la base de datos de producción.
#   ./restore.sh backups/reservapro-20270101T030000Z.dump
# Detiene la API mientras tanto (nadie escribe a medias) y la vuelve a arrancar aunque algo falle.
# ¡Sustituye los datos actuales! Antes guarda una copia del estado actual junto a las demás.
# COMPOSE permite otro proyecto o archivo de variables (por defecto, el de producción).
set -eu
cd "$(dirname "$0")"

dump="${1:?uso: ./restore.sh <archivo .dump>}"
[ -f "$dump" ] || { echo "no existe: $dump" >&2; exit 1; }
compose="${COMPOSE:-docker compose -f compose.prod.yml}"
dir="${BACKUP_DIR:-./backups}"
mkdir -p "$dir"

printf 'Esto reemplaza los datos actuales por %s. Escribe "restaurar" para seguir: ' "$dump"
read -r answer
[ "$answer" = "restaurar" ] || { echo "cancelado"; exit 1; }

$compose stop api
trap '$compose start api' EXIT

safety="$dir/before-restore-$(date -u +%Y%m%dT%H%M%SZ).dump"
$compose exec -T db sh -c 'pg_dump --format=custom -U "$POSTGRES_USER" -d "$POSTGRES_DB"' > "$safety"
echo "copia del estado actual: $safety"

# --clean --if-exists: borra los objetos existentes antes de recrearlos. --no-owner: el dueño
# es el usuario de esta base de datos, aunque la copia venga de otra.
$compose exec -T db sh -c 'pg_restore --clean --if-exists --no-owner --exit-on-error -U "$POSTGRES_USER" -d "$POSTGRES_DB"' < "$dump"
echo "restaurado; la API vuelve a arrancar (comprueba: $compose ps)"
