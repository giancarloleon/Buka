# API

La fuente de verdad es el documento OpenAPI que genera el código (utoipa): `GET /api/openapi.json`.
Este archivo resume las convenciones.

## Convenciones
- Prefijo de negocio: `/api/v1/...`. Salud: `/health/*`.
- JSON en `snake_case`. Fechas en ISO 8601 con zona (`2026-12-20T15:00:00Z`).
- Autenticación por cookie httpOnly; las mutaciones exigen la cabecera `X-CSRF-Token` (Fase 3.1).
- Cada respuesta lleva `x-request-id`; inclúyelo al reportar un error.

## Formato de error

```json
{
  "error": {
    "code": "validation_error",
    "message": "Los datos enviados no son válidos",
    "fields": [{ "field": "email", "message": "formato inválido" }]
  }
}
```

| HTTP | `code` |
|---|---|
| 400 | `bad_request` |
| 401 | `unauthorized` |
| 403 | `forbidden` |
| 404 | `not_found` |
| 408 | timeout de la petición |
| 409 | `conflict` (p. ej. horario ya reservado) |
| 422 | `validation_error` |
| 500 | `internal_error` (sin detalles; ver logs con el request-id) |
| 503 | `service_unavailable` |

## Endpoints disponibles

| Método | Ruta | Descripción |
|---|---|---|
| GET | `/health/live` | El proceso responde |
| GET | `/health/ready` | La base de datos responde (503 si no) |
| GET | `/api/openapi.json` | Documento OpenAPI 3.1 |
