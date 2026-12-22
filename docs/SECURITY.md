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
y la CSP del despliegue (`script-src 'self'`) impide ejecutar scripts inyectados o de terceros.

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
formulario. Eliminarlo exigiría un registro en dos pasos (primero el correo); queda pendiente.

## Verificación de email y sesiones (F5.2)
- Al registrarse llega un enlace de verificación: 256 bits aleatorios, solo su SHA-256 en
  `email_verification_tokens`, un solo uso, 24 h; reenviar invalida el anterior. Aceptar una invitación o
  restablecer la contraseña también verifican (el enlace llegó a ese buzón).
- Lo que afecta a terceros espera a la verificación: la página pública responde `404` y no se puede invitar
  (`409`). Así nadie publica un negocio ni envía invitaciones en nombre de un email ajeno.
- Verificar, reenviar y cambiar la contraseña comparten la cuota de login por IP.
- Cada sesión guarda solo un resumen del dispositivo ("Chrome en Windows", deducido del `User-Agent`); ni la
  cabecera completa ni la IP. El usuario ve y cierra sus sesiones; la de otro usuario responde `404`.
- Cambiar la contraseña exige la actual y cierra las demás sesiones (la actual sigue abierta).

Tests: `tests/account.rs`.

## Verificación en dos pasos y cambio de email (F5.4)
- **TOTP (RFC 6238):** HMAC-SHA1, 6 dígitos, periodos de 30 s; se acepta ±1 periodo por desajuste de reloj.
  Un código no vale dos veces: se guarda el último periodo aceptado (`users.totp_last_step`) y se actualiza
  con un `UPDATE` condicional, así que dos peticiones simultáneas con el mismo código no pueden ganar ambas.
  La comparación es en tiempo constante. Vectores del RFC en `totp.rs`.
- **Secreto cifrado** con AES-256-GCM (`TOTP_ENCRYPTION_KEY`, obligatoria en producción y redactada en
  `Debug`), con nonce aleatorio y el id del usuario como dato asociado: copiado a otra fila no se descifra.
  Si la clave se pierde o cambia, las 2FA activadas dejan de funcionar (no hay rotación todavía).
- **Códigos de recuperación:** 10, de 50 bits aleatorios, solo su SHA-256, de un solo uso; generar nuevos
  invalida los anteriores.
- **Login en dos pasos:** la contraseña correcta crea un login a medias (`login_challenges`, token hasheado
  en la cookie `HttpOnly` `rp_2fa`) que caduca a los 5 minutos y admite 5 códigos incorrectos (`FOR UPDATE`
  serializa los intentos). La sesión solo se crea tras el código. La cuota por IP de las rutas de auth se
  aplica también al segundo paso.
- Activar o desactivar la 2FA, y generar códigos nuevos, exige la contraseña; desactivar y generar, también
  un código. Activarla cierra las demás sesiones; activar y desactivar avisan por correo.
- Restablecer la contraseña **no** desactiva la 2FA: quien controle el buzón no se salta el segundo paso.
- **Cambio de email:** exige la contraseña; el email no cambia hasta abrir el enlace enviado a la dirección
  nueva (256 bits, SHA-256, un solo uso, 24 h; una petición nueva invalida la anterior). La dirección antigua
  recibe un aviso. Al confirmar: el email queda verificado, se invalidan los enlaces enviados al buzón
  antiguo (recuperación, verificación) y se cierran las demás sesiones. Si otra cuenta tomó el email
  entretanto, `409`.

Tests: `tests/two_factor.rs`, `tests/email_change.rs`, `totp.rs`, `config.rs::production_requires_a_valid_totp_key`.

**Riesgo residual:** sin la app ni los códigos de recuperación no hay forma de recuperar la cuenta desde la
aplicación (queda para soporte). La 2FA es opcional: no se exige a propietarios ni administradores.

## Autorización y multi-tenancy ([ADR 0003](adr/0003-aislamiento-multitenant.md))
- El `tenant_id` sale de la sesión (`TenantCtx`), nunca del cliente. Los DTO rechazan campos desconocidos
  (`deny_unknown_fields`): nadie puede enviar `tenant_id` ni `is_superadmin`.
- El rol se lee de la BD en cada petición: revocar una membresía tiene efecto inmediato.
- Una matriz rol → permiso en `authz.rs` es la única fuente de verdad.
- PostgreSQL RLS: las operaciones de negocio se ejecutan como rol `reservapro_tenant` con `app.tenant_id` fijado.

