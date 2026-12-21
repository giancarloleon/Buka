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

## Estado actual (Fase 2)

Migración `20261220000001_foundation.sql`: extensiones `citext` y `btree_gist`, y función `set_updated_at()`.

## Modelo previsto (Fase 3)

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
- `users` es la identidad global; el rol por empresa vive en `memberships (user_id, tenant_id, role)`.
- `customers` pertenece al tenant; `user_id` es opcional, para reservar sin cuenta.
- **Anti-solapamiento de reservas**, garantizado por la base de datos incluso con peticiones concurrentes:

```sql
ALTER TABLE bookings ADD CONSTRAINT bookings_no_overlap
  EXCLUDE USING gist (employee_id WITH =, during WITH &&)
  WHERE (status IN ('pending', 'confirmed'));
```

  `during` es un `tstzrange` que incluye la duración del servicio y el tiempo de limpieza. Si se viola
  (SQLSTATE `23P01`), la API responde `409 Conflict`.
- **RLS** ([ADR 0003](adr/0003-aislamiento-multitenant.md)): políticas `tenant_id = current_setting('app.tenant_id')::uuid`,
  con `SET LOCAL` en cada transacción y un rol de aplicación sin `BYPASSRLS`.
