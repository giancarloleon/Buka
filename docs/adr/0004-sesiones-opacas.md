# ADR 0004 — Sesiones opacas en base de datos (reemplaza al ADR 0002)

- Estado: aceptado (2026-12-21)

## Contexto
El ADR 0002 proponía un access JWT corto más un refresh token rotatorio. Al implementar la autorización
apareció un requisito que cambia el balance: **revocar una membresía o un rol debe tener efecto inmediato**.
Para cumplirlo, cada petición tiene que leer la membresía en la base de datos. Con esa consulta ya en cada
petición, el JWT deja de ahorrar trabajo y solo añade complejidad: rotación de refresh tokens, detección de
reutilización, carreras entre pestañas y revocación diferida hasta 15 minutos.

## Opciones
- **JWT + refresh (ADR 0002):** sin estado en el servidor para el access token, pero hace falta la consulta de
  membresía igualmente; dos cookies, rotación y un caso límite con varias pestañas.
- **Sesión opaca:** un token aleatorio en una cookie; en la BD solo su hash. La misma consulta que valida la
  sesión obtiene el rol (un JOIN por índice). Logout y revocación instantáneos.

## Decisión
Sesión opaca:
- Cookie `rp_session` con 32 bytes aleatorios (base64url), `HttpOnly; SameSite=Lax; Path=/` y `Secure` en producción.
- Tabla `sessions` con el **SHA-256** del token: una filtración de la tabla no permite suplantar a nadie.
- Caducidad por inactividad de 7 días (deslizante; se persiste como mucho cada 5 min) y absoluta de 30 días.
- Sesión nueva en cada login (evita la fijación de sesión). Cambiar la contraseña revoca todas las sesiones.
- CSRF: double-submit (`rp_csrf` + cabecera `X-CSRF-Token`) en todas las mutaciones de `/api/v1`.

## Consecuencias
- Una consulta indexada por petición autenticada (ya era necesaria por la membresía).
- No se usa la dependencia `jsonwebtoken`. Si en el futuro hace falta autenticar servicios externos
  (webhooks, API pública), se evaluará un mecanismo específico.
