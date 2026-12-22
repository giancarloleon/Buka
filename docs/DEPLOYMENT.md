# Despliegue

Cómo poner ReservaPro en producción en un servidor propio, y cómo pasar después el frontend a Vercel.
Decisión y alternativas en el [ADR 0005](adr/0005-despliegue.md).

```
Modo A (por defecto)                         Modo B (frontend en Vercel)
                                             reservas.tudominio.com ──> Vercel (SPA)
reservas.tudominio.com                       api.tudominio.com
        │ HTTPS                                      │ HTTPS
      Caddy ── /         → SPA                     Caddy ── /api → api
        └──── /api/*     → api                                     │
                            │                                      │
                  PostgreSQL ── backup (pg_dump)        PostgreSQL ── backup
```

Todo vive en `deploy/`:

| Archivo | Qué es |
|---|---|
| `compose.prod.yml` | Servicios `caddy`, `api`, `db` y `backup`, con contenedores de solo lectura y sin privilegios |
| `.env.prod.example` | Plantilla de variables: cópiala a `deploy/.env` |
| `caddy/Caddyfile` | Modo A: SPA + API en `DOMAIN`, cabeceras de seguridad, caché |
| `caddy/Caddyfile.api-only` | Modo B: solo la API en `API_DOMAIN` |
| `backup/backup.sh` | Copia periódica con `pg_dump` y borrado de las antiguas |
| `restore.sh` | Restaura una copia (antes guarda el estado actual) |
| `backup-check.sh` | Restaura la última copia en una base temporal para comprobar que sirve |
| `smoke-test.sh` | Comprueba desde fuera un despliegue: HTTPS, SPA, API y cabeceras |

## 1. Requisitos
- Un servidor Linux con 2 GB de RAM o más (Ubuntu 24.04, Debian 12…), en cualquier proveedor.
- Un dominio y acceso a su DNS.
- Una cuenta en un proveedor SMTP (Resend, Postmark, Brevo, Amazon SES…) con el dominio verificado
  (SPF y DKIM), o los correos acabarán en spam.

## 2. Preparar el servidor
```bash
# Docker y el plugin de Compose (script oficial de Docker)
curl -fsSL https://get.docker.com | sh
sudo usermod -aG docker "$USER"      # vuelve a entrar en la sesión después

# Cortafuegos: solo SSH, HTTP y HTTPS (443/udp es HTTP/3)
sudo ufw allow OpenSSH
sudo ufw allow 80/tcp && sudo ufw allow 443/tcp && sudo ufw allow 443/udp
sudo ufw enable

# Actualizaciones de seguridad automáticas del sistema
sudo apt install -y unattended-upgrades
```
Entra por SSH con clave (no con contraseña): `PasswordAuthentication no` en `/etc/ssh/sshd_config`.

## 3. DNS
Crea un registro `A` (y `AAAA` si tienes IPv6) de `reservas.tudominio.com` hacia la IP del servidor. Caddy
pide el certificado al arrancar: el DNS tiene que apuntar ya al servidor.

## 4. Configurar
```bash
git clone https://github.com/<usuario>/<repo>.git reservapro
cd reservapro/deploy
cp .env.prod.example .env
chmod 600 .env
nano .env
```
Las obligatorias son `DOMAIN`, `ACME_EMAIL`, `POSTGRES_PASSWORD`, `SMTP_*`, `MAIL_FROM` y
`TOTP_ENCRYPTION_KEY`. Para generar los secretos:
```bash
openssl rand -hex 24        # POSTGRES_PASSWORD (sin caracteres especiales: va dentro de una URL)
openssl rand -base64 32     # TOTP_ENCRYPTION_KEY
```
**Guarda `TOTP_ENCRYPTION_KEY` también fuera del servidor**, en un gestor de contraseñas. Si se pierde, nadie
con la verificación en dos pasos activada podrá entrar (cifra sus secretos).

