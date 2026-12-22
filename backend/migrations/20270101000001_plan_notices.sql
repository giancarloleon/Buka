-- F6.3: avisos por email del fin de la prueba o del periodo Pro.
--
-- Usan la misma cola que los avisos de reservas (`notifications`), con reintentos.
-- No pertenecen a ninguna reserva: `booking_id` pasa a ser opcional.

ALTER TABLE notifications ALTER COLUMN booking_id DROP NOT NULL;

ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN (
    'booking_created', 'booking_confirmed', 'booking_rescheduled',
    'booking_cancelled', 'booking_reminder', 'booking_rescheduled_by_customer',
    'team_booking_created', 'team_booking_cancelled', 'team_booking_rescheduled',
    'plan_ending', 'plan_ended'));

-- Los avisos del equipo y los del plan van a un miembro; los demás, al cliente.
ALTER TABLE notifications DROP CONSTRAINT notifications_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_recipient_check
    CHECK ((kind LIKE 'team_%' OR kind LIKE 'plan_%') = (recipient_user_id IS NOT NULL));
-- Solo los avisos del plan van sin reserva.
ALTER TABLE notifications ADD CONSTRAINT notifications_booking_check
    CHECK ((kind LIKE 'plan_%') = (booking_id IS NULL));

-- Fin de periodo (`pro_until`) para el que ya se encoló cada aviso. Si el operador
-- renueva Pro, `pro_until` cambia y el aviso vuelve a tocar en el periodo nuevo
-- (mismo mecanismo que `bookings.reminder_sent_for`).
ALTER TABLE subscriptions
    ADD COLUMN ending_notice_for timestamptz,
    ADD COLUMN ended_notice_for  timestamptz;

-- El rol de las peticiones sigue sin poder cambiar el plan: solo estas dos marcas.
GRANT UPDATE (ending_notice_for, ended_notice_for) ON subscriptions TO reservapro_tenant;
