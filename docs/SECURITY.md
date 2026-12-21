# Seguridad

Controles **implementados** (con los tests que los respaldan) y **planificados**. Un control planificado no
protege nada hasta que esté implementado y probado. Esto no es una auditoría: es el estado declarado del sistema.

## Autenticación y sesiones ([ADR 0004](adr/0004-sesiones-opacas.md))

| Control | Tests (`backend/crates/api/tests/`) |
|---|---|
| Contraseñas con Argon2id (sal aleatoria, parámetros OWASP), máximo 128 caracteres | `auth.rs::password_is_stored_as_argon2id_hash`, `password.rs` |
| Login con la misma respuesta y un coste similar exista o no el email (hash ficticio) | `login_failures_do_not_reveal_whether_email_exists` |
| Sesión opaca en cookie `HttpOnly; SameSite=Lax; Secure`; solo se guarda el SHA-256 | `session_cookie_is_http_only_and_lax`, `session.rs` |
| Sesión nueva en cada login (sin fijación de sesión) | `each_login_creates_a_new_session` |
| Logout revoca en el servidor; una cookie copiada deja de servir | `logout_revokes_the_session_server_side` |
| Caducidad por inactividad (7 d) y absoluta (30 d) | `idle_and_absolute_expiry_are_enforced` |
| Cookie falsificada rechazada | `forged_session_cookie_is_rejected` |
| `COOKIE_SECURE=true` y SMTP cifrado obligatorios en producción | `config.rs::production_requires_secure_cookies_and_smtp_tls` |

**Riesgo residual:** un XSS no puede leer la cookie de sesión, pero sí hacer peticiones mientras la página
está abierta. La mitigación es no tener XSS: React escapa por defecto, no se usa `dangerouslySetInnerHTML`
y queda pendiente una CSP estricta en el despliegue.

## CSRF
Double-submit: cookie `rp_csrf` (legible por JS) + cabecera `X-CSRF-Token` en toda mutación de `/api/v1`,
comparadas en tiempo constante. Se suma a `SameSite=Lax`.
Tests: `mutations_without_csrf_token_are_rejected`, `csrf_header_must_match_cookie`.

## Recuperación de contraseña
- Token aleatorio de 256 bits, guardado hasheado, de un solo uso (`FOR UPDATE`), válido 30 minutos; un enlace
  nuevo invalida el anterior.
- La respuesta es idéntica exista o no el email, y el correo se envía en segundo plano.
- Al restablecer la contraseña se revocan todas las sesiones.

Tests: `password_reset_full_flow`, `forgot_password_for_unknown_email_looks_identical`,
`expired_or_superseded_reset_tokens_are_rejected`, `reset_tokens_are_stored_hashed`.

**Riesgo residual:** el registro sí revela que un email existe (409), para poder mostrar el error en el
formulario. Eliminarlo requiere verificación por correo; queda pendiente.

## Autorización y multi-tenancy ([ADR 0003](adr/0003-aislamiento-multitenant.md))
- El `tenant_id` sale de la sesión (`TenantCtx`), nunca del cliente. Los DTO rechazan campos desconocidos
  (`deny_unknown_fields`): nadie puede enviar `tenant_id` ni `is_superadmin`.
- El rol se lee de la BD en cada petición: revocar una membresía tiene efecto inmediato.
- Una matriz rol → permiso en `authz.rs` es la única fuente de verdad.
- PostgreSQL RLS: las operaciones de negocio se ejecutan como rol `reservapro_tenant` con `app.tenant_id` fijado.

Tests: `tenants.rs::admin_can_update_but_employee_cannot`, `revoking_membership_takes_effect_immediately`,
`each_owner_only_sees_their_own_tenant`, `row_level_security_blocks_cross_tenant_access`,
`register_rejects_unknown_business_type_and_extra_fields`, `authz.rs::permission_matrix`.

## Integridad de las reservas
- Sin reservas dobles ni con peticiones simultáneas: restricción `EXCLUDE` en PostgreSQL.
  Tests: `concurrent_requests_for_the_same_slot_produce_one_booking`,
  `database_constraint_rejects_concurrent_overlaps`.
- Cambios de estado y reprogramaciones bloquean la fila (`SELECT … FOR UPDATE`).
- **Limitación conocida:** todos los roles pueden gestionar todas las reservas de su empresa. Restringir a
  un empleado a las suyas requiere enlazar empleado ↔ cuenta (pendiente, con invitaciones).

## Abuso
- Rate limiting por IP en registro, login y recuperación de contraseña: ráfaga de 10, una petición más cada 6 s.
  Devuelve 429 con `Retry-After`. Test: `login_is_rate_limited_per_ip`.
- `X-Forwarded-For` solo se tiene en cuenta con `TRUST_PROXY_HEADERS=true` (detrás de un proxy propio, que
  añade la IP real al final). Sin esa opción se usa la IP de la conexión: la cabecera es falsificable.
- El contador vive en memoria del proceso; con varias réplicas, cada una cuenta por separado. Si se
  escala horizontalmente, se moverá a Redis.

## Datos y logs
- Errores internos sin detalles para el cliente (`error.rs::internal_errors_do_not_leak_details`).
- Logs con método, ruta, request-id e IDs internos; nunca cabeceras, cookies, cuerpos, tokens ni contraseñas.
  `Config` redacta `DATABASE_URL` y `SMTP_PASSWORD` en `Debug` (tests en `config.rs`).
- Consultas SQL siempre parametrizadas.
- Auditoría de dependencias en CI (`cargo audit`, `pnpm audit`).

## Planificado
- Content-Security-Policy y cabeceras de seguridad en el reverse proxy.
- Verificación de email en el registro.
- Gestión de sesiones activas (ver y cerrar sesiones abiertas).
- Rate limiting de la página pública de reservas (F3.5).

## Reportar vulnerabilidades
Por definir antes del lanzamiento (dirección de contacto privada).
