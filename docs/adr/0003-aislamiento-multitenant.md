# ADR 0003 — Aislamiento multi-tenant

- Estado: aceptado (2026-12-20); se implementa a partir de la Fase 3.1.

## Opciones
- **Base de datos por tenant:** aislamiento máximo, pero un coste operativo y de migraciones inviable a escala.
- **Esquema por tenant:** también complica las migraciones y el pool de conexiones.
- **Tablas compartidas con `tenant_id`:** simple y escalable; el riesgo es olvidar un filtro.

## Decisión
Tablas compartidas con `tenant_id`, con tres capas de defensa:
1. **Aplicación:** `TenantCtx` (derivado del token, nunca del cliente) obligatorio en las firmas de los repos,
   más la comprobación de permiso en el handler.
2. **Esquema:** FKs compuestas `(tenant_id, id)` que impiden referencias cruzadas.
3. **PostgreSQL RLS:** políticas por `current_setting('app.tenant_id')`, fijado con `SET LOCAL` en cada
   transacción y con un rol de aplicación sin `BYPASSRLS`.

## Consecuencias
- Cada endpoint de negocio tendrá un test de acceso cruzado entre tenants.
- Las operaciones de Superadmin y las tareas de mantenimiento usan un rol o una conexión distintos y auditados.
