-- F7.4: reservas fijas. Desde el panel se reserva la misma hora cada semana (p. ej. «Los
-- Tigres, martes 20:00, Cancha 1, 8 semanas»). Cada fecha es una reserva normal con
-- `series_id`; las semanas ocupadas se saltan al crear la serie.
CREATE TABLE booking_series (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id   uuid NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    service_id  uuid NOT NULL,
    employee_id uuid NOT NULL,
    customer_id uuid NOT NULL,
    -- Primera fecha (local); las demás, cada 7 días.
    first_date  date NOT NULL,
    start_time  time NOT NULL,
    weeks       integer NOT NULL CHECK (weeks BETWEEN 1 AND 26),
    notes       text CHECK (length(notes) <= 1000),
    created_by  uuid REFERENCES users (id) ON DELETE SET NULL,
    cancelled_at timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, id),
    FOREIGN KEY (tenant_id, service_id) REFERENCES services (tenant_id, id),
    FOREIGN KEY (tenant_id, employee_id) REFERENCES employees (tenant_id, id),
    FOREIGN KEY (tenant_id, customer_id) REFERENCES customers (tenant_id, id)
);
CREATE INDEX booking_series_tenant_idx ON booking_series (tenant_id, created_at DESC);

ALTER TABLE bookings ADD COLUMN series_id uuid;
ALTER TABLE bookings ADD CONSTRAINT bookings_series_fkey
    FOREIGN KEY (tenant_id, series_id) REFERENCES booking_series (tenant_id, id);
CREATE INDEX bookings_series_idx ON bookings (tenant_id, series_id) WHERE series_id IS NOT NULL;

-- Un solo correo al cliente al crear o cancelar la serie (no uno por fecha).
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN (
    'booking_created', 'booking_confirmed', 'booking_rescheduled',
    'booking_cancelled', 'booking_reminder', 'booking_rescheduled_by_customer',
    'team_booking_created', 'team_booking_cancelled', 'team_booking_rescheduled',
    'plan_ending', 'plan_ended', 'booking_series_created', 'booking_series_cancelled'));

GRANT SELECT, INSERT, UPDATE ON booking_series TO reservapro_tenant;
ALTER TABLE booking_series ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON booking_series TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
