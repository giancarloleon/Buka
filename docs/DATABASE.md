# Base de datos

PostgreSQL 18. Las migraciones son versionadas con SQLx en `backend/migrations/` y se aplican al arrancar la API
y en cada test (`#[sqlx::test]` crea una base de datos temporal por test).

## Convenciones
- PK `uuid` generada con `uuidv7()` (nativo en PG 18): ordenable en el tiempo y sin colisiones.
- Instantes en `timestamptz` (UTC). La zona horaria del negocio se guarda como nombre IANA (`America/Lima`, por ejemplo).
- Dinero en enteros (`price_cents bigint`) más un código de moneda; nunca `float`.
- Todas las tablas de negocio llevan `tenant_id uuid NOT NULL`, índices `(tenant_id, …)` y FKs compuestas
  `(tenant_id, id)` para que una fila no pueda referenciar otra de un tenant distinto.
- `created_at` / `updated_at` con el trigger `set_updated_at()`.

## Migraciones aplicadas

| Migración | Contenido |
|---|---|
| `20261220000001_foundation` | Extensiones `citext` y `btree_gist`; función `set_updated_at()` |
| `20261221000001_auth_tenants` | `users`, `tenants`, `memberships`, `sessions`, `password_reset_tokens`; rol `reservapro_tenant` y RLS |
| `20261222000001_catalog` | `branches`, `business_hours` (tipo `timerange`), `services`, `employees`, `employee_services`; RLS |
| `20261223000001_availability` | Configuración de reservas en `tenants`; `employee_schedules`, `time_blocks`; RLS |
| `20261224000001_bookings` | `tenants.require_booking_approval`; `customers`, `bookings` con restricción anti-solape; RLS |
| `20261225000001_public_booking` | `bookings.public_token_hash` (SHA-256 del enlace de gestión del cliente) |
| `20261226000001_invitations` | `invitations`; vínculo único empleado ↔ cuenta; vista `tenant_members`; RLS |
| `20261227000001_notifications` | Ajustes de avisos en `tenants`; `booking_links` (sustituye a `bookings.public_token_hash`, que se migra); `bookings.reminder_sent_for`; cola `notifications`; RLS |
| `20261228000001_account_security` | `users.email_verified_at` (las cuentas existentes quedan verificadas), `sessions.device`, `email_verification_tokens` |
| `20261229000001_customer_reschedule` | `tenants.customer_change_min_hours` y `customer_max_reschedules`; `bookings.customer_reschedules`; tipos de aviso `booking_rescheduled_by_customer` y `team_booking_rescheduled` |
| `20261230000001_email_change_two_factor` | `email_change_requests`; `users.totp_secret` (cifrado), `totp_enabled_at`, `totp_last_step`; `recovery_codes`; `login_challenges` (sin RLS: identidad global) |
| `20261231000001_billing` | `subscriptions` (una por empresa; las existentes quedan en Pro sin fin) y `subscription_events` (historial); índice `bookings (tenant_id, created_at)`; RLS con solo `SELECT, INSERT` para `reservapro_tenant` |
| `20270101000001_plan_notices` | Tipos de aviso `plan_ending` y `plan_ended` (sin reserva: `notifications.booking_id` pasa a ser opcional); `subscriptions.ending_notice_for` y `ended_notice_for`, con `UPDATE` solo de esas columnas para `reservapro_tenant` |
| `20270102000001_sports_courts` | Tipo de negocio `sports_court` |
| `20270103000001_service_rates` | `service_rates`: tarifas por franja (día, hora de inicio, precio) por servicio, sin solapes por día (EXCLUDE); RLS |
| `20270104000001_multi_slot_bookings` | `tenants.max_public_slots` (1–4; 2 en canchas) |
| `20270105000001_booking_series` | `booking_series` (reserva fija semanal, RLS) y `bookings.series_id`; avisos `booking_series_created` y `booking_series_cancelled` |

### Identidad y empresas (F3.1)

