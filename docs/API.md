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
| 402 | `plan_limit`: la acción supera un límite del plan Free (el mensaje lo explica) |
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
| POST | `/api/v1/auth/login` | — · rate limit | Inicia sesión en la empresa más antigua del usuario. Con 2FA activa responde `{ "two_factor_required": true }` y la cookie `rp_2fa` (5 min) en lugar del perfil |
| POST | `/api/v1/auth/login/2fa` | cookie `rp_2fa` · rate limit | `{ code }` de la app o de recuperación; abre la sesión (200 perfil; 422 `code`; 400 si caducó o tras 5 fallos: vuelta a la contraseña) |
| POST | `/api/v1/auth/logout` | opcional | Revoca la sesión y borra la cookie (204, idempotente) |
| GET | `/api/v1/auth/me` | sesión | Usuario y empresa activa con su rol |
| POST | `/api/v1/auth/password/forgot` | — · rate limit | Envía el enlace de recuperación (202 siempre) |
| POST | `/api/v1/auth/password/reset` | — · rate limit | Cambia la contraseña con el token; revoca las sesiones y verifica el email (204) |
| POST | `/api/v1/auth/email/verify` | — · rate limit | `{ token }` del correo; verifica el email (204; 400 si no vale, ya se usó o caducó) |
| POST | `/api/v1/auth/email/resend` | sesión · rate limit | Reenvía el enlace de verificación; invalida el anterior (202) |
| POST | `/api/v1/auth/password/change` | sesión · rate limit | `{ current_password, new_password }`; cierra las demás sesiones (204; 422 `current_password`) |
| POST | `/api/v1/auth/email/change` | sesión · rate limit | `{ new_email, password }`; enlace al email nuevo y aviso al actual (202; 422 `password`/`new_email`; 409 si otra cuenta lo usa) |
| POST | `/api/v1/auth/email/change/confirm` | — · rate limit | `{ token }` del correo; cambia el email y cierra las demás sesiones (204; 400 si no vale; 409 si otra cuenta lo tomó) |
| GET | `/api/v1/auth/2fa` | sesión | `{ enabled, recovery_codes_remaining }` |
| POST | `/api/v1/auth/2fa/setup` | sesión · rate limit | `{ password }`; devuelve `{ secret, otpauth_uri }` para la app (409 si ya está activa) |
| POST | `/api/v1/auth/2fa/enable` | sesión · rate limit | `{ code }`; activa, cierra las demás sesiones y devuelve `{ recovery_codes }` (solo esta vez) |
| POST | `/api/v1/auth/2fa/disable` | sesión · rate limit | `{ password, code }`; desactiva y borra los códigos (204) |
| POST | `/api/v1/auth/2fa/recovery-codes` | sesión · rate limit | `{ password, code }`; diez códigos nuevos, los anteriores dejan de valer |
| GET | `/api/v1/auth/sessions` | sesión | Sesiones abiertas del usuario: `device`, `created_at`, `last_seen_at`, `current` |
| DELETE | `/api/v1/auth/sessions/{id}` | sesión | Cierra otra sesión propia (204; 404 si no es suya; 409 si es la actual) |
| POST | `/api/v1/auth/sessions/revoke-others` | sesión | Cierra todas las sesiones propias menos la actual (204) |
| GET | `/api/v1/tenant` | cualquier rol | Perfil de la empresa activa |
| PATCH | `/api/v1/tenant` | owner, admin | Actualiza nombre, zona, moneda, configuración de reservas (`slot_interval_minutes`, `min_advance_minutes`, `max_advance_days`, `require_booking_approval`) y de avisos (`reminders_enabled`, `reminder_hours_before` de 1 a 72, `notify_team`) y de cambios del cliente (`customer_change_min_hours` de 0 a 168, `customer_max_reschedules` de 0 a 10) |
| GET | `/api/v1/billing` | owner, admin | Plan efectivo (`free`/`pro`), `status` (`trialing`, `active`, `expired`, `free`), `pro_until`, `trial_days_left`, `limits`, `free_limits`, `pro_limits`, `usage` (`active_employees`, `bookings_this_month`), `pro_price` y `payment_instructions` |
| GET | `/api/v1/branches` | cualquier rol | Sucursales (el registro crea la principal) |
| POST | `/api/v1/branches` | owner, admin | Crea sucursal; sin `timezone` hereda la de la empresa |
| GET · PATCH · DELETE | `/api/v1/branches/{id}` | lectura: todos · escritura: owner, admin | `DELETE` → 409 si es la última o tiene empleados |
| GET · PUT | `/api/v1/branches/{id}/hours` | lectura: todos · escritura: owner, admin | Horario semanal completo; `PUT` lo sustituye |
| GET · POST | `/api/v1/services` | lectura: todos · escritura: owner, admin | Servicios (nombre único por empresa → 409) |
| GET · PATCH · DELETE | `/api/v1/services/{id}` | lectura: todos · escritura: owner, admin | |
| PUT | `/api/v1/services/{id}/employees` | owner, admin | Sustituye los empleados que realizan el servicio |
| GET · PUT | `/api/v1/services/{id}/rates` | lectura: todos · escritura: owner, admin | Tarifas por franja `{ rates: [{ weekday, starts_at, ends_at, price_cents }] }`; `PUT` las sustituye (422 si se solapan en un día). Fuera de las franjas se cobra `price_cents` del servicio |
| GET · POST | `/api/v1/employees` | lectura: todos · escritura: owner, admin | Empleados; `POST` acepta `service_ids` |
| GET · PATCH · DELETE | `/api/v1/employees/{id}` | lectura: todos · escritura: owner, admin | |
| PUT | `/api/v1/employees/{id}/services` | owner, admin | Sustituye los servicios del empleado |
| GET · PUT | `/api/v1/employees/{id}/schedule` | lectura: todos · escritura: owner, admin | Horario propio; `[]` = usa el horario del local |
| GET | `/api/v1/time-blocks?from&to&employee_id` | cualquier rol | Bloqueos que se solapan con el rango (por defecto, próximos 90 días) |
| POST | `/api/v1/time-blocks` | owner, admin | Bloqueo de un empleado (`employee_id`) o de toda la sucursal (`branch_id`) |
| DELETE | `/api/v1/time-blocks/{id}` | owner, admin | |
| GET | `/api/v1/availability?service_id&date&employee_id` | cualquier rol | Horas libres de un día, combinando empleados; cada hora trae su `price_cents` (tarifa de la franja o precio base) |
| GET · POST | `/api/v1/customers?q=` | cualquier rol | Clientes (búsqueda por nombre, email o teléfono; máx. 200) |
| GET · PATCH | `/api/v1/customers/{id}` | cualquier rol | Ficha del cliente con nº de reservas |
| GET | `/api/v1/bookings?from&to&employee_id&customer_id&status` | cualquier rol | Reservas que se solapan con el rango (máx. 92 días salvo con `customer_id`) |
| POST | `/api/v1/bookings` | cualquier rol | Crea reserva: `customer_id` o `customer` nuevo; sin `employee_id`, el primero libre |
| GET | `/api/v1/bookings/{id}` | cualquier rol | |
| POST | `/api/v1/bookings/{id}/reschedule` | cualquier rol | Nueva hora (y opcionalmente empleado); conserva duración y precio |
| POST | `/api/v1/bookings/{id}/status` | cualquier rol | `confirmed`, `cancelled` (con `reason`), `completed`, `no_show` |
| POST | `/api/v1/booking-series/preview` | cualquier rol (empleado de salón: solo su agenda) | `{ service_id, employee_id, first_date, start_time, weeks }` (1–26): cada fecha con `available` y `reason`, sin reservar nada |
| GET · POST | `/api/v1/booking-series` | cualquier rol (empleado de salón: solo su agenda) | Reservas fijas con `upcoming` y `next_starts_at` · crear con `customer_id` o `customer`: reserva las fechas libres, salta las demás (`created`, `skipped`; 409 si ninguna está libre) y envía un solo correo al cliente |
| POST | `/api/v1/booking-series/{id}/cancel` | cualquier rol (empleado de salón: solo su agenda) | `{ reason? }`: anula las fechas futuras activas, con un solo correo (409 si ya estaba cancelada) |
| GET | `/api/v1/auth/tenants` | sesión | Empresas a las que pertenece el usuario |
| POST | `/api/v1/auth/switch-tenant` | sesión | `{ tenant_id }`: cambia la empresa activa (404 si no pertenece) |
| GET | `/api/v1/team/members` | owner, admin | Miembros con rol y ficha de empleado vinculada |
| DELETE | `/api/v1/team/members/{user_id}` | owner, admin | Retira (no al propietario; un admin no retira admins; nadie a sí mismo) |
| GET · POST | `/api/v1/team/invitations` | owner, admin | Pendientes · invitar `{ email, role, employee_id? }` (solo el propietario invita admins) |
| DELETE | `/api/v1/team/invitations/{id}` | owner, admin | Anular |
| GET | `/api/v1/invitations/lookup?token=` | — · rate limit | Vista previa: negocio, email, rol, `account_exists` |
| POST | `/api/v1/invitations/accept` | — · rate limit | `{ token, password, full_name? }`: crea o verifica la cuenta, une y abre sesión |
| GET | `/api/v1/dashboard/summary?from_date&to_date` | owner, admin | Indicadores del periodo (fechas locales, ambas incluidas, máx. 366 días) |
| GET | `/api/v1/analytics/occupancy?from_date&to_date` | owner, admin · Pro | Ocupación total, por recurso y por día de la semana × hora (402 en Free) |
| GET | `/api/v1/analytics/customers?from_date&to_date` | owner, admin · Pro | Clientes nuevos y recurrentes, 10 mejores clientes y reservas por canal (402 en Free) |
| GET | `/api/v1/analytics/comparison?from_date&to_date&previous_from&previous_to` | owner, admin · Pro | Totales y ocupación de dos periodos (402 en Free) |
| GET | `/api/v1/analytics/bookings.csv?from_date&to_date` | owner, admin · Pro | Reservas del periodo en CSV, como archivo adjunto (402 en Free) |

