# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/); versionado [SemVer](https://semver.org/lang/es/).

## [Unreleased]

### Added — F8.3 Comparar y exportar (plan Pro)
- Cada indicador del inicio muestra cómo va **frente al periodo anterior**: «+12 % que la semana pasada» en reservas,
  ingresos realizados y clientes nuevos, y la diferencia en puntos en cancelaciones y no presentados. La ocupación
  también. «Esta semana» se compara con la semana pasada, «Este mes» con el mes pasado completo y «Últimos 30
  días» con los 30 anteriores. Si no hay con qué comparar, no se muestra nada.
- **Exportar CSV**, junto al selector de periodo: una fila por reserva (fecha, horas, estado, canal, servicio o
  modalidad, empleado o cancha, cliente con su teléfono y email, precio y moneda). Se abre bien en Excel y Google
  Sheets (UTF-8 con BOM) y las celdas van protegidas contra fórmulas.
- API: `GET /analytics/comparison` y `GET /analytics/bookings.csv` (propietario y administradores, solo Pro).
- 257 tests de backend y 164 de frontend.

### Added — F8.2 Clientes y canales (plan Pro)
- Nueva sección **Clientes y canales** en el inicio del panel, para el periodo elegido:
  - Clientes **con reservas**, los que reservan **por primera vez** y los que **repiten** (ya tenían una reserva
    no cancelada antes del periodo), con su porcentaje.
  - **Mejores clientes:** los 10 con más reservas, con sus ingresos, las veces que no se presentaron y un enlace a
    su ficha.
  - **Por canal:** online (página pública), desde el panel y reservas fijas, con el número de reservas, el % de
    cancelaciones y de no presentados, y los ingresos.
- Solo en **Pro**, como la ocupación: en Free la sección invita a cambiar de plan y la API responde 402.
- API: `GET /analytics/customers?from_date&to_date` (propietario y administradores). El canal sale de los datos
  existentes (`series_id` y `created_by`), sin migración.
- 253 tests de backend y 158 de frontend.

### Added — F8.1 Ocupación (plan Pro)
- Nueva sección **Ocupación** en el inicio del panel, para el periodo elegido: porcentaje del horario abierto que
  está reservado («90 h reservadas de 1395 h abiertas»), una barra por empleado o cancha y un **mapa de calor**
  por día de la semana y hora, con el detalle de cada celda y una tabla equivalente para lectores de pantalla.
- El horario abierto es el del motor de reservas (horario del local ∩ horario del empleado) menos los bloqueos.
  Cuentan las reservas pendientes, confirmadas y completadas, sin la limpieza y solo dentro del horario: la
  ocupación nunca pasa del 100 %. Los días de cambio de hora se miden en tiempo real (23 o 25 horas).
- Solo en **Pro**: en Free la sección invita a cambiar de plan y la API responde 402 `plan_limit`. La tabla de
  planes muestra la nueva fila «Analítica de ocupación» (`analytics` en los límites).
- API: `GET /analytics/occupancy?from_date&to_date` (propietario y administradores).
- 252 tests de backend y 157 de frontend.

### Added — F7.4 Reservas fijas
- Desde la agenda → **Reservas fijas**: la misma hora cada semana, de 1 a 26 semanas, para un cliente existente
  o nuevo (p. ej. «Los Tigres, martes 20:00, Cancha 1, 8 semanas»).
- **Comprobar fechas** muestra cuáles están libres y por qué se salta cada una (ocupada, bloqueo, fuera de
  horario, límite del plan). Al crear se reservan las libres y se saltan las demás. La vista previa usa
  exactamente las mismas reglas: ensaya cada fecha y deshace todo.
- Cada fecha es una reserva normal con la etiqueta «Fija»: se cambia o cancela sola desde la agenda.
  **Cancelar la serie** anula las fechas futuras y deja las pasadas como están.
- El cliente recibe **un solo correo** con todas las fechas al crearla y otro al cancelarla, y después los
  recordatorios normales.
- Recepción (canchas) gestiona todas las series; un empleado de barbería o peluquería, solo las de su agenda.
- Nuevo componente compartido para elegir cliente (`CustomerPicker`).
- 243 tests de backend, 155 de frontend y 9 E2E.

