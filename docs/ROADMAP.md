# Roadmap

- [x] **Fase 1 — Inspección y planificación**
- [ ] **Fase 2 — Fundación** (en curso): repo, backend, frontend, Compose, migraciones, errores, logs, CI y documentación.
  Pendiente: verificar arranque con PostgreSQL local (bloqueado por WSL/Docker en la máquina de desarrollo) y el primer CI en verde.
- [ ] **F3.1** Auth: registro, login, logout, sesiones, recuperación de contraseña, tenants, memberships, RBAC y rate limiting.
- [ ] **F3.2** Sucursales, horarios comerciales, servicios, empleados y asignación de servicios.
- [ ] **F3.3** Horarios de empleado, descansos, bloqueos manuales y motor de disponibilidad (zonas horarias, DST, anticipación).
- [ ] **F3.4** Reservas: crear, reprogramar, cancelar, estados, concurrencia (EXCLUDE) e historial.
- [ ] **F3.5** Página pública `/b/:slug` y reserva sin cuenta.
- [ ] **F3.6** Panel: resumen, calendario, próximas citas, clientes e indicadores.
- [ ] **F3.7** Landing, sistema de diseño completo y accesibilidad.
- [ ] **Fase 4 — Revisión:** tests, lint, auditorías y revisión de seguridad.
- [ ] **Post-MVP:** notificaciones, suscripciones y pagos, analítica, verticales (canchas, restaurantes).
