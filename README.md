# ReservaPro

Plataforma SaaS multiempresa para gestionar reservas y operaciones comerciales.
Primer mercado: barberías y peluquerías. La arquitectura admite añadir canchas
deportivas, restaurantes y otros negocios basados en citas.

> Estado: panel completo (indicadores, calendario, agenda, clientes, catálogo, horarios, equipo con
> invitaciones), página pública de reservas (el cliente puede cambiar o cancelar su cita con su enlace),
> avisos por email, seguridad de la cuenta (verificación y cambio de email, sesiones, verificación en dos
> pasos), landing y modo oscuro, despliegue con Docker Compose + Caddy (frontend listo para Vercel) y
> planes Free/Pro con prueba de 14 días (activación manual) y canchas deportivas (tarifas por franja, varias
> horas por reserva y reservas fijas). Analítica en Pro: ocupación por recurso y por día y hora, clientes que repiten, canal de las reservas,
> comparación con el periodo anterior y exportación a CSV. Pagos de
> las reservas en el local. Ver [ROADMAP](docs/ROADMAP.md).

## Stack

- **Backend:** Rust · Axum · Tokio · SQLx · PostgreSQL 18 · tracing · utoipa (OpenAPI)
- **Frontend:** React 19 · TypeScript estricto · Vite · Tailwind CSS v4 · shadcn/ui (Radix) · React Router · TanStack Query · React Hook Form · Zod
- **Infra:** Docker Compose · GitHub Actions

## Inicio rápido

Requisitos: Rust estable, Node 24+, pnpm, Docker Desktop (con WSL 2 en Windows).

```bash
cp .env.example .env
docker compose up -d                 # PostgreSQL + Mailpit
cd backend && cargo run              # API en http://127.0.0.1:8080 (aplica migraciones)
cd frontend && pnpm install && pnpm dev   # SPA en http://localhost:5173
# Correos de desarrollo (recuperación de contraseña): http://localhost:8025
```

Guía completa en [DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Estructura

```
backend/    API Rust (workspace Cargo): crates/api, migrations/
frontend/   SPA React organizada por features
deploy/     Producción: compose.prod.yml, Caddy, copias de seguridad y pruebas del despliegue
docs/       Arquitectura, base de datos, API, seguridad, despliegue, ADRs
```

## Documentación

[ARCHITECTURE](docs/ARCHITECTURE.md) · [DATABASE](docs/DATABASE.md) · [API](docs/API.md) ·
[SECURITY](docs/SECURITY.md) · [DEVELOPMENT](docs/DEVELOPMENT.md) · [DEPLOYMENT](docs/DEPLOYMENT.md) · [ROADMAP](docs/ROADMAP.md) ·
[CHANGELOG](CHANGELOG.md) · [ADRs](docs/adr/)
