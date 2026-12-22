# ADR 0006 — Planes Free y Pro sin pasarela de pago (por ahora)

- Estado: aceptado (2026-12-21)

## Contexto
ReservaPro necesita cobrar a los negocios. El mercado inicial es Perú y se cobra en soles (PEN). Stripe, la
opción más completa para suscripciones, no admite comercios con sede en Perú. Mercado Pago sí, pero su API de
suscripciones es más limitada. Antes de tramitar una pasarela, se quiere validar el producto con los primeros
clientes, que pagarán por Yape, Plin o transferencia.

## Decisión
- Dos planes:
  - **Free:** 1 empleado activo, 50 reservas al mes, sin cuentas de equipo y sin recordatorios.
  - **Pro:** sin límites.
- Cada negocio nuevo tiene 14 días de prueba de Pro (`TRIAL_DAYS`).
- El **plan efectivo se calcula al leerlo**. `subscriptions` guarda lo concedido y hasta cuándo (`pro_until`).
  Un Pro vencido funciona como Free, sin ningún cron que lo cambie y sin borrar datos. Al bajar a Free solo se
  impide crear más: lo que ya existe se mantiene.
- Los límites se comprueban en el backend, dentro de la transacción que crea el recurso, con un bloqueo
  *advisory* por empresa para que dos peticiones simultáneas no los superen.
- **Activación manual por el operador** con un subcomando del binario (`api billing activate|downgrade|status`)
  que se ejecuta en el servidor. No se descartó la alternativa de un panel web de superadministrador, pero
  añadiría un rol con poder sobre todas las empresas, expuesto en Internet, solo para algo que hace una persona
  de vez en cuando.
- El rol de las peticiones (`reservapro_tenant`) puede leer el plan y crearlo al registrarse, pero no
  modificarlo.
- Todo cambio queda en `subscription_events`, junto con su origen.

## Consecuencias
- Cada pago exige una acción manual del operador; con muchos clientes, la pasarela será necesaria.
- La pasarela se añadirá como otro origen de cambios: su webhook (firmado) llamará a
  `billing::service::apply_change`, igual que el subcomando, con `source = '<proveedor>'`. La tabla no cambia.
- El precio vive en la configuración (`PRO_PRICE_CENTS`, `BILLING_CURRENCY`), no en la base de datos. Cambiarlo
  no afecta a los periodos ya pagados.