### Added — F7.3 Varias horas en una reserva online
- El cliente puede marcar **varias horas el mismo día**, por ejemplo 18:00 y 19:00, hasta el máximo del
  negocio: «Horas por reserva online» en Configuración, de 1 a 4. Por defecto son 2 en canchas y 1 en
  barberías y peluquerías.
- Se crean como reservas separadas **en una sola operación** (todas o ninguna), para el mismo cliente y, si no
  se eligió cancha, en la misma cancha que la primera hora cuando está libre. Cada hora conserva el precio de
  su franja y su propio enlace para gestionarla.
- La barra del resumen muestra «17:00 y 18:00 · 2 × 60 min» y el total; la confirmación, una tarjeta por hora.
- API: `extra_starts_at` en la reserva pública, `also` en la respuesta y `max_public_slots` en el negocio.

### Added — F7.2 Tarifas por franja
- Cada servicio o modalidad puede tener **franjas con precio propio** por día y hora de inicio, por ejemplo de
  lunes a viernes de 18:00 a 23:00 a S/ 90, o sábado y domingo a S/ 90. Fuera de las franjas se cobra el precio
  base. Se editan en «Modalidades» o «Servicios» → botón de tarifas, agrupando los días con la misma franja.
- Cada hora libre trae su precio (`price_cents`). La página pública muestra «desde S/ 80» y el precio de cada
  hora cuando varía, y el panel también al crear una reserva.
- La reserva **congela** el precio de la franja en la que empieza: cambiar las tarifas no toca las reservas
  hechas y reprogramar conserva el precio, como antes.
- `GET/PUT /services/{id}/rates`, tabla `service_rates` con RLS y `min_price_cents`/`max_price_cents` en el
  perfil público.

### Added — F7.1 Canchas deportivas
- Tipo de negocio **Canchas deportivas** (`sports_court`) al registrarse. Reutiliza el motor de reservas: cada
  cancha es un recurso y cada modalidad (Fútbol 5 · 60 min) un servicio, con los mismos horarios, bloqueos,
  disponibilidad y garantía anti-solape.
- El panel, la página pública, la landing y los correos adaptan sus textos: Canchas, Modalidades, «¿Qué
  cancha?», «Cualquier cancha libre», «Fútbol 5 en Cancha 1». Una cancha no tiene email ni teléfono.
- En canchas el rol empleado es **Recepción**: ve y gestiona todas las reservas y los horarios y bloqueos de
  las canchas, pero no el catálogo ni el equipo. Las cuentas no se vinculan a canchas.
- El límite de Free y los avisos del plan hablan de «1 cancha activa» en estos negocios.
- **Pago en el local** para todos los negocios: lo dicen la página pública, la confirmación y los correos.
- Corregido: la preparación de los E2E fallaba al verificar el email (respuesta 204 sin cuerpo), y los E2E se
  han adaptado a la nueva página pública.
- 231 tests de backend, 148 de frontend y 9 E2E.

### Changed — Página pública más amable para el cliente
- Cabecera del negocio con iniciales, tipo de negocio y estado de hoy («Abierto ahora · hasta las 19:00»,
  «Cerrado ahora · abre hoy a las 15:00», «Hoy cerrado»). Incluye el horario de la semana desplegable, la
  dirección con enlace a Google Maps y botones **Llamar** y **WhatsApp**. WhatsApp solo aparece si el teléfono
  está en formato internacional.
- Si el servicio lo hace un solo profesional, se salta el paso «¿Con quién?».
- Calendario por semanas con flechas, «Hoy» y «Mañana», y el mes visible. Sustituye al campo de fecha suelto.
  Los días sin horas libres salen desactivados y, si el día elegido no tiene ninguna, se pasa solo al primero
  que sí tenga. Las horas se agrupan en mañana, tarde y noche.
- Barra con el resumen (servicio, precio, día, hora y duración) y el botón **Continuar**, fija abajo en el
  móvil. El resumen antes de confirmar muestra la fecha en palabras.
- API: `opening_hours` en el perfil público y `GET /public/{slug}/availability/days`. La página «gestionar mi
  reserva» usa el mismo calendario para cambiar la hora.

### Added — F6.3 Avisos del fin del plan
- Correo al propietario y a los administradores **3 días antes** de que termine la prueba de Pro o un
  periodo pagado («termina en 3 días», «vence mañana»), y otro **cuando termina** («ha pasado al plan
  Free»). El correo dice qué cambia en Free, que no se borra ningún dato, el precio, las instrucciones de pago
  y el enlace a «Plan y facturación».