### Límites del plan (F6.2)

En el plan Free (o con la prueba o el periodo Pro ya terminados), la API rechaza con **402 `plan_limit`**:

- `POST /employees` o `PATCH /employees/{id}` que dejarían más de 1 empleado activo. Crear inactivos y editar
  sigue permitido.
- `POST /bookings` a partir de la reserva 50 del mes natural, en la zona horaria del negocio. Cuentan todas las
  reservas creadas, en cualquier estado.
- `POST /team/invitations`. Si la invitación se envió durante la prueba, `POST /invitations/accept` responde 409.

La página pública responde **409** al llegar al límite mensual («no admite más reservas online este mes»), sin
mencionar el plan. Nada se borra ni se desactiva al bajar a Free. Los recordatorios no se envían mientras el
negocio no tenga Pro.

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
- Las reservas `pending` y `confirmed` se descuentan, con su limpieza incluida.

### Reservas
- **Alcance por rol:** propietario y administradores gestionan todas. Un empleado, solo las de su ficha
  vinculada (listar, ver, crear —siempre en su agenda—, reprogramar y cambiar estado); las de otros
  responden 404. Una cuenta de empleado sin ficha vinculada recibe 403. Un empleado también puede cambiar
  su propio horario y crear o borrar sus propios bloqueos.
