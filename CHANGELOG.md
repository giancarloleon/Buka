# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/); versionado [SemVer](https://semver.org/lang/es/).

## [Unreleased]

### Added — F3.1 Autenticación y empresas
- Registro de negocio (usuario Owner + empresa + membresía en una transacción), login, logout y `/auth/me`.
- Sesiones opacas en BD con cookie httpOnly, caducidad por inactividad y absoluta, revocación inmediata (ADR 0004).
- Protección CSRF double-submit en todas las mutaciones de `/api/v1`.
- Contraseñas con Argon2id; login resistente a la enumeración de emails.
- Recuperación de contraseña por email (tokens hasheados de un solo uso, 30 min) con Mailpit en local.
- Rate limiting por IP en registro, login y recuperación.
- Roles (owner, admin, employee), matriz de permisos y extractor `TenantCtx`; RLS en PostgreSQL como segunda capa.
- `GET/PATCH /api/v1/tenant` (perfil de la empresa; editar requiere owner o admin).
- Frontend: shadcn/ui y tokens de diseño; pantallas de login, registro, recuperación y nueva contraseña;
  rutas protegidas; panel con cabecera e inicio; configuración del negocio según el rol.
- 60 tests de backend (incluido el aislamiento entre empresas y RLS) y 31 de frontend.

### Changed
- ADR 0002 (JWT + refresh) reemplazado por el ADR 0004 (sesiones opacas).

### Added — Fase 2 Fundación
- Fundación del backend: workspace Cargo, configuración por entorno con validación, `AppError` centralizado,
  logs con `tracing` (pretty/JSON), request-id, CORS con credenciales, timeout y apagado ordenado.
- Endpoints `/health/live`, `/health/ready` y `/api/openapi.json`.
- Migración inicial: extensiones `citext` y `btree_gist`, y función `set_updated_at()`.
- Fundación del frontend: Vite + React 19 + TS estricto, Tailwind v4, React Router, TanStack Query,
  cliente HTTP tipado con Zod y tests con Vitest.
- Docker Compose (PostgreSQL 18, Mailpit, API opcional), Dockerfile multi-etapa y CI con GitHub Actions.
- Documentación inicial y ADRs 0001–0003.