- Un aviso por periodo: si el operador renueva Pro, vuelve a tocar al final del periodo nuevo. Si un aviso ya
  encolado deja de proceder (Pro renovado o bajado a Free a mano), se descarta. No se avisa de periodos que
  terminaron hace más de 7 días, ni a los negocios con Pro sin fecha de fin.
- Usa la cola de notificaciones existente, con reintentos. `notifications.booking_id` pasa a ser opcional (solo
  para los avisos `plan_*`).
- 225 tests de backend y 136 de frontend.

### Added — F6.2 Planes y suscripciones (sin pasarela)
- Planes **Free** y **Pro**. Cada negocio nuevo empieza con **14 días de prueba de Pro**. Cuando la prueba o
  el periodo pagado terminan, vuelve a Free **sin perder ningún dato**. Los negocios que ya existían quedan en
  Pro sin fecha de fin.
- Límites de Free, aplicados en el backend al **crear**:
  - 1 empleado activo.
  - 50 reservas por mes natural, en la zona horaria del negocio, sumando panel y página pública.
  - Sin cuentas de equipo: no se pueden enviar invitaciones ni aceptar las que se enviaron durante la prueba.
  - Sin recordatorios.

  Lo que ya existe se sigue gestionando con normalidad. La API responde **402 `plan_limit`**. La página
  pública responde 409 con un mensaje que no menciona el plan del negocio.
- `GET /api/v1/billing` (permiso nuevo `BillingRead`, solo propietario y administradores): estado, días de
  prueba, uso del mes, comparación de límites, precio e instrucciones de pago.
- Subcomando del operador para consultar el plan, activar Pro por meses o volver a Free:
  `api billing status|activate|downgrade --tenant <slug>`. Los meses pagados empiezan cuando termina el
  periodo vigente. El historial queda en `subscription_events`.
- Frontend:
  - Página «Plan y facturación» con el uso, la comparación de planes y cómo pagar.
  - Aviso en el panel cuando quedan 3 días o menos de prueba, o cuando ya terminó.
  - Enlace «Ver planes» junto a los errores de límite.
  - Avisos en Equipo y en Notificaciones cuando el negocio está en Free.
- Variables `TRIAL_DAYS`, `PRO_PRICE_CENTS`, `BILLING_CURRENCY` (PEN) y `BILLING_PAYMENT_INSTRUCTIONS`.
- ADR 0006. 218 tests de backend y 136 de frontend.

### Added — F6.1 Despliegue
- `deploy/compose.prod.yml`: Caddy, API, PostgreSQL y copias de seguridad en un servidor con Docker. Los
  contenedores son de solo lectura, sin capacidades extra y con healthchecks; la base de datos va en una red
  interna sin salida a Internet.
- Caddy con HTTPS automático y cabeceras de seguridad (CSP estricta, HSTS, `nosniff`, `X-Frame-Options`,
  `Referrer-Policy`, `Permissions-Policy`), caché inmutable de `/assets` y fallback de la SPA.
- Dos modos: **A**, todo en un dominio (por defecto); **B**, frontend en Vercel (`frontend/vercel.json`, con las
  mismas cabeceras) y la API en `api.<dominio>` (`Caddyfile.api-only`).
- Imagen `web` (`frontend/Dockerfile`: compila la SPA y la sirve con Caddy) y `api healthcheck` (sonda del
  contenedor sin `curl` en la imagen).
- Copias periódicas con `pg_dump` y retención (`backup`), `restore.sh` (guarda el estado actual y vuelve a
  arrancar la API aunque algo falle) y `backup-check.sh` (restaura en una base temporal).
- CI: el job `deploy-smoke` levanta el Compose de producción y comprueba HTTPS, SPA, API, cabeceras y que la
  copia se restaura. Workflow `Release`: imágenes `reservapro-api` y `reservapro-web` en GHCR por cada tag `v*`.
- Guía [DEPLOYMENT](docs/DEPLOYMENT.md) (servidor, DNS, secretos, actualizar, volver atrás, copias, paso a
  Vercel) y ADR 0005.
- 201 tests de backend y 129 de frontend.

