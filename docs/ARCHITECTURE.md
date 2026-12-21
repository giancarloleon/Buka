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
  A --> L["Capas: request-id → trace → CORS → timeout → CSRF → rate limit (auth) → sesión → TenantCtx"]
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
  authz.rs       Role, Permission (matriz) y extractor TenantCtx
  extract.rs     ValidatedJson<T>: JSON + validator con errores uniformes
  validation.rs  validadores compartidos (email, nombres)
  mail.rs        envío de correo (SMTP / memoria para tests)
  db.rs          pool, migraciones embebidas y begin_tenant_tx (RLS)
  state.rs       AppState compartido (pool + config + mailer)
  telemetry.rs   tracing (pretty en local, JSON en producción)
  modules/
    health.rs    liveness y readiness
    auth/        handlers · dto · service · repo · session · password · csrf · rate_limit
    tenants/     handlers · dto · domain · repo
    branches/    handlers · dto · domain (validación del horario) · repo
    services/    handlers · dto · repo
    employees/   handlers · dto · repo (incluye la relación empleado ↔ servicio y su horario)
    time_blocks/ handlers · dto · repo
    availability/ domain (motor puro) · service (carga datos) · handlers · dto
    customers/   handlers · dto · repo
    bookings/    domain (estados) · service (colocar y validar; canales panel/público) · repo · handlers · dto
    team/        miembros, invitaciones y aceptación
    dashboard/   indicadores del periodo (SQL agregado con fechas locales)
    public/      API pública por slug: perfil, disponibilidad, reservar, gestionar con token
  rate_limit.rs  cuotas por IP (autenticación, lectura pública, escritura pública)
  serde_time.rs  horas "HH:MM" en JSON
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
  H->>H: extractor AuthSession (hash de la cookie → sesión + membresía) → TenantCtx
  H->>H: valida DTO y comprueba el permiso
  H->>S: caso de uso (TenantCtx, datos validados)
  S->>R: operaciones dentro de una transacción
  R->>DB: SET LOCAL app.tenant_id; consultas parametrizadas
  DB-->>C: resultado o AppError (JSON)
```

Responsabilidades por capa:
- **Handler:** HTTP ⇄ dominio (extractores, DTO, códigos de estado). Sin lógica de negocio.
- **Service:** reglas de negocio y orquestación de transacciones.
- **Repo:** SQL. Recibe siempre el `tenant_id` derivado de `TenantCtx` y una conexión de `TenantCtx::begin`
  (transacción con RLS).
- **Domain:** tipos y reglas puras, testeables sin base de datos (p. ej. el cálculo de disponibilidad).

## Frontend (`frontend/src`)

```
app/          providers (QueryClient) y tabla de rutas
features/     una carpeta por funcionalidad:
  auth/         api.ts (hooks de TanStack Query), schemas.ts (Zod), components/, pages/
  tenant/       configuración del negocio (compone las tarjetas de branches/)
  branches/     datos del local y editor de horario (lógica en hours.ts)
  services/     listado y formulario de servicios
  employees/    listado, formulario y página de horario/bloqueos de cada empleado
  availability/ bloqueos (TimeBlocksCard) y vista previa de disponibilidad
  bookings/     agenda del día, nueva reserva, reprogramar, cancelar (lógica en agenda.ts)
  customers/    listado, ficha e historial
  public-booking/ página pública /b/:slug (pasos) y "gestionar mi reserva"
  dashboard/    layout del panel, inicio (hoy + indicadores, gráfica por día, rankings)
  calendar/     calendario semanal por empleado (posiciones en layout.ts)
  team/         equipo (miembros, invitar) y página para aceptar una invitación
