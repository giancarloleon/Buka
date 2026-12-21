# Desarrollo

## Requisitos
- Rust estable (más `rustfmt` y `clippy`).
- Node 24+ y pnpm 12 (`corepack enable` o una instalación global).
- Docker Desktop. **En Windows necesita WSL 2**: `wsl --install` en una terminal de administrador y reiniciar.
- `sqlx-cli` (opcional, para crear migraciones): `cargo install sqlx-cli --no-default-features --features postgres,rustls`.

## Puesta en marcha

```bash
cp .env.example .env          # en la raíz
docker compose up -d          # PostgreSQL :5432 y Mailpit :8025
```

Backend:
```bash
cd backend
cargo run                     # aplica migraciones y escucha en :8080
curl http://127.0.0.1:8080/health/ready
```

Frontend:
```bash
cd frontend
pnpm install
pnpm dev                      # http://localhost:5173 (proxy de /api y /health a :8080)
```

API en contenedor (opcional): `docker compose --profile app up -d --build`.

Correo en local: los emails (p. ej. recuperación de contraseña) llegan a Mailpit, http://localhost:8025.
Al registrarte, confirma el email con el enlace que llega allí: hasta entonces la página pública del negocio
no se publica.

Pruebas E2E (`frontend/`, con la API, el frontend y Mailpit en marcha): `pnpm e2e`. La preparación registra
un negocio y lo verifica leyendo el correo en Mailpit (`MAILPIT_URL`, por defecto `http://localhost:8025`).

Probar la API a mano con curl (a través del proxy de Vite, como el navegador):
```bash
T=$(curl -s -c jar -b jar localhost:5173/api/v1/auth/csrf | jq -r .csrf_token)
curl -s -c jar -b jar -H "X-CSRF-Token: $T" -H 'Content-Type: application/json' \
  -d '{"email":"ana@example.com","password":"una-clave-segura"}' localhost:5173/api/v1/auth/login
curl -s -b jar localhost:5173/api/v1/auth/me
```

## Tests y calidad

| Qué | Comando |
|---|---|
| Tests backend (unitarios + integración) | `cd backend && cargo test` (necesita Postgres y `DATABASE_URL`) |
| Solo unitarios backend | `cargo test --lib` |
| Lint / formato backend | `cargo clippy --all-targets -- -D warnings` · `cargo fmt --all` |
| Tests frontend | `cd frontend && pnpm test` |
| Lint / tipos / build frontend | `pnpm lint` · `pnpm typecheck` · `pnpm build` |
| Formato frontend | `pnpm format` (CI ejecuta `pnpm format:check`) |

El usuario de Postgres del Compose puede crear bases de datos, algo que necesita `#[sqlx::test]`.
Los tests de integración usan `tests/common/mod.rs`: `TestApp` (app completa con mailer en memoria) y `Client`
(guarda cookies y envía el token CSRF como un navegador). En el frontend, `src/test/utils.tsx` ofrece
`mockApi` y `renderApp` para probar pantallas completas con rutas reales.

## Migraciones
```bash
sqlx migrate add -r crear_tenants --source backend/migrations
```
Las migraciones se embeben en el binario (`sqlx::migrate!`) y se aplican al arrancar. Una migración ya
fusionada no se edita: los cambios se hacen con una migración nueva.

## Hook de pre-commit
Comprueba el formato (Rust y frontend) antes de cada commit, igual que el CI. Actívalo una vez por clon:
```bash
git config core.hooksPath .githooks
```

## Página pública en local
Con la API y Vite en marcha, la página de un negocio está en `http://localhost:5173/b/<slug>` (el enlace
aparece en Configuración). Los correos de confirmación llegan a Mailpit.

## Flujo de trabajo
Rama → commits pequeños (Conventional Commits) → PR → CI en verde → merge.