### Added — F5.4 Cambio de email y verificación en dos pasos
- **Verificación en dos pasos (2FA)** opcional para cada usuario, con cualquier app de autenticación (Google
  Authenticator, 1Password, Authy…). Se activa en "Mi cuenta" con la contraseña, un QR y un primer código, y
  da 10 códigos de recuperación que solo se muestran una vez.
- Con la 2FA activa, el login pide el código (o uno de recuperación) después de la contraseña. Tras 5 códigos
  incorrectos, o pasados 5 minutos, hay que volver a introducir la contraseña.
- Desactivar la 2FA o generar códigos nuevos pide la contraseña y un código. Activarla cierra las demás
  sesiones, y activarla o desactivarla envía un aviso por correo.
- **Cambiar el email de la cuenta** con la contraseña: llega un enlace al email nuevo (24 h, un solo uso) y un
  aviso al antiguo. Al confirmarlo se cierran las demás sesiones y los enlaces enviados al email antiguo dejan
  de servir.
- Endpoints `POST /auth/login/2fa`, `GET /auth/2fa`, `POST /auth/2fa/{setup,enable,disable,recovery-codes}`,
  `POST /auth/email/change` y `POST /auth/email/change/confirm`; página `/confirmar-email`.
- Variable `TOTP_ENCRYPTION_KEY` (32 bytes en base64), obligatoria en producción.
- Dependencias: `hmac` y `sha1` (ya estaban en el árbol por SQLx) y `aes-gcm` en el backend; `qrcode` en el
  frontend.
- 198 tests de backend (vectores del RFC 6238 incluidos) y 129 de frontend.

### Changed
- `POST /auth/login` responde `{ "two_factor_required": true }` en vez del perfil cuando la cuenta tiene 2FA.
- `GET /auth/me` incluye `user.two_factor_enabled` y `user.pending_email`.

### Added — F5.3 Reprogramar por el cliente
- Desde "gestionar mi reserva" el cliente puede **cambiar la fecha u hora** (con el mismo profesional o con
  cualquiera libre), eligiendo entre las horas ofrecidas. Recibe un correo con la nueva hora y el equipo un aviso.
- Configuración → Reservas: hasta cuándo puede el cliente cancelar o cambiar online (por defecto, hasta que
  empiece la cita) y cuántas veces puede cambiar la hora (por defecto, 2; los cambios del panel no cuentan).
- Si el negocio confirma las reservas manualmente, la nueva hora queda pendiente de confirmar.
- Endpoint `POST /api/v1/public/{slug}/bookings/{id}/reschedule`; la vista de la reserva indica qué puede
  hacer el cliente (`can_cancel`, `can_reschedule`, `changes_until`, `reschedules_left`).
- 174 tests de backend y 120 de frontend; la prueba E2E del cliente también cambia la hora.

### Changed
- Cancelar desde el enlace respeta el plazo de cambios del negocio (`409` fuera de plazo).
- El selector de día y hora de la página pública es un componente reutilizable (`DayTimePicker`).

### Added — F5.2 Cuenta y seguridad
- Verificación de email: al registrarse llega un enlace (válido 24 h, de un solo uso) y el panel muestra un
  aviso con "Reenviar enlace". Aceptar una invitación o restablecer la contraseña también verifican.
- "Mi cuenta": cambiar la contraseña (cierra las demás sesiones) y ver las sesiones abiertas con su
  dispositivo ("Chrome en Windows"), cerrar una o todas las demás.
- 169 tests de backend y 115 de frontend.

### Changed
- La página pública de un negocio nuevo no se publica, y no se puede invitar al equipo, hasta que el
  propietario verifica su email. Las cuentas existentes se consideran verificadas.
- Las pruebas E2E verifican el negocio de prueba leyendo el correo en Mailpit.

### Added — F5.1 Notificaciones
- Cola de correos fiable: los avisos se guardan con el cambio de la reserva y un proceso en segundo plano
  los envía, con reintentos (1, 5, 30 y 120 min) y sin duplicados aunque haya varias réplicas.
- Al cliente (si dejó email): confirmación también para reservas del panel, confirmación de solicitudes
  pendientes, cambio de hora, cancelación por el negocio y recordatorio antes de la cita.
- Al equipo (propietario, administradores y el profesional de la cita): reservas y cancelaciones hechas
  desde la página pública.