pages/        páginas que no pertenecen a una feature (inicio, 404)
components/   ui/ (shadcn/ui, generado) y componentes compartidos (FormField, NativeSelect…)
shared/       api/client.ts (HTTP + CSRF), forms/ (errores del servidor → formulario), lib/
test/         setup y utilidades de Vitest (mockApi, renderApp)
```

- **Estado remoto:** TanStack Query; no se duplica en estado global. La sesión es la query `['auth','me']`
  (`null` = sin sesión); login, registro y logout limpian la caché entera.
- **Alcance del empleado:** `TenantCtx::booking_scope()` (backend) decide qué reservas ve cada rol; la UI
  solo adapta lo que ofrece (`useIsOwnEmployee`, `useIsUnlinkedEmployee`).
- **Rutas protegidas:** `RequireAuth` / `GuestOnly` son UX; la seguridad la impone el backend en cada petición.
- **Formularios:** React Hook Form + Zod. Los errores por campo del backend se trasladan al input afectado
  (`applyServerErrors`).
- **UI:** shadcn/ui (Radix) sobre los tokens de `index.css`; los componentes usan colores semánticos
  (`primary`, `muted`, `destructive`…), nunca colores sueltos. Todos los textos cumplen contraste AA
  (≥ 4,5:1) en claro y oscuro.
- **Tema:** claro, oscuro o el del sistema (`shared/theme`). La preferencia se guarda en `localStorage`
  (no es un dato sensible) y `public/theme-init.js` la aplica antes de cargar React para evitar el destello
  blanco; es un archivo aparte (no un script inline) para permitir una CSP estricta.
- **Accesibilidad:** enlace "Saltar al contenido", títulos de pestaña por página (`usePageTitle`),
  navegación móvil en un panel lateral accesible (Radix), estados de carga con esqueletos y respeto a
  "reducir movimiento". Los errores inesperados de ruta muestran una página amable (`RouteError`).
- **Contrato con la API:** cada respuesta se valida con Zod en `apiRequest`. Los tipos se generarán desde
  `/api/openapi.json` cuando haya endpoints de negocio.
- **Code splitting:** cada pantalla se carga al visitarla (`lazy` en `app/router.tsx`).
- **Dinero:** `shared/lib/money.ts` convierte entre texto y unidad mínima con aritmética de enteros.
- **Mismo origen:** en desarrollo, Vite hace de proxy de `/api` y `/health`; en producción, un reverse proxy sirve
  la SPA y la API bajo el mismo dominio. Así las cookies `SameSite=Lax` funcionan sin CORS ([ADR 0004](adr/0004-sesiones-opacas.md)).

## Extensibilidad por vertical

El núcleo modela "recursos reservables" (hoy, empleados). Cada tenant tiene un `business_type`. Los
verticales nuevos (canchas, mesas) añaden módulos y tipos de recurso sin bifurcar el motor de
disponibilidad ni el de reservas.

## Flujo de autenticación

```mermaid
sequenceDiagram
  participant B as Navegador (SPA)
  participant A as API
  participant DB as PostgreSQL
  B->>A: GET /api/v1/auth/csrf
  A-->>B: { csrf_token } + Set-Cookie rp_csrf
  B->>A: POST /auth/login (X-CSRF-Token)
  A->>A: CSRF ok · rate limit ok · Argon2 verify
  A->>DB: INSERT sessions (sha256(token))
  A-->>B: Set-Cookie rp_session (HttpOnly) + { user, tenant }
  B->>A: PATCH /api/v1/tenant (cookie + X-CSRF-Token)
  A->>DB: sesión válida + membresía (JOIN) → TenantCtx{tenant, rol}
  A->>A: require(TenantUpdate)
  A->>DB: BEGIN; set_config(app.tenant_id); SET LOCAL ROLE reservapro_tenant; UPDATE …
  A-->>B: 200 { tenant }
