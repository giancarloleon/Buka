# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/); versionado [SemVer](https://semver.org/lang/es/).

## [Unreleased]

### Added
- Fundación del backend: workspace Cargo, configuración por entorno con validación, `AppError` centralizado,
  logs con `tracing` (pretty/JSON), request-id, CORS con credenciales, timeout y apagado ordenado.
- Endpoints `/health/live`, `/health/ready` y `/api/openapi.json`.
- Migración inicial: extensiones `citext` y `btree_gist`, y función `set_updated_at()`.
- Fundación del frontend: Vite + React 19 + TS estricto, Tailwind v4, React Router, TanStack Query,
  cliente HTTP tipado con Zod y tests con Vitest.
- Docker Compose (PostgreSQL 18, Mailpit, API opcional), Dockerfile multi-etapa y CI con GitHub Actions.
- Documentación inicial y ADRs 0001–0003.