- Configuración → Notificaciones: recordatorio sí/no y cuándo (1 h a 3 días; por defecto 1 día antes), y
  avisos al equipo sí/no.
- 159 tests de backend y 108 de frontend.

### Changed
- Cada correo al cliente lleva su propio enlace para ver o cancelar la reserva; todos siguen valiendo
  (tabla `booking_links`, que sustituye a `bookings.public_token_hash`; los enlaces ya enviados se conservan).

### Security — Fase 4 (revisión)
- Aceptar una invitación marca la invitación filtrando también por empresa (`tenant_id`), como el resto de
  consultas de negocio.
- Los enlaces con token (recuperar contraseña, invitación, gestionar reserva) ya no se envían a otros
  sitios en la cabecera `Referer` (`referrer=same-origin`).
- Auditoría de dependencias sin vulnerabilidades conocidas (`cargo audit`, `pnpm audit`); `chrono` y
  `chrono-tz` figuran como "sin mantenimiento" y no hay alternativa directa por ahora.

### Added — F3.7 Cara pública y acabado
- Landing de ReservaPro con funciones reales del producto, pasos y llamada a la acción.
- Modo oscuro (claro, oscuro o el del sistema) en panel, acceso y página pública, sin destello al cargar.
- Panel adaptado al móvil: navegación en un panel lateral.
- Accesibilidad: "Saltar al contenido", títulos por página, esqueletos de carga, "reducir movimiento",
  contraste AA verificado en ambos temas; página de error amable para fallos al cargar una ruta.
- 145 tests de backend y 105 de frontend.

### Added — Cuentas de equipo
- Invitaciones por email (propietario: admins y empleados; admin: empleados), con enlace de un solo uso
  válido 7 días, vínculo opcional a una ficha de empleado y anulación.
- Página para aceptar: crea la cuenta o entra con la existente (con su contraseña) y une al negocio.
- Equipo: miembros con rol y ficha, retirar miembros; cambio de empresa activa en la cabecera.
- 145 tests de backend y 97 de frontend.

### Changed
- **Un empleado solo gestiona su propia agenda:** sus reservas, su horario y sus bloqueos. Antes
  cualquier empleado gestionaba todas las reservas; una cuenta de empleado sin ficha vinculada ya no ve
  reservas (se le muestra un aviso).

### Added — F3.6 Panel
- Inicio: citas de hoy para todos los roles; indicadores por periodo (esta semana, semana pasada, este mes,
  últimos 30 días) solo para propietario y administradores.
- Gráfica de reservas por día con tooltip y tabla accesible; rankings de servicios y empleados.
- Calendario semanal por empleado, con citas solapadas lado a lado y detalle con acciones al pulsar.
- `GET /api/v1/dashboard/summary` y permiso `ReportsRead`.
- 138 tests de backend y 89 de frontend.

### Fixed
- Una reserva que pierde la carrera por un hueco podía recibir un error 500 si PostgreSQL abortaba la
  inserción por interbloqueo; ahora recibe `409` como las demás.

### Added — F3.5 Página pública de reservas
- Página `/b/<slug>` por negocio: servicios con precio, profesional o "cualquiera", día y hora, datos y
  confirmación. Diseñada para móvil.
- API pública por slug con contrato mínimo; reglas de cliente (solo horas ofrecidas, antelación mínima y máxima).
- Enlace secreto para ver o cancelar la reserva, enviado por email si el cliente lo indica.
- Cuotas por IP separadas para lectura y escritura pública.
- Enlace a la página pública desde Configuración.
- Hook de pre-commit que comprueba el formato.
- 135 tests de backend y 76 de frontend.

### Fixed
- Los errores de validación de objetos anidados (p. ej. `customer`) se perdían: ahora llegan como `customer.phone`.
- El CI de la F3.4 falló por formato (cambio sin `cargo fmt`); corregido y prevenido con el hook.

### Added — F3.4 Reservas y clientes
- Clientes por empresa con búsqueda, ficha e historial.
- Reservas desde el panel: hora libre o manual, empleado concreto o "cualquiera", cliente existente o nuevo.
- Sin reservas solapadas, ni con peticiones simultáneas (restricción `EXCLUDE` en PostgreSQL).
- La disponibilidad descuenta las reservas activas con su limpieza.
- Reprogramar, cancelar con motivo, confirmar, completar y "no se presentó", con reglas de estado probadas.
- Modo de aprobación manual por empresa (reservas `pending`).
- Precio y duración congelados al reservar; no se borran servicios, empleados o sucursales con reservas.
- Frontend: Agenda del día por empleado, nueva reserva, reprogramar, cancelar; Clientes con ficha e historial.
- 124 tests de backend y 69 de frontend.

