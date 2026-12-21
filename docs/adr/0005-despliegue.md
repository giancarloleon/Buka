# ADR 0005 — Despliegue: servidor con Docker Compose y Caddy; frontend opcional en Vercel

- Estado: aceptado (2026-12-21)

## Contexto
Hay que llevar ReservaPro a producción con un coste bajo y sin atarse a un proveedor. El backend no es un
conjunto de funciones sueltas: es **un proceso que sigue vivo**. Mantiene el pool de conexiones a
PostgreSQL y ejecuta el *worker* de notificaciones (cola de correos con reintentos y recordatorios, F5.1)
dentro del mismo proceso. En el futuro se quiere servir el frontend desde Vercel.

## Opciones
- **Todo en serverless (p. ej. Vercel Functions):** escala solo, pero cada petición arranca un proceso
  nuevo. Habría que sacar el worker a crons externos y usar un pooler de conexiones: un rediseño, no un
  despliegue.
- **PaaS de contenedores (Fly.io, Railway, Render):** cómodo, pero cada uno con su configuración propia y
  un coste mayor a igual capacidad.
- **Un servidor (VPS) con Docker Compose:** las mismas imágenes en cualquier proveedor, coste mínimo,
  control total; a cambio, el servidor (actualizaciones del sistema, copias) es responsabilidad propia.

## Decisión
- **VPS + Docker Compose** (`deploy/compose.prod.yml`) con cuatro servicios: `caddy`, `api`, `db`
  (PostgreSQL 18 con volumen) y `backup` (`pg_dump` periódico con retención).
- **Caddy** delante: HTTPS automático (Let's Encrypt), cabeceras de seguridad (CSP, HSTS…), caché de la
  SPA y `X-Forwarded-For` sobrescrito con la IP real (así el límite por IP es fiable).
- **Dos modos:**
  - **A** (por defecto): Caddy sirve la SPA y la API en un solo dominio.
  - **B**: la SPA en Vercel (`frontend/vercel.json`) y el servidor solo publica `api.<dominio>`.
  Funciona sin cambios en el código: los dos subdominios son el mismo *sitio* (las cookies `SameSite=Lax`
  viajan), el token CSRF se lee de la respuesta JSON y CORS con credenciales ya existe.
- **Imágenes** `reservapro-api` y `reservapro-web` publicadas en GHCR al crear un tag `v*`. El despliegue
  en el servidor es **manual** (`pull` + `up -d`): no se guardan claves SSH en GitHub.
- La CI levanta `compose.prod.yml` en cada push y comprueba HTTPS, SPA, API, cabeceras y que las copias de
  seguridad se pueden restaurar.

## Consecuencias
- Una sola réplica de la API: las migraciones se aplican al arrancar sin coordinación. Para varias réplicas
  habrá que sacarlas a un paso previo (el worker ya admite varias, con `SKIP LOCKED`).
- `DATABASE_URL` sigue siendo configurable: pasar a un PostgreSQL gestionado es quitar el servicio `db`.
- Las copias se guardan en el propio servidor; copiarlas fuera (otro proveedor u otro disco) es
  imprescindible y queda documentado en `docs/DEPLOYMENT.md`.
