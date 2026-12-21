# Arquitectura

## Visión general

Monolito modular ([ADR 0001](adr/0001-monolito-modular.md)): un único binario Rust con módulos por dominio y
una SPA React. Un solo despliegue y una sola base de datos, con límites internos claros para poder extraer
servicios más adelante si una métrica lo justifica.

```mermaid
flowchart LR
  B[SPA React] -->|"/api (mismo origen, cookies httpOnly)"| RP[Reverse proxy / CDN]
  P["Página pública /b/:slug"] --> RP
  RP --> A[Axum API]
  A --> L["Capas: request-id → trace → CORS → timeout → auth → TenantCtx"]
  L --> M[Módulos de dominio]
  M --> PG[(PostgreSQL + RLS)]
  M -. futuro .-> R[(Redis)]
  M -. futuro .-> E[Correo / SMS]
```

## Backend (`backend/crates/api`)

```
src/
  main.rs        arranque: config → logs → pool → migraciones → servidor
  app.rs         Router + capas transversales + documento OpenAPI
  config.rs      variables de entorno validadas (Debug redacta secretos)
  error.rs       AppError → respuesta JSON uniforme
  db.rs          pool PostgreSQL y migraciones embebidas
  state.rs       AppState compartido (pool + config)
  telemetry.rs   tracing (pretty en local, JSON en producción)
  modules/
    health.rs    liveness y readiness
    <dominio>/   handlers · dto · domain · service · repo   (Fase 3)
```

Flujo de una petición de negocio (a partir de la Fase 3):

```mermaid
sequenceDiagram
  participant C as Cliente
  participant H as Handler
  participant S as Service
  participant R as Repo
  participant DB as PostgreSQL
  C->>H: HTTP + cookie de sesión
  H->>H: extractor Auth → TenantCtx (tenant_id del token, rol)
  H->>H: valida DTO y comprueba el permiso
  H->>S: caso de uso (TenantCtx, datos validados)
  S->>R: operaciones dentro de una transacción
  R->>DB: SET LOCAL app.tenant_id; consultas parametrizadas
  DB-->>C: resultado o AppError (JSON)
```

Responsabilidades por capa:
- **Handler:** HTTP ⇄ dominio (extractores, DTO, códigos de estado). Sin lógica de negocio.
- **Service:** reglas de negocio y orquestación de transacciones.
- **Repo:** SQL. Recibe siempre el `TenantCtx` o el `tenant_id` derivado de él.
- **Domain:** tipos y reglas puras, testeables sin base de datos (p. ej. el cálculo de disponibilidad).

## Frontend (`frontend/src`)

```
app/        providers (QueryClient), router
features/   una carpeta por funcionalidad: api.ts (queries/mutations), componentes, esquemas Zod
pages/      composición de features por ruta
shared/     api/client.ts, UI base, utilidades
test/       setup de Vitest
```

- **Estado remoto:** TanStack Query; no se duplica en estado global.
- **Contrato con la API:** cada respuesta se valida con Zod en `apiRequest`. Los tipos se generarán desde
  `/api/openapi.json` cuando haya endpoints de negocio.
- **Mismo origen:** en desarrollo, Vite hace de proxy de `/api` y `/health`; en producción, un reverse proxy sirve
  la SPA y la API bajo el mismo dominio. Así las cookies `SameSite=Lax` funcionan sin CORS ([ADR 0002](adr/0002-sesiones-cookies.md)).

## Extensibilidad por vertical

El núcleo modela "recursos reservables" (hoy, empleados). Cada tenant tiene un `business_type`. Los
verticales nuevos (canchas, mesas) añaden módulos y tipos de recurso sin bifurcar el motor de
disponibilidad ni el de reservas.
