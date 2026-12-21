# CLAUDE.md

Guía para agentes que trabajan en este repositorio.

## Proyecto
ReservaPro: SaaS multi-tenant de reservas. Monolito modular Rust (Axum + SQLx + PostgreSQL)
y una SPA React + TypeScript estricto. Fase actual: ver `docs/ROADMAP.md`.

## Comandos
- Infra: `docker compose up -d` (Postgres en 5432, Mailpit en 8025).
- Backend (`backend/`): `cargo run`, `cargo test` (los tests de integración necesitan `DATABASE_URL` y Postgres),
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all`.
- Migración nueva: `sqlx migrate add -r <nombre> --source backend/migrations` y después `cargo test`.
- Frontend (`frontend/`): `pnpm dev`, `pnpm test`, `pnpm lint`, `pnpm build` (incluye `tsc`).

## Reglas no negociables
- **Tenant:** el `tenant_id` sale siempre del contexto autenticado (`TenantCtx`), nunca del body ni de la query.
  Toda consulta de negocio filtra por `tenant_id`. RLS es una segunda capa, no la única.
- **Autorización** en el backend, en cada handler; ocultar botones en el frontend no protege nada.
- **Errores:** los handlers devuelven `AppResult<T>`; nunca exponer detalles internos al cliente.
- **Logs:** nunca registrar contraseñas, tokens, cookies ni `DATABASE_URL`.
- **SQL:** solo consultas parametrizadas de SQLx; nada de `format!` con SQL.
- **Sesión:** cookies httpOnly; nada de tokens en `localStorage`.
- No sustituir tecnologías del stack. Cada dependencia nueva se justifica en el PR o commit.
- Cada funcionalidad incluye tests; la lógica crítica (reservas, permisos, aislamiento) incluye tests de integración.

## Convenciones
- Backend: un módulo por dominio en `crates/api/src/modules/<dominio>/` con `handlers`, `dto`, `domain`, `service`, `repo`
  (solo las capas necesarias). Las rutas se montan en `app.rs`, y cada endpoint se documenta con `#[utoipa::path]`.
- Frontend: `src/features/<feature>/` (api, componentes, hooks, esquemas Zod); `src/shared/` para lo transversal;
  el acceso HTTP pasa siempre por `shared/api/client.ts`.
- Idioma: código e identificadores en inglés; documentación y mensajes de usuario en español.
- Commits pequeños con Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `test:`).
- Mantener README, CHANGELOG y este archivo al día.