Tests: `tenants.rs::admin_can_update_but_employee_cannot`, `revoking_membership_takes_effect_immediately`,
`each_owner_only_sees_their_own_tenant`, `row_level_security_blocks_cross_tenant_access`,
`register_rejects_unknown_business_type_and_extra_fields`, `authz.rs::permission_matrix`.

## Equipo e invitaciones
- Invitación con token aleatorio de 256 bits, guardado como SHA-256, válida 7 días, de un solo uso
  (`FOR UPDATE`); una sola pendiente por email. Solo el propietario invita administradores.
- Aceptar con una cuenta existente exige su contraseña (no basta con tener el enlace). Endpoints con el
  límite de autenticación.
- `users` es global y no admite RLS: el rol restringido no tiene acceso a la tabla; los miembros se leen
  con la vista `tenant_members`, filtrada por la empresa de la transacción.
  Test: `team_data_is_isolated_per_tenant`.
- Retirar a un miembro quita su acceso al instante (el rol se lee en cada petición).

## Planes (F6.2, [ADR 0006](adr/0006-planes-sin-pasarela.md))
- Los límites se comprueban en el backend, en la misma transacción que crea el recurso. Ocultar botones en el
  frontend es solo una ayuda. Tests en `tests/billing.rs`.
- El rol `reservapro_tenant` solo puede leer el plan y crearlo al registrarse, nunca cambiarlo. Cambiar el
  plan es una acción del operador desde el servidor (`api billing`), sin endpoint web ni superadministrador
  que atacar. Test: `plans_are_isolated_per_business`.
- `GET /billing` (precio e instrucciones de pago) es solo para propietario y administradores (`BillingRead`).
- La página pública no revela el plan del negocio a sus clientes.

## Indicadores
Los indicadores incluyen ingresos: permiso `ReportsRead`, solo propietario y administradores.
Test: `summary_permissions_validation_and_isolation`.

La analítica (F8) exige además el plan Pro en el backend (`billing::service::ensure_analytics`, 402); ocultar las
secciones en Free es solo comodidad. La exportación CSV incluye el contacto de los clientes, así que tiene el mismo
permiso que el resto, se sirve con `Cache-Control: no-store` y protege cada celda contra la inyección de fórmulas
(un apóstrofo delante de `=`, `+`, `-`, `@`, tabulador o retorno de carro). Su contenido no pasa por los logs.
Tests: `occupancy_permissions_validation_and_isolation`, `occupancy_is_pro_only` y
`bookings_csv_is_a_safe_spreadsheet`.

## Integridad de las reservas
- Sin reservas dobles ni con peticiones simultáneas: restricción `EXCLUDE` en PostgreSQL.
  Tests: `concurrent_requests_for_the_same_slot_produce_one_booking`,
  `database_constraint_rejects_concurrent_overlaps`.
- Cambios de estado y reprogramaciones bloquean la fila (`SELECT … FOR UPDATE`).
- Bajo contención, PostgreSQL puede abortar una de las inserciones competidoras con un interbloqueo
  (`40P01`); se responde igualmente `409`.
- Un empleado solo accede a las reservas de su propia ficha (las ajenas responden 404) y solo modifica su
  propio horario y bloqueos. Test: `employees_manage_only_their_own_agenda`.
- En canchas (`sports_court`) el rol empleado es **recepción**: gestiona todas las reservas y los horarios y
  bloqueos de las canchas, pero no el catálogo, el equipo, los indicadores ni el plan. Las cuentas nunca se
  vinculan a una cancha (la API lo rechaza y la sesión lo ignora). Tests en `tests/courts.rs`.
- Reservas fijas: mismo alcance que las reservas (un empleado de barbería o peluquería, solo en su agenda;
  la de otro → 403 al crear y 404 al cancelar). Cada fecha pasa por la misma validación y la misma
  restricción anti-solape que una reserva suelta.

## Página pública
- Endpoints separados del panel con un contrato mínimo (sin datos de contacto de empleados ni de otros
  clientes). Test: `profile_exposes_only_public_data`.
- Enlace "gestionar mi reserva" con token aleatorio de 256 bits; solo se guarda el SHA-256; token incorrecto
  = 404. Los logs registran solo la ruta, no la query. Test: `manage_link_shows_and_cancels_the_booking`.
- Un visitante no puede añadir reservas a la ficha de otro cliente conociendo solo su email: hace falta que
  coincidan email y teléfono. Test: `customer_matching_requires_email_and_phone`.
- Los DTO rechazan campos extra (un cliente no puede fijar `status`). CSRF también en las mutaciones públicas.
- **Riesgo residual:** sin verificación de teléfono o email, alguien puede reservar con datos falsos. Lo
  mitigan el límite por IP y la cancelación desde el panel; se evaluará captcha o verificación si aparece abuso.