- `starts_at` en **hora local de la sucursal**; se devuelve en UTC junto con `timezone`.
- **Conflictos:** `409` con `fields: [starts_at]` si el hueco está ocupado. Lo garantiza una restricción
  `EXCLUDE` de PostgreSQL, así que dos peticiones simultáneas nunca crean reservas solapadas.
- Fuera del horario o sin tiempo antes del cierre → `422 starts_at`.
- Desde el panel, el personal puede reservar fuera de la rejilla y sin antelación mínima (atención sin cita);
  el horario, los bloqueos y las demás reservas se respetan siempre.
- Estados: `pending → confirmed → completed | no_show`, y `cancelled` desde `pending` o `confirmed`.
  `completed`/`no_show` solo cuando la cita ya ha empezado. Transición no válida → `409 status`.
  Repetir el estado actual es idempotente.
- Estado inicial: `confirmed`, o `pending` si la empresa tiene `require_booking_approval = true`.
- Precio, moneda, duración y limpieza se congelan al reservar.
- Un servicio, empleado o sucursal con reservas no se puede borrar (`409`); hay que desactivarlo.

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

`business_type`: `barbershop`, `hair_salon` o `sports_court`. En canchas, cada «empleado» de la API es una
cancha y cada «servicio» una modalidad (Fútbol 5 · 60 min). El motor de reservas es el mismo. `GET /auth/me`
devuelve `tenant.business_type` para que el panel adapte sus textos.

`201 Created` + `Set-Cookie: rp_session=…; HttpOnly; SameSite=Lax; Secure`

```json
{
  "user": { "id": "…", "email": "ana@example.com", "full_name": "Ana Pérez", "is_superadmin": false },
  "tenant": { "id": "…", "slug": "barberia-centro", "name": "Barbería Centro", "role": "owner" }
}
```

### Indicadores
`GET /dashboard/summary` devuelve `totals` (reservas por estado, ingresos realizados —completadas— y previstos
—pendientes y confirmadas—, clientes nuevos), `by_day` (serie diaria completa, días vacíos a cero),
`by_service` y `by_employee` (top 20). Las fechas son locales de la sucursal principal y se convierten con
`AT TIME ZONE`. Solo suman reservas en la moneda actual de la empresa. Los empleados reciben 403: los
indicadores incluyen ingresos.