La API se niega a arrancar en producción si falta algo esencial: cookies sin `Secure`, SMTP sin cifrar o
sin clave TOTP. Mira `docker compose logs api` si no arranca.

## 5. Primer despliegue
Las imágenes se publican en GitHub Container Registry al crear un tag (ver «Publicar una versión»). Si el
repositorio es privado, inicia sesión una vez con un token con permiso `read:packages`:
`docker login ghcr.io -u <usuario>`.

```bash
docker compose -f compose.prod.yml pull
docker compose -f compose.prod.yml up -d
docker compose -f compose.prod.yml ps            # todos "healthy"
./smoke-test.sh https://reservas.tudominio.com
```
Sin imágenes publicadas también puedes compilar en el servidor: `up -d --build` (tarda unos minutos y
necesita más RAM).

Las migraciones se aplican solas al arrancar la API. Después, regístrate en la web: el primer negocio es
el tuyo.

## 6. Publicar una versión y actualizar
En tu equipo:
```bash
git tag v0.6.0 && git push origin v0.6.0     # el workflow Release publica api y web con ese tag
```
En el servidor:
```bash
cd reservapro && git pull                     # por si cambiaron compose.prod.yml o los Caddyfile
cd deploy
sed -i 's/^VERSION=.*/VERSION=0.6.0/' .env    # fija la versión: así sabes qué hay desplegado
docker compose -f compose.prod.yml pull
docker compose -f compose.prod.yml up -d
./smoke-test.sh https://reservas.tudominio.com
```
La API se reinicia en unos segundos. Las peticiones de esos segundos fallan: con una sola réplica no hay
despliegue sin corte. Hazlo en horas tranquilas.

**Volver a la versión anterior:** pon la `VERSION` anterior y repite `pull` + `up -d`. Las migraciones solo
avanzan: si la versión nueva añadió una, la anterior sigue funcionando mientras la migración solo añada
columnas o tablas (es la norma del proyecto). Si no, restaura la copia de antes de actualizar.

## 7. Copias de seguridad
El servicio `backup` hace un `pg_dump` al arrancar y después cada `BACKUP_INTERVAL_HOURS` (24). Lo guarda en
`deploy/backups/` y borra las de más de `BACKUP_RETENTION_DAYS` (14).

