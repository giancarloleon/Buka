# CLAUDE.md

Guía para agentes que trabajan en este repositorio.

## Proyecto
ReservaPro: SaaS multi-tenant de reservas. Monolito modular Rust (Axum + SQLx + PostgreSQL)
y una SPA React + TypeScript estricto. Fase actual: ver `docs/ROADMAP.md`.

## Comandos
- Infra: `docker compose up -d` (Postgres en 5432, Mailpit en 8025).
- Backend (`backend/`): `cargo run`, `cargo test` (los tests de integración necesitan `DATABASE_URL` y Postgres),
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all`.
- Hook de formato: `git config core.hooksPath .githooks` (una vez por clon). Ejecutar `cargo fmt` y
  `pnpm format` antes de cada commit.
- Migración nueva: `sqlx migrate add -r <nombre> --source backend/migrations` y después `cargo test`.
- Frontend (`frontend/`): `pnpm dev`, `pnpm test`, `pnpm lint`, `pnpm format`, `pnpm build` (incluye `tsc`).
- Despliegue (`deploy/`, ver `docs/DEPLOYMENT.md`): `docker compose -f compose.prod.yml up -d --build`,
  `./smoke-test.sh`, `./backup-check.sh`. Una variable nueva de producción va en `compose.prod.yml` y en
  `.env.prod.example`; una cabecera de seguridad, en los dos `Caddyfile` y en `frontend/vercel.json`.
- Planes (sin pasarela): `api billing status|activate|downgrade --tenant <slug>` (ver `billing/cli.rs`).

## Reglas no negociables
- **Tenant:** el `tenant_id` sale siempre del contexto autenticado (`TenantCtx`), nunca del body ni de la query.
  Toda consulta de negocio filtra por `tenant_id` y se ejecuta en `ctx.begin(&state.db)` (transacción con RLS).
  Cada tabla de negocio nueva lleva política RLS + `GRANT` a `reservapro_tenant` en su migración.
- **Permisos:** cada handler de negocio llama a `ctx.require(Permission::…)`; los permisos nuevos se añaden a la
  matriz de `authz.rs`, con su test.
- **API pública** (`modules/public`): contrato mínimo, sin datos de contacto internos; la empresa sale del slug y
  todo corre en `db::begin_tenant_tx`. Cuotas de `rate_limit.rs` propias.
- **DTOs de entrada:** `#[serde(deny_unknown_fields)]` + `validator`, extraídos con `ValidatedJson<T>`.
- **Planes:** un límite nuevo va en `billing::domain::Plan::limits` y se comprueba con una función de
  `billing::service` en la transacción que crea el recurso (402 `plan_limit`; en la API pública, 409 sin
  mencionar el plan). El rol `reservapro_tenant` nunca cambia `subscriptions`.
- **Autorización** en el backend, en cada handler; ocultar botones en el frontend no protege nada.
- **Errores:** los handlers devuelven `AppResult<T>`; nunca exponer detalles internos al cliente.
- **Logs:** nunca registrar contraseñas, tokens, cookies ni `DATABASE_URL`.
- **SQL:** solo consultas parametrizadas de SQLx. `format!` + `sqlx::AssertSqlSafe` solo para unir fragmentos
  SQL constantes del propio código (p. ej. un `SELECT` compartido), nunca con valores.
- **Referencias entre tablas de negocio:** FK compuesta `(tenant_id, id)`; los ids recibidos en el cuerpo se
  verifican con `ensure_owned` (422 si no son de la empresa). Ids de ruta con `IdPath` (404 si no existen).
- **Sesión:** cookie httpOnly opaca (ADR 0004); nada de tokens en `localStorage`. Las mutaciones llevan CSRF
  (el cliente HTTP del frontend lo gestiona solo).
- No sustituir tecnologías del stack. Cada dependencia nueva se justifica en el PR o commit.
- Cada funcionalidad incluye tests; la lógica crítica (reservas, permisos, aislamiento) incluye tests de integración.
  Todo endpoint de negocio tiene un test de acceso cruzado entre empresas y otro de permisos por rol.

## Convenciones
- Backend: un módulo por dominio en `crates/api/src/modules/<dominio>/` con `handlers`, `dto`, `domain`, `service`, `repo`
  (solo las capas necesarias). Las rutas se montan en `app.rs`, y cada endpoint se documenta con `#[utoipa::path]`.
- Frontend: `src/features/<feature>/` (api, componentes, hooks, esquemas Zod); `src/shared/` para lo transversal;
  el acceso HTTP pasa siempre por `shared/api/client.ts`. Las pantallas de una feature viven en `features/<f>/pages/`.
- Frontend UI: componentes de `components/ui` (shadcn) y colores semánticos de `index.css`; nada de colores sueltos.
- Idioma: código e identificadores en inglés; documentación y mensajes de usuario en español.
- Commits pequeños con Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `test:`).
- Mantener README, CHANGELOG y este archivo al día.