### Analítica (F8, plan Pro)
Mismo rango de fechas locales que los indicadores, mismo permiso (`ReportsRead`) y, además, el plan: en Free
responden 402 `plan_limit`.
- `occupancy`: `open_minutes` = horario del local ∩ horario del recurso, menos bloqueos; `booked_minutes` = la parte
  de las reservas pendientes, confirmadas y completadas (sin limpieza) dentro de ese horario. `heatmap` solo trae
  las celdas con horario abierto (`weekday` 1–7, `hour` local 0–23).
- `customers`: `customers.returning` = con una reserva no cancelada anterior al periodo. Canal: `recurring` si
  tiene `series_id`, `online` si no tiene `created_by` y `panel` en otro caso; siempre los tres, en ese orden.
- `comparison`: el cliente decide el periodo de referencia (semana, mes o 30 días anteriores).
- `bookings.csv`: RFC 4180 con BOM UTF-8, una fila por reserva en la hora local de su sucursal, celdas protegidas
  contra fórmulas y `Cache-Control: no-store`.

## API pública (`/api/v1/public/{slug}`)

Sin sesión. La empresa se identifica por el slug de la URL; un slug desconocido responde 404. Las mutaciones
también exigen el token CSRF (la SPA lo gestiona sola).

| Método | Ruta | Límite por IP | Descripción |
|---|---|---|---|
| GET | `/public/{slug}` | lectura (60, ≈2/s) | Negocio, servicios activos con empleados (con `min_price_cents`/`max_price_cents` según sus tarifas), nombres de empleados y `opening_hours` (horario semanal de la sucursal principal: `weekday`, `opens_at`, `closes_at`) |
| GET | `/public/{slug}/availability?service_id&date&employee_id` | lectura | Horas libres para clientes |
| GET | `/public/{slug}/availability/days?service_id&from&days&employee_id` | lectura | `{ available: [fechas] }`: días con alguna hora libre, de `from` durante `days` (1 a 14, por defecto 14) |
| POST | `/public/{slug}/bookings` | escritura (5, ≈5/min) | Reserva del cliente; devuelve `manage_token`. Con `extra_starts_at` (hasta `business.max_public_slots` horas en total) crea varias reservas a la vez, todas o ninguna, y devuelve las demás en `also`, cada una con su `manage_token` |
| GET | `/public/{slug}/bookings/{id}?token=` | lectura | Ver la reserva con el token de su enlace |
| POST | `/public/{slug}/bookings/{id}/cancel` | escritura | `{ token }`; cancela dentro del plazo del negocio |
| POST | `/public/{slug}/bookings/{id}/reschedule` | escritura | `{ token, starts_at, employee_id? }`; cambia la hora dentro del plazo y del número de cambios |

Reglas:
- Solo se exponen datos públicos: nunca emails o teléfonos de empleados ni datos de otros clientes.
- La página solo se publica cuando el propietario ha verificado su email; antes, `404` como un slug que no existe.
- El cliente solo puede reservar **horas ofrecidas** (rejilla) entre `ahora + min_advance_minutes` y
  `hoy + max_advance_days`. Otra hora → `422 starts_at`; ocupada → `409`.
- `customer.phone` es obligatorio; `customer.email` es opcional y, si se da, el cliente recibe la
  confirmación, los cambios y el recordatorio, cada uno con su propio enlace `…/b/{slug}/reserva/{id}?token=…`.
  El `manage_token` de la respuesta es otro enlace válido más.
- La ficha de cliente existente solo se reutiliza si coinciden **email y teléfono**; si no, se crea otra.
- Token incorrecto = `404` (no revela si la reserva existe). Se guarda solo su SHA-256.
- Los errores de campos anidados usan rutas con punto: `customer.phone`.
- **Cambios del cliente (F5.3):** cancelar y reprogramar se admiten hasta `customer_change_min_hours` antes de
  la cita (0 = hasta que empiece); reprogramar, como mucho `customer_max_reschedules` veces por reserva
  (0 = no se permite; los cambios del panel no cuentan). Fuera de plazo, cambios agotados o reserva no
  activa → `409` con el motivo. La nueva hora sigue las mismas reglas que al reservar (horas ofrecidas,
  ventana de reserva); la propia reserva no cuenta como ocupación. Sin `employee_id`, cualquier profesional
  libre. Si el negocio confirma manualmente (`require_booking_approval`), la reserva vuelve a `pending`.
  Avisa al cliente ("Has cambiado tu reserva") y al equipo.
- La vista de la reserva incluye `service_id`, `employee_id`, `can_cancel`, `can_reschedule`,
  `changes_until` (último momento para cambios online) y `reschedules_left`, calculados en el servidor.
