# ADR 0002 — Sesiones con cookies httpOnly

- Estado: **reemplazado** por el [ADR 0004](0004-sesiones-opacas.md) (2026-12-21).

## Contexto
La SPA necesita autenticación. Guardar tokens en `localStorage` los expone a cualquier XSS.

## Opciones
- **JWT en localStorage + cabecera Authorization:** simple y sin CSRF, pero un XSS roba la sesión.
- **Sesión opaca en BD + cookie:** revocación inmediata, pero una consulta a la BD por petición.
- **Access JWT corto + refresh opaco rotatorio, ambos en cookies httpOnly:** sin consulta a la BD en la mayoría
  de peticiones, revocación efectiva en ≤15 min y detección de reutilización del refresh.

## Decisión
La tercera opción. Cookies `HttpOnly; Secure; SameSite=Lax`, más un token CSRF double-submit en las mutaciones.
SPA y API bajo el mismo dominio (proxy de Vite en desarrollo, reverse proxy en producción).

## Consecuencias
- El JS no puede leer los tokens: un XSS no permite exfiltrarlos (aunque sí actuar mientras la página está abierta).
- Hace falta protección CSRF y servir la SPA y la API bajo el mismo sitio.
- La revocación de un access token no es inmediata (como máximo 15 min); para cambios de rol críticos, el
  backend vuelve a comprobar la membresía en la BD.