```mermaid
erDiagram
  users ||--o{ memberships : "pertenece a"
  tenants ||--o{ memberships : "tiene"
  users ||--o{ sessions : "inicia"
  tenants |o--o{ sessions : "empresa activa"
  users ||--o{ password_reset_tokens : "solicita"
  users {
    uuid id PK
    citext email UK
    text password_hash
    bool is_superadmin
  }
  tenants {
    uuid id PK
    text slug UK
    text business_type
    text timezone
    text currency
  }
  memberships {
    uuid tenant_id PK
    uuid user_id PK
    text role
  }
  sessions {
    uuid id PK
    bytea token_hash UK
    timestamptz idle_expires_at
    timestamptz absolute_expires_at
    timestamptz revoked_at
  }
```

- `tenants.slug` forma la URL pública `/b/<slug>`; su CHECK replica la validación de la API.
- `sessions.token_hash` y `password_reset_tokens.token_hash` son SHA-256: los tokens en claro nunca se guardan.
- Roles con CHECK de texto (`owner|admin|employee`), mapeados a `enum Role` en Rust.

### Catálogo (F3.2)

```mermaid
erDiagram
  tenants ||--o{ branches : tiene
  branches ||--o{ business_hours : abre
  branches ||--o{ employees : emplea
  tenants ||--o{ services : ofrece
  employees ||--o{ employee_services : realiza
  services ||--o{ employee_services : "realizado por"
```

- **FKs compuestas** `(tenant_id, id)`: `business_hours`, `employees` y `employee_services` referencian a su
  padre por `(tenant_id, …)`. Un empleado de la empresa A no puede apuntar a una sucursal o un servicio de B
  aunque el código lo intentara (test `database_layers_block_cross_tenant_rows`).
- **Horario sin solapes**: `EXCLUDE USING gist (branch_id WITH =, weekday WITH =, timerange(opens_at, closes_at) WITH &&)`.
  `timerange` es un tipo de rango propio sobre `time`. La API valida antes (`branches/domain.rs`); la
  restricción es la red de seguridad.
- `services`: nombre único por empresa sin distinguir mayúsculas (`UNIQUE (tenant_id, lower(name))`).
  `price_cents bigint` en la unidad mínima; `buffer_minutes` = limpieza o preparación tras el servicio.
- `employees.branch_id … ON DELETE RESTRICT`: no se borra una sucursal con empleados (la API responde 409).
- `employees.user_id` (opcional) enlazará con una cuenta cuando existan las invitaciones.

### Disponibilidad (F3.3)

- `tenants.slot_interval_minutes` (5/10/15/20/30/60, por defecto 15), `min_advance_minutes` (por defecto 60) y
  `max_advance_days` (por defecto 60).
- `employee_schedules`: mismo formato y restricción anti-solape que `business_hours`. Sin filas = el empleado
  usa el horario del local; con filas, los días sin tramos libra y los huecos entre tramos son descansos.
  Por eso no hay tabla de descansos: sería un segundo modo de expresar lo mismo.
- `time_blocks`: instantes UTC (`starts_at`, `ends_at`), con `employee_id` opcional (`NULL` = toda la sucursal).
  FKs compuestas a sucursal y empleado.

### Reservas (F3.4)

```sql
CONSTRAINT bookings_no_overlap EXCLUDE USING gist (
    employee_id WITH =,
    tstzrange(starts_at, occupied_until, '[)') WITH &&
) WHERE (status IN ('pending', 'confirmed'))
```

- `ends_at` es el fin del servicio; `occupied_until` = fin + limpieza. La restricción usa `occupied_until`.
- Rango semiabierto `[)`: una reserva puede empezar justo cuando acaba la limpieza de la anterior.
- Solo cuentan las activas: cancelar libera el hueco sin borrar la fila (historial).
- Precio, moneda y duración se guardan en la reserva (no se recalculan si cambia el servicio).
- FKs compuestas a sucursal, empleado, servicio y cliente, sin `ON DELETE`: con reservas no se pueden borrar.
- Tests: 10 peticiones simultáneas a la API y 8 inserciones directas en paralelo → exactamente 1 reserva.

### Notificaciones (F5.1)

