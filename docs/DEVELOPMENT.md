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

## Tests y calidad

| Qué | Comando |
|---|---|
| Tests backend (unitarios + integración) | `cd backend && cargo test` (necesita Postgres y `DATABASE_URL`) |
| Solo unitarios backend | `cargo test --lib` |
| Lint / formato backend | `cargo clippy --all-targets -- -D warnings` · `cargo fmt --all` |
| Tests frontend | `cd frontend && pnpm test` |
| Lint / tipos / build frontend | `pnpm lint` · `pnpm typecheck` · `pnpm build` |

El usuario de Postgres del Compose puede crear bases de datos, algo que necesita `#[sqlx::test]`.

## Migraciones
```bash
sqlx migrate add -r crear_tenants --source backend/migrations
```
Las migraciones se embeben en el binario (`sqlx::migrate!`) y se aplican al arrancar. Una migración ya
fusionada no se edita: los cambios se hacen con una migración nueva.

## Flujo de trabajo
Rama → commits pequeños (Conventional Commits) → PR → CI en verde → merge.
