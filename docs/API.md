# API

La fuente de verdad es el documento OpenAPI que genera el código (utoipa): `GET /api/openapi.json`.
Este archivo resume las convenciones.

## Convenciones
- Prefijo de negocio: `/api/v1/...`. Salud: `/health/*`.
- JSON en `snake_case`. Fechas en ISO 8601 con zona (`2026-12-20T15:00:00Z`).
- Autenticación por la cookie de sesión `rp_session` (httpOnly). Ningún endpoint acepta `tenant_id` del cliente:
  la empresa sale de la sesión.
- CSRF: toda petición `POST/PUT/PATCH/DELETE` bajo `/api/v1` debe llevar `X-CSRF-Token` con el valor que devuelve
  `GET /api/v1/auth/csrf` (igual a la cookie `rp_csrf`). Si falta o no coincide: `403 csrf_invalid`.
- Los cuerpos JSON rechazan campos desconocidos (`400`).
- Cada respuesta lleva `x-request-id`; inclúyelo al reportar un error.

## Formato de error

```json
{
  "error": {
    "code": "validation_error",
    "message": "Los datos enviados no son válidos",
    "fields": [{ "field": "email", "message": "formato inválido" }]
  }
}
```

| HTTP | `code` |
|---|---|
| 400 | `bad_request` |
| 401 | `unauthorized` (sin sesión válida) · `invalid_credentials` (login) |
| 403 | `forbidden` (sin permiso o sin empresa) · `csrf_invalid` |
| 404 | `not_found` |
| 408 | timeout de la petición |
| 409 | `conflict` (email o dirección ya en uso, horario ya reservado…); puede incluir `fields` |
| 422 | `validation_error` |
| 429 | `too_many_requests` (con cabecera `Retry-After`) |
| 500 | `internal_error` (sin detalles; ver logs con el request-id) |
| 503 | `service_unavailable` |

## Endpoints disponibles

| Método | Ruta | Auth | Descripción |
|---|---|---|---|
| GET | `/health/live` | — | El proceso responde |
| GET | `/health/ready` | — | La base de datos responde (503 si no) |
| GET | `/api/openapi.json` | — | Documento OpenAPI |
| GET | `/api/v1/auth/csrf` | — | Devuelve (y crea si falta) el token CSRF |
| POST | `/api/v1/auth/register` | — · rate limit | Crea usuario Owner + empresa; inicia sesión (201) |
| POST | `/api/v1/auth/login` | — · rate limit | Inicia sesión en la empresa más antigua del usuario |
| POST | `/api/v1/auth/logout` | opcional | Revoca la sesión y borra la cookie (204, idempotente) |
| GET | `/api/v1/auth/me` | sesión | Usuario y empresa activa con su rol |
| POST | `/api/v1/auth/password/forgot` | — · rate limit | Envía el enlace de recuperación (202 siempre) |
| POST | `/api/v1/auth/password/reset` | — · rate limit | Cambia la contraseña con el token; revoca las sesiones (204) |
| GET | `/api/v1/tenant` | cualquier rol | Perfil de la empresa activa |
| PATCH | `/api/v1/tenant` | owner, admin | Actualiza nombre, zona, moneda y configuración de reservas (`slot_interval_minutes`, `min_advance_minutes`, `max_advance_days`) |
| GET | `/api/v1/branches` | cualquier rol | Sucursales (el registro crea la principal) |
| POST | `/api/v1/branches` | owner, admin | Crea sucursal; sin `timezone` hereda la de la empresa |
| GET · PATCH · DELETE | `/api/v1/branches/{id}` | lectura: todos · escritura: owner, admin | `DELETE` → 409 si es la última o tiene empleados |
| GET · PUT | `/api/v1/branches/{id}/hours` | lectura: todos · escritura: owner, admin | Horario semanal completo; `PUT` lo sustituye |
| GET · POST | `/api/v1/services` | lectura: todos · escritura: owner, admin | Servicios (nombre único por empresa → 409) |
| GET · PATCH · DELETE | `/api/v1/services/{id}` | lectura: todos · escritura: owner, admin | |
| PUT | `/api/v1/services/{id}/employees` | owner, admin | Sustituye los empleados que realizan el servicio |
| GET · POST | `/api/v1/employees` | lectura: todos · escritura: owner, admin | Empleados; `POST` acepta `service_ids` |
| GET · PATCH · DELETE | `/api/v1/employees/{id}` | lectura: todos · escritura: owner, admin | |
| PUT | `/api/v1/employees/{id}/services` | owner, admin | Sustituye los servicios del empleado |
| GET · PUT | `/api/v1/employees/{id}/schedule` | lectura: todos · escritura: owner, admin | Horario propio; `[]` = usa el horario del local |
| GET | `/api/v1/time-blocks?from&to&employee_id` | cualquier rol | Bloqueos que se solapan con el rango (por defecto, próximos 90 días) |
| POST | `/api/v1/time-blocks` | owner, admin | Bloqueo de un empleado (`employee_id`) o de toda la sucursal (`branch_id`) |
| DELETE | `/api/v1/time-blocks/{id}` | owner, admin | |
| GET | `/api/v1/availability?service_id&date&employee_id` | cualquier rol | Horas libres de un día, combinando empleados |

### Reglas comunes del catálogo
- Un id de otra empresa, inexistente o mal formado responde **404**; nunca se revela que existe.
- Ids de otra empresa en el cuerpo (`branch_id`, `service_ids`, `employee_ids`) → **422** en ese campo.
- `PATCH` es parcial: un campo omitido no cambia; en los campos de texto opcionales, `""` lo borra.
- Precios en la **unidad mínima** de la moneda de la empresa (`price_cents`: 2550 PEN = S/ 25,50; en CLP, 1 = 1 peso).
- Horas en `"HH:MM"`; días 1 = lunes … 7 = domingo. Tramos del mismo día solapados → 422 `intervals[i]`.

### Disponibilidad y bloqueos
- Los bloqueos se crean en **hora local de la sucursal** (`"2027-01-04T09:00"`) y el servidor los convierte
  con su zona horaria; se devuelven en UTC. Una hora local inexistente (salto de primavera) → 422.
- `GET /availability` devuelve `{ date, timezone, slots: [{ starts_at, ends_at, employee_ids }] }` con
  instantes UTC. Muéstralos en `timezone`, no en la zona del navegador.
- Reglas del cálculo (detalle en `availability/domain.rs`): horario del local ∩ horario del empleado;
  horas de inicio cada `slot_interval_minutes` desde medianoche local; el servicio debe acabar antes del
  cierre (la limpieza puede pasar del cierre); ni el servicio ni su limpieza pueden pisar un bloqueo;
  entre `ahora + min_advance_minutes` y `hoy + max_advance_days`.
- Las reservas existentes **todavía no se descuentan**: llegan en la F3.4.

### Ejemplo: registro

```http
POST /api/v1/auth/register
X-CSRF-Token: <token de /auth/csrf>
Content-Type: application/json

{
  "full_name": "Ana Pérez", "email": "ana@example.com", "password": "una-clave-segura",
  "business_name": "Barbería Centro", "business_slug": "barberia-centro",
  "business_type": "barbershop", "timezone": "America/Lima", "currency": "PEN"
}
```

`201 Created` + `Set-Cookie: rp_session=…; HttpOnly; SameSite=Lax; Secure`

```json
{
  "user": { "id": "…", "email": "ana@example.com", "full_name": "Ana Pérez", "is_superadmin": false },
  "tenant": { "id": "…", "slug": "barberia-centro", "name": "Barbería Centro", "role": "owner" }
}
```
