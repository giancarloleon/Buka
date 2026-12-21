-- F5.3: el cliente reprograma su cita desde el enlace del correo.

-- Reglas por empresa para los cambios del cliente (cancelar o reprogramar online).
ALTER TABLE tenants
    -- Hasta cuántas horas antes de la cita puede el cliente cambiarla online (0 = hasta que empiece).
    ADD COLUMN customer_change_min_hours integer NOT NULL DEFAULT 0
        CHECK (customer_change_min_hours BETWEEN 0 AND 168),
    -- Cuántas veces puede reprogramar el cliente una misma reserva (0 = no puede).
    ADD COLUMN customer_max_reschedules  integer NOT NULL DEFAULT 2
        CHECK (customer_max_reschedules BETWEEN 0 AND 10);

-- Veces que el cliente ha reprogramado la reserva (los cambios del personal no cuentan).
ALTER TABLE bookings ADD COLUMN customer_reschedules integer NOT NULL DEFAULT 0
    CHECK (customer_reschedules >= 0);

-- Avisos nuevos: confirmación al cliente de su cambio y aviso al equipo.
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN (
    'booking_created', 'booking_confirmed', 'booking_rescheduled',
    'booking_cancelled', 'booking_reminder', 'booking_rescheduled_by_customer',
    'team_booking_created', 'team_booking_cancelled', 'team_booking_rescheduled'));