**Una copia en el mismo servidor no protege de perder el servidor.** Cópialas fuera cada día, por ejemplo
con [rclone](https://rclone.org) a un almacenamiento S3 (Backblaze B2, Cloudflare R2…):
```bash
# crontab -e
30 4 * * * rclone copy /home/<usuario>/reservapro/deploy/backups remoto:reservapro-backups --max-age 48h
```

Comprueba de vez en cuando que las copias se pueden restaurar (no toca los datos reales):
```bash
./backup-check.sh
```

Para restaurar una copia sobre producción (detiene la API, guarda el estado actual y restaura):
```bash
./restore.sh backups/reservapro-20270101T030000Z.dump
```

## 8. Operación
```bash
docker compose -f compose.prod.yml logs -f api      # logs en JSON, sin datos sensibles
docker compose -f compose.prod.yml ps
docker compose -f compose.prod.yml restart api
docker system prune -f                               # imágenes antiguas
```
Los logs de cada contenedor rotan (5 × 10 MB).

**Planes** (mientras no haya pasarela de pago). Cuando un negocio paga, actívale Pro desde el servidor. Los meses
empiezan cuando termina su periodo vigente, así que pagar antes de tiempo no le quita días:
```bash
docker compose -f compose.prod.yml exec api api billing status    --tenant <slug>
docker compose -f compose.prod.yml exec api api billing activate  --tenant <slug> --months 1 --note "Yape 12345"
docker compose -f compose.prod.yml exec api api billing downgrade --tenant <slug>
```
El precio, los días de prueba y las instrucciones de pago que ve el negocio se configuran en `.env`
(`PRO_PRICE_CENTS`, `TRIAL_DAYS`, `BILLING_PAYMENT_INSTRUCTIONS`). `/health/live` es pública por si quieres un monitor externo
(UptimeRobot, Better Stack…); `/health/ready` (estado de la base de datos) solo se ve desde dentro.

## 9. Pasar el frontend a Vercel (modo B)
La API sigue en el servidor, en un subdominio, y el frontend se sirve desde Vercel. No hace falta cambiar
código.

1. **DNS:** crea `api.tudominio.com` (registro `A` al servidor).
2. **Servidor**, en `deploy/.env`:
   ```bash
   CADDYFILE=Caddyfile.api-only
   API_DOMAIN=api.tudominio.com
   APP_PUBLIC_URL=https://reservas.tudominio.com   # el frontend: los enlaces de los correos van ahí
   CORS_ALLOWED_ORIGINS=https://reservas.tudominio.com
   ```
   y `docker compose -f compose.prod.yml up -d`.
3. **`frontend/vercel.json`:** cambia `https://api.tudominio.com` en `connect-src` por tu dominio de API, y
   haz commit (la CSP solo deja llamar a esa API).
4. **Vercel:** importa el repositorio con *Root Directory* `frontend`. Vercel detecta pnpm y Vite. Añade la
   variable `VITE_API_URL=https://api.tudominio.com` y asigna el dominio del frontend.
5. Comprueba que el login funciona en el dominio del frontend y en DevTools que las peticiones van a
   `api.tudominio.com` con la cookie `rp_session`.

**Mantén el mismo dominio para el frontend.** Los correos ya enviados (gestionar reserva, invitaciones,
restablecer contraseña) llevan enlaces a `APP_PUBLIC_URL`. Si la web estaba en `reservas.tudominio.com`, que
Vercel sirva `reservas.tudominio.com` y la API pase a `api.tudominio.com`: así esos enlaces siguen valiendo.

**Orden para cortar lo mínimo:** primero el DNS de `api.` y el proyecto de Vercel configurado (pasos 1, 3 y
4, sin asignarle aún el dominio). Después, en el mismo momento, el paso 2 en el servidor y el dominio en
Vercel. El corte dura lo que tarde Vercel en emitir el certificado (normalmente segundos o pocos minutos).
Hazlo en horas tranquilas.

**Por qué funciona:** `reservas.tudominio.com` y `api.tudominio.com` son el mismo «sitio», así que el navegador envía
las cookies `SameSite=Lax`. El token CSRF se lee de la respuesta JSON, no de la cookie. La API ya admite
CORS con credenciales para los orígenes de `CORS_ALLOWED_ORIGINS`.

**Las previsualizaciones de Vercel** (`*.vercel.app`) son otro sitio: el login no funcionará en ellas salvo
que añadas su origen a `CORS_ALLOWED_ORIGINS`, y aun así las cookies `Lax` no viajarían. Úsalas para revisar
la interfaz, no para probar sesiones.

## 10. PostgreSQL gestionado (opcional)
Para usar una base de datos gestionada (Neon, Supabase, RDS…), elimina los servicios `db` y `backup` de
tu copia de `compose.prod.yml` y apunta `DATABASE_URL` del servicio `api` a la del proveedor, con
`?sslmode=require`. Las copias pasan a ser cosa del proveedor. El usuario necesita permiso para crear el
rol `reservapro_tenant` (lo crea la primera migración; ver `docs/DATABASE.md`).

## Lista de comprobación
- [ ] `deploy/.env` con `chmod 600` y fuera de git (está en `.gitignore`).
- [ ] `TOTP_ENCRYPTION_KEY` y `POSTGRES_PASSWORD` guardadas en un gestor de contraseñas.
- [ ] SPF, DKIM y DMARC del dominio de correo configurados en el proveedor SMTP.
- [ ] Copias copiadas fuera del servidor cada día, y `./backup-check.sh` probado.
- [ ] `./smoke-test.sh` correcto después de cada despliegue.
- [ ] SSH solo con clave, cortafuegos activo y actualizaciones automáticas.
