# Seguridad

Este documento describe los controles **implementados** y los **planificados**. Un control planificado no
protege nada hasta que esté implementado y tenga tests.

## Implementado (Fase 2)
- Configuración validada al arrancar; `Debug` de `Config` redacta `DATABASE_URL` (tiene test).
- Errores internos sin detalles para el cliente (tiene test); el detalle va a los logs.
- Logs de petición con método, ruta y request-id; no se registran cabeceras, cookies ni cuerpos.
- CORS con lista explícita de orígenes y credenciales; `*` está prohibido en producción (tiene test).
- Timeout por petición; el contenedor se ejecuta como usuario sin privilegios.
- Consultas parametrizadas de SQLx.
- Auditoría de dependencias en CI (`cargo audit`, `pnpm audit`).

## Planificado

### Sesiones ([ADR 0002](adr/0002-sesiones-cookies.md)) — Fase 3.1
- Contraseñas con Argon2id.
- Access JWT corto (15 min) y refresh token opaco rotatorio, ambos en cookies `HttpOnly; Secure; SameSite=Lax`.
  El refresh se guarda **hasheado** en la BD, se revoca al cerrar sesión y se detecta su reutilización.
- CSRF: double-submit token en la cabecera `X-CSRF-Token` para métodos mutables.
- Recuperación de contraseña con un token aleatorio de un solo uso, hasheado y con expiración corta, y con una
  respuesta idéntica exista o no el email.

### Multi-tenancy ([ADR 0003](adr/0003-aislamiento-multitenant.md))
- `tenant_id` derivado del token; nunca se acepta del cliente.
- Comprobación de membresía y permiso en cada handler.
- RLS en PostgreSQL como defensa en profundidad.
- Suite de tests en la que un usuario del tenant A intenta leer o modificar recursos del tenant B en cada endpoint.

### Abuso
- Rate limiting en login, registro, recuperación y reserva pública.

## Reportar vulnerabilidades
Por definir antes del lanzamiento (dirección de contacto privada).
