#!/bin/sh
# Comprueba un despliegue (modo A) desde fuera: HTTPS, SPA, API y cabeceras de seguridad.
#   ./smoke-test.sh https://reservas.tudominio.com
#   ./smoke-test.sh                      # https://localhost (CI; certificado de la CA interna de Caddy)
set -eu

base="${1:-https://localhost}"
insecure=""
case "$base" in https://localhost*) insecure="--insecure" ;; esac
fetch() { curl -sS $insecure --max-time 10 "$@"; }
fail() { echo "FALLO: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

printf 'esperando a %s' "$base"
i=0
until curl -sS $insecure --max-time 3 -o /dev/null -f "$base/health/live" 2>/dev/null; do
	i=$((i + 1))
	[ "$i" -lt 60 ] || { echo; fail "no responde tras unos minutos"; }
	printf '.'
	sleep 2
done
echo

status() { fetch -o /dev/null -w '%{http_code}' "$@"; }
header() { fetch -D - -o /dev/null "$1" | tr -d '\r' | grep -i "^$2:" | head -n1 | cut -d' ' -f2-; }

# --- SPA ---
fetch "$base/" | grep -q '<div id="root">' || fail "la portada no es la SPA"
ok "portada"
[ "$(status "$base/app/account")" = 200 ] || fail "las rutas de la SPA no caen en index.html"
ok "rutas de la SPA"
[ "$(header "$base/" cache-control)" = "no-cache" ] || fail "index.html debe revalidarse"
asset="$(fetch "$base/" | grep -o '/assets/[^"]*\.js' | head -n1)"
[ -n "$asset" ] || fail "no hay JS en index.html"
header "$base$asset" cache-control | grep -q immutable || fail "los assets deben ser inmutables"
ok "caché"

# --- Cabeceras de seguridad ---
csp="$(header "$base/" content-security-policy)"
echo "$csp" | grep -q "script-src 'self'" || fail "falta la CSP: $csp"
echo "$csp" | grep -q "frame-ancestors 'none'" || fail "la CSP no impide incrustar la página"
header "$base/" strict-transport-security | grep -q "max-age=" || fail "falta HSTS"
[ "$(header "$base/" x-content-type-options)" = "nosniff" ] || fail "falta nosniff"
[ -z "$(header "$base/" server)" ] || fail "la cabecera Server revela el software"
ok "cabeceras de seguridad"

# --- API ---
fetch "$base/api/v1/auth/csrf" | grep -q '"csrf_token"' || fail "la API no responde"
[ "$(status "$base/api/v1/auth/me")" = 401 ] || fail "/auth/me sin sesión debe dar 401"
[ "$(status "$base/health/ready")" = 404 ] || fail "/health/ready no debe ser pública"
ok "API"

# --- HTTP → HTTPS ---
http="$(echo "$base" | sed 's#^https://#http://#')"
code="$(curl -sS -o /dev/null -w '%{http_code}' --max-time 10 "$http/")"
case "$code" in 301 | 302 | 307 | 308) ok "HTTP redirige a HTTPS ($code)" ;; *) fail "HTTP responde $code" ;; esac

echo "despliegue correcto"