```

## Motor de disponibilidad

```mermaid
flowchart LR
  BH[Horario del local] --> I((∩))
  ES[Horario del empleado<br/>o el del local si no tiene] --> I
  I --> G[Rejilla local cada N min]
  G --> Z[Hora local → UTC<br/>inexistente: se omite<br/>repetida: la primera]
  Z --> F{¿Cabe antes del cierre?<br/>¿Respeta la antelación?<br/>¿Servicio + limpieza libre<br/>de bloqueos y reservas?}
  F -->|sí| S[Hora disponible]
```

`availability::domain::available_starts` es una función pura: recibe el día, la zona horaria, los tramos,
las ocupaciones y la configuración, y devuelve instantes UTC. No toca la base de datos ni el reloj, por lo que
se prueba con exactitud (incluidos los cambios de hora de Madrid). `availability::service` carga los datos y
combina el resultado de cada empleado.

## Crear una reserva

```mermaid
sequenceDiagram
  participant P as Panel
  participant A as API (bookings::service)
  participant DB as PostgreSQL
  P->>A: POST /bookings {servicio, hora local, cliente}
  A->>DB: BEGIN (RLS) · cliente nuevo si hace falta
  A->>DB: cargar día: horarios, bloqueos, reservas activas
  A->>A: check_start por empleado → primero libre (o 409/422 con motivo)
  A->>DB: INSERT booking (estado según require_booking_approval)
  alt otra petición ganó el hueco entre medias
    DB-->>A: 23P01 bookings_no_overlap
    A-->>P: 409 "Ese horario ya no está disponible"
  else
    DB-->>A: OK · COMMIT
    A-->>P: 201 reserva
  end
```

La comprobación de la aplicación da mensajes claros; la restricción `EXCLUDE` es la garantía cuando dos
peticiones compiten por el mismo hueco.

## Notificaciones

Módulo `modules/notifications`:

1. **Encolar.** Crear, reprogramar o cambiar de estado una reserva llama a `notifications::booking_created`,
   `booking_rescheduled` o `status_changed` dentro de la misma transacción, que insertan filas en
   `notifications`. Si la reserva no se guarda, el aviso tampoco; si se guarda, el aviso no se pierde.
2. **Recordatorios.** `worker::tick` busca reservas activas que empiezan dentro de las
   `reminder_hours_before` horas de su empresa y encola uno por hora de inicio. Una reserva hecha (o movida)
   ya dentro de esa ventana no lo recibe: le basta la confirmación.
3. **Entregar.** El mismo ciclo reclama pendientes con `FOR UPDATE SKIP LOCKED` (seguro con varias réplicas)
   y una concesión de 10 min: si el proceso muere a mitad, se reintentará. Cada correo se redacta **al
   enviarlo**, en una transacción con RLS de su empresa, con los datos de ese momento. Fallo → reintento a
   1, 5, 30 y 120 min; al quinto, `failed`.

| Evento | Cliente | Equipo |
|---|---|---|
| Reserva creada | confirmación o solicitud pendiente | solo si viene de la página pública |
| Pendiente → confirmada | sí | no |
| Reprogramada (panel) | sí | no |
| Cancelada por el negocio | sí, sin enlace ni motivo interno | no |
| Cancelada por el cliente | no (lo ve en pantalla) | sí |
| Recordatorio | `reminder_hours_before` antes, si está activado | no |

"Equipo" = propietario, administradores y el empleado de la cita si tiene cuenta, siempre que la empresa
tenga `notify_team`. El worker corre dentro de la API (`main.rs`), cada 15 s; los tests lo ejecutan a
demanda con `TestApp::deliver`. Los correos de cuenta (recuperar contraseña, invitaciones) siguen
enviándose directamente en segundo plano.

## Página pública

`/b/:slug` es parte de la misma SPA, sin sesión. El backend resuelve la empresa por el slug y abre la misma
transacción con RLS que el panel (`db::begin_tenant_tx`). La creación de reservas es una sola función
(`bookings::service::create_booking`) con dos canales: `Staff` (panel: fuera de rejilla y sin antelación) y
`Public` (cliente: solo horas ofrecidas, con antelación mínima y máxima).