### Fixed
- El "hoy" de la agenda y de la página del empleado se calculaba en UTC hasta cargar la sucursal: por la
  tarde en América mostraba el día siguiente.

### Added — F3.3 Disponibilidad
- Motor de disponibilidad puro y probado: intersección de horarios, rejilla configurable, duración +
  limpieza, bloqueos, antelación mínima/máxima y zonas horarias con cambios de hora.
- Configuración de reservas por negocio (intervalo, antelación mínima y máxima).
- Horario semanal por empleado (los huecos entre tramos son descansos; sin horario = el del local).
- Bloqueos puntuales por empleado o de toda la sucursal, introducidos en hora local.
- `GET /api/v1/availability`.
- Frontend: página de horario y bloqueos de cada empleado con vista previa de horas disponibles; tarjetas
  de reservas y días cerrados en Configuración; editor semanal reutilizable.
- 105 tests de backend y 58 de frontend.

### Added — F3.2 Catálogo
- Sucursales (el registro crea la principal) y horario comercial con varios tramos por día.
- Servicios con precio en unidad mínima, duración, tiempo de limpieza y estado activo/inactivo.
- Empleados y asignación de servicios, editable desde el empleado o desde el servicio.
- Aislamiento reforzado: FKs compuestas `(tenant_id, id)` y RLS en todas las tablas nuevas; ids de otra
  empresa responden 404 (ruta) o 422 (cuerpo).
- Frontend: pantallas de Servicios y Empleados (diálogos, confirmación al borrar, avisos), datos del local
  y editor de horario en Configuración; carga de pantallas bajo demanda; Prettier.
- 82 tests de backend y 47 de frontend.

### Fixed
- `.env` con `MAIL_FROM` sin comillas hacía que se ignorara el archivo entero sin avisar. Ahora va
  entre comillas y la API registra un aviso si `.env` existe pero no se puede leer.

### Added — F3.1 Autenticación y empresas
- Registro de negocio (usuario Owner + empresa + membresía en una transacción), login, logout y `/auth/me`.
- Sesiones opacas en BD con cookie httpOnly, caducidad por inactividad y absoluta, revocación inmediata (ADR 0004).
- Protección CSRF double-submit en todas las mutaciones de `/api/v1`.
- Contraseñas con Argon2id; login resistente a la enumeración de emails.
- Recuperación de contraseña por email (tokens hasheados de un solo uso, 30 min) con Mailpit en local.
- Rate limiting por IP en registro, login y recuperación.
- Roles (owner, admin, employee), matriz de permisos y extractor `TenantCtx`; RLS en PostgreSQL como segunda capa.
- `GET/PATCH /api/v1/tenant` (perfil de la empresa; editar requiere owner o admin).
- Frontend: shadcn/ui y tokens de diseño; pantallas de login, registro, recuperación y nueva contraseña;
  rutas protegidas; panel con cabecera e inicio; configuración del negocio según el rol.
- 60 tests de backend (incluido el aislamiento entre empresas y RLS) y 31 de frontend.

### Changed
- ADR 0002 (JWT + refresh) reemplazado por el ADR 0004 (sesiones opacas).

### Added — Fase 2 Fundación
- Fundación del backend: workspace Cargo, configuración por entorno con validación, `AppError` centralizado,
  logs con `tracing` (pretty/JSON), request-id, CORS con credenciales, timeout y apagado ordenado.
- Endpoints `/health/live`, `/health/ready` y `/api/openapi.json`.
- Migración inicial: extensiones `citext` y `btree_gist`, y función `set_updated_at()`.
- Fundación del frontend: Vite + React 19 + TS estricto, Tailwind v4, React Router, TanStack Query,
  cliente HTTP tipado con Zod y tests con Vitest.
- Docker Compose (PostgreSQL 18, Mailpit, API opcional), Dockerfile multi-etapa y CI con GitHub Actions.
- Documentación inicial y ADRs 0001–0003.
