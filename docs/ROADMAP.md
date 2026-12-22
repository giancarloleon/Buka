# Roadmap

- [x] **Fase 1 — Inspección y planificación**
- [x] **Fase 2 — Fundación**: repo, backend, frontend, Compose, migraciones, errores, logs, CI y documentación.
- [x] **F3.1** Auth: registro, login, logout, sesiones, recuperación de contraseña, tenants, memberships, RBAC, RLS y rate limiting.
- [x] **F3.2** Sucursales, horarios comerciales, servicios, empleados y asignación de servicios.
  La interfaz muestra una sola sucursal (el modelo admite varias).
- [x] **F3.3** Horarios de empleado, descansos, bloqueos manuales y motor de disponibilidad (zonas horarias, DST, anticipación).
- [x] **F3.4** Reservas: crear, reprogramar, cancelar, estados, concurrencia (EXCLUDE) e historial; clientes.
- [x] **F3.5** Página pública `/b/:slug` y reserva sin cuenta, con enlace para ver o cancelar.
  Pendiente: verificación de teléfono/email si aparece abuso (reprogramar desde el enlace: F5.3).
- [x] **F3.6** Panel: citas de hoy, indicadores por periodo, gráfica de reservas por día, rankings y
  calendario semanal por empleado.
- [x] **Cuentas de equipo:** invitaciones por email, empleados vinculados a su ficha que gestionan solo su
  agenda, retirar miembros y cambiar de empresa activa.
- [x] **F3.7** Landing, modo oscuro, panel adaptado al móvil y repaso de accesibilidad.
  Pendiente: revisión con lector de pantalla real y en navegadores reales (se hará con las pruebas E2E de la F4).
- [x] **Fase 4 — Revisión:** tests, lint, auditorías de dependencias, pruebas E2E con Playwright y revisión de
  seguridad.
  Pendiente: revisión manual con lector de pantalla (las cabeceras de seguridad llegaron con la F6.1).
- [x] **F5.1 Notificaciones:** cola de correos con reintentos, avisos al cliente (confirmación, cambios,
  cancelación y recordatorio configurable) y al equipo (reservas y cancelaciones online).
  Pendiente: SMS/WhatsApp, correos en HTML y preferencias por miembro.
- [x] **F5.2 Cuenta y seguridad:** verificación de email (sin ella no se publica la página ni se invita),
  sesiones abiertas con su dispositivo y cierre remoto, y cambio de contraseña.
  Pendiente: cambiar el email de la cuenta y 2FA.
- [x] **F5.3 Reprogramar por el cliente:** cambiar la fecha u hora desde el enlace del correo, con plazo para
  cambios y número máximo de cambios por negocio, y avisos al cliente y al equipo.
- [x] **F5.4 Cambio de email y 2FA:** cambiar el email de la cuenta confirmando el nuevo, y verificación en
  dos pasos opcional (TOTP) con códigos de recuperación.
  Pendiente: rotación de la clave de cifrado y 2FA obligatoria por rol, si se pide.
- [x] **F6.1 Despliegue:** servidor con Docker Compose y Caddy (HTTPS automático, CSP y demás cabeceras),
  copias diarias de PostgreSQL con prueba de restauración en la CI, imágenes en GHCR por cada tag `v*` y el
  frontend listo para Vercel (modo B). Guía en [DEPLOYMENT](DEPLOYMENT.md).
  Pendiente: monitorización externa y varias réplicas de la API cuando haga falta.
- [x] **F6.2 Planes y suscripciones:** Free y Pro, 14 días de prueba de Pro al registrarse, límites de Free
  (1 empleado activo, 50 reservas al mes, sin cuentas de equipo ni recordatorios), página «Plan y facturación»
  y activación manual con `api billing` ([ADR 0006](adr/0006-planes-sin-pasarela.md)). Cobro en PEN.
  Pendiente: pasarela de pago (probablemente Mercado Pago: Stripe no admite comercios de Perú).
- [x] **F6.3 Avisos del fin del plan:** correo al propietario y a los administradores 3 días antes de que
  termine la prueba o el periodo pagado, y otro al terminar.
- [x] **F7.1 Canchas deportivas:** tipo de negocio `sports_court` sobre el mismo motor (canchas como recursos,
  modalidades como servicios), textos adaptados en el panel, la página pública y los correos, recepción que
  gestiona todas las reservas y aviso de pago en el local para todos los negocios.
- [x] **F7.2 Tarifas por franja:** precio por día y hora de inicio para cada servicio o modalidad, visible en
  cada hora libre y congelado en la reserva.
- [x] **F7.3 Varias horas en una reserva online:** el cliente elige hasta `max_public_slots` horas el mismo
  día (2 por defecto en canchas), que se crean juntas en la misma cancha si está libre.
- [x] **F7.4 Reservas fijas:** la misma hora cada semana (1–26 semanas) desde el panel, con vista previa
  de las fechas ocupadas, cancelación de la serie o de una fecha, y un solo correo al cliente.
- [x] **F8.1 Ocupación (Pro):** qué parte del horario abierto (sin bloqueos) está reservada en el periodo,
  en total, por empleado o cancha y en un mapa de calor por día de la semana y hora.
- [x] **F8.2 Clientes y canal (Pro):** clientes que reservan por primera vez y los que repiten, los 10 mejores
  clientes, y por canal (online, desde el panel o fijas) las reservas, cancelaciones, no presentados e ingresos.
- [x] **F8.3 Comparar y exportar (Pro):** cada indicador y la ocupación frente al periodo anterior (la semana
  pasada, el mes pasado o los 30 días previos) y exportación de las reservas del periodo a CSV.
- **Descartado:** el vertical de restaurantes (decidido el 22-12-2026). Los pagos de las reservas son presenciales.
- [ ] **Pendientes abiertos:** los «Pendiente» de cada fase (pasarela de pago de las suscripciones, SMS/WhatsApp,
  correos en HTML, revisión con lector de pantalla, monitorización externa…), cuando se prioricen.