- `notifications` es la cola ("transactional outbox"): cada aviso se inserta en la misma transacción que el
  cambio de la reserva. `status`: `pending` → `sent`, `skipped` (ya no procede: reserva cancelada, cliente
  sin email, miembro retirado) o `failed` (agotados 5 intentos). `recipient_user_id` NULL = el cliente;
  si no, un miembro del equipo (CHECK: los tipos `team_*` y solo ellos llevan destinatario).
- `booking_links`: un token por correo enviado al cliente (solo su SHA-256); todos abren la reserva.
- `bookings.reminder_sent_for` guarda la hora de inicio cuyo recordatorio ya se gestionó: al reprogramar deja
  de coincidir con `starts_at` y el recordatorio vuelve a tocar, sin tener que "reiniciar" nada.
- `bookings` gana `UNIQUE (tenant_id, id)` como destino de las FK compuestas de estas tablas.
- F5.3: `bookings.customer_reschedules` cuenta solo los cambios de hora hechos por el cliente con su enlace;
  se compara con `tenants.customer_max_reschedules`. Las reglas (plazo y límite) viven en
  `bookings::domain::CustomerPolicy`, con tests unitarios.

### Planes (F6.2)

- `subscriptions.plan` guarda lo concedido (`free` o `pro`) y `pro_until` el fin del periodo Pro (NULL = sin
  fin). `trial` indica que ese periodo es la prueba del registro. Unos CHECK impiden un Free con fecha o un
  `trial` sin fecha.
- El plan que se aplica lo calcula `billing::domain::Subscription::effective_plan`: un Pro con `pro_until`
  vencido funciona como Free. No hace falta ningún proceso que «apague» el plan. La consulta de recordatorios
  repite esa regla en SQL.
- El rol de las peticiones no tiene `UPDATE` sobre `subscriptions`: un fallo en un handler no puede regalar un
  plan. Los cambios los hace el operador (`api billing`) con el rol propietario y quedan en
  `subscription_events`, junto con `source` (`signup`, `cli`, `migration`) y una nota.
- Para que dos peticiones simultáneas no superen un límite, las altas que cuentan para él (empleados activos
  y reservas del mes) se serializan por empresa con `pg_advisory_xact_lock`. Solo se bloquea en Free.

- F6.3: `ending_notice_for` y `ended_notice_for` guardan el `pro_until` del que ya se avisó, igual que
  `bookings.reminder_sent_for`. Al renovar, `pro_until` cambia y el aviso vuelve a tocar. El rol de las
  peticiones solo puede actualizar esas dos columnas (`GRANT UPDATE (…)` por columna): sigue sin poder
  cambiar el plan.

### Row Level Security

Todas las tablas de negocio (`tenants`, `memberships` y las del catálogo) tienen RLS activado con la política `tenant_isolation` para el rol
`reservapro_tenant`. `db::begin_tenant_tx` abre una transacción con:

```sql
SELECT set_config('app.tenant_id', '<uuid>', true);  -- local a la transacción
SET LOCAL ROLE reservapro_tenant;                     -- no es dueño de las tablas: le aplican las políticas
```

Los flujos sin empresa activa (registro, login, sesiones) usan el rol de conexión, dueño de las tablas.
**En producción**, el usuario de conexión debe ser miembro de `reservapro_tenant` (la migración hace
`GRANT reservapro_tenant TO current_user`) y no debe ser superusuario.

## Modelo previsto (F3.3 en adelante)

```mermaid
erDiagram
  users ||--o{ memberships : tiene
  tenants ||--o{ memberships : tiene
  tenants ||--o{ branches : tiene
  branches ||--o{ business_hours : abre
  branches ||--o{ employees : emplea
  employees }o--o{ services : "ofrece (employee_services)"
  employees ||--o{ work_schedules : trabaja
  employees ||--o{ time_blocks : bloquea
  tenants ||--o{ customers : tiene
  bookings }o--|| employees : asignada
  bookings }o--|| services : de
  bookings }o--|| customers : para
```

Puntos clave:
- `customers` pertenece al tenant; `user_id` es opcional, para reservar sin cuenta.
- Cada tabla de negocio nueva se añade a RLS con la misma política y los `GRANT` al rol `reservapro_tenant`.