## Abuso
- Rate limiting por IP (`rate_limit.rs`), con contadores separados por grupo de rutas:
  autenticación 10 seguidas y ≈10/min; reservas públicas 5 y ≈5/min; lectura pública 60 y ≈2/s.
  Devuelve 429 con `Retry-After`. Tests: `login_is_rate_limited_per_ip`, `public_booking_is_rate_limited`.
- `X-Forwarded-For` solo se tiene en cuenta con `TRUST_PROXY_HEADERS=true` (detrás de un proxy propio, que
  añade la IP real al final). Sin esa opción se usa la IP de la conexión: la cabecera es falsificable.
- El contador vive en memoria del proceso; con varias réplicas, cada una cuenta por separado. Si se
  escala horizontalmente, se moverá a Redis.

## Datos y logs
- Errores internos sin detalles para el cliente (`error.rs::internal_errors_do_not_leak_details`).
- Logs con método, ruta, request-id e IDs internos; nunca cabeceras, cookies, cuerpos, tokens ni contraseñas.
  `Config` redacta `DATABASE_URL` y `SMTP_PASSWORD` en `Debug` (tests en `config.rs`).
- Consultas SQL siempre parametrizadas.
- Enlaces de gestión de reservas: 32 bytes aleatorios por correo, solo su SHA-256 en `booking_links`; un token
  de una empresa no abre reservas de otra (test de aislamiento).
- Los correos al cliente no incluyen el motivo de cancelación que escribe el negocio (puede ser interno).
- Los enlaces con token (recuperar contraseña, invitación, gestionar reserva) no se filtran por `Referer`:
  `index.html` declara `referrer=same-origin`, y el log de peticiones registra la ruta sin la query.
- Auditoría de dependencias en CI (`cargo audit`, `pnpm audit`).

## Despliegue ([ADR 0005](adr/0005-despliegue.md), [DEPLOYMENT](DEPLOYMENT.md))
- **Cabeceras** en Caddy (`deploy/caddy/`) y en Vercel (`frontend/vercel.json`), las mismas en los dos:
  - CSP: `default-src 'self'; script-src 'self'` (no hay scripts inline: el del tema es `public/theme-init.js`),
    `img-src 'self' data:` (QR de la 2FA), `connect-src` solo hacia la API, `object-src 'none'`,
    `base-uri 'self'`, `form-action 'self'`, `frame-ancestors 'none'`.
  - HSTS (1 año, subdominios), `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`,
    `Referrer-Policy: same-origin`, `Cross-Origin-Opener-Policy`, `Permissions-Policy` restrictiva; sin `Server`.
  - **Riesgo residual:** `style-src` admite `'unsafe-inline'` porque Radix y sonner insertan `<style>`. Los
    estilos inyectados no ejecutan código, pero permiten alterar la apariencia si hubiera una inyección HTML.
- **HTTPS** siempre (Caddy redirige HTTP y renueva los certificados). Cookies `Secure` obligatorias.
- **IP del cliente:** Caddy sustituye `X-Forwarded-For` por la IP real; la API toma la última de la lista
  (`TRUST_PROXY_HEADERS=true`), así que un cliente no puede falsificarla para saltarse el límite por IP.
- **Contenedores:** sistema de archivos de solo lectura, `cap_drop: ALL` (solo las capacidades que cada uno
  necesita), `no-new-privileges`, la API como usuario sin privilegios y sin `curl` en la imagen: el
  healthcheck es el propio binario (`api healthcheck`).
- **Red:** PostgreSQL no publica puertos y está en una red `internal` sin salida a Internet; solo Caddy
  expone 80/443. `/health/ready` no es pública.
- **Secretos** en `deploy/.env` (fuera de git, `chmod 600`); Compose exige los obligatorios al arrancar.
- **Copias** diarias con `pg_dump`; la CI comprueba en cada push que la última se restaura
  (`deploy/backup-check.sh`). Copiarlas fuera del servidor es responsabilidad de quien opera.

Tests: job `deploy-smoke` de la CI (`deploy/smoke-test.sh`: HTTPS, CSP, HSTS, nosniff, sin `Server`, caché,
`/health/ready` oculta) y `healthcheck.rs`.

## Planificado
- Rotación de `TOTP_ENCRYPTION_KEY` y, si se pide, 2FA obligatoria por rol o por empresa.

## Reportar vulnerabilidades
Por definir antes del lanzamiento (dirección de contacto privada).
