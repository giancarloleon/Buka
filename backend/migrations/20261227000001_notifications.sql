-- F5.1: notificaciones por email (cola fiable) y enlaces de gestión de reservas.

-- ---------------------------------------------------------------------------
-- Ajustes por empresa.
-- ---------------------------------------------------------------------------
ALTER TABLE tenants
    ADD COLUMN reminders_enabled     boolean NOT NULL DEFAULT true,
    ADD COLUMN reminder_hours_before integer NOT NULL DEFAULT 24
        CHECK (reminder_hours_before BETWEEN 1 AND 72),
    -- Avisar al equipo de las reservas y cancelaciones hechas desde la página pública.
    ADD COLUMN notify_team           boolean NOT NULL DEFAULT true;

-- Destino de las FK compuestas (tenant_id, id) de las tablas siguientes.
ALTER TABLE bookings ADD CONSTRAINT bookings_tenant_id_id_key UNIQUE (tenant_id, id);

-- ---------------------------------------------------------------------------
-- Enlaces "ver o cancelar mi reserva". Cada correo al cliente lleva su propio
-- token; todos siguen valiendo. Solo se guarda el SHA-256 del token.
-- ---------------------------------------------------------------------------
CREATE TABLE booking_links (
    token_hash bytea PRIMARY KEY,
    tenant_id  uuid NOT NULL,
    booking_id uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (tenant_id, booking_id) REFERENCES bookings (tenant_id, id) ON DELETE CASCADE
);
CREATE INDEX booking_links_booking_idx ON booking_links (tenant_id, booking_id);

INSERT INTO booking_links (token_hash, tenant_id, booking_id, created_at)
SELECT public_token_hash, tenant_id, id, created_at FROM bookings WHERE public_token_hash IS NOT NULL;
ALTER TABLE bookings DROP COLUMN public_token_hash;

-- Hora de inicio para la que ya se gestionó el recordatorio. Si la reserva se
-- reprograma, deja de coincidir con `starts_at` y el recordatorio vuelve a tocar.
ALTER TABLE bookings ADD COLUMN reminder_sent_for timestamptz;
CREATE INDEX bookings_upcoming_active_idx ON bookings (starts_at)
    WHERE status IN ('pending', 'confirmed');

-- ---------------------------------------------------------------------------
-- Cola de notificaciones ("transactional outbox"): se inserta en la misma
-- transacción que el cambio de la reserva y la envía un proceso en segundo plano.
-- ---------------------------------------------------------------------------
CREATE TABLE notifications (
    id                uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id         uuid NOT NULL,
    booking_id        uuid NOT NULL,
    kind              text NOT NULL CHECK (kind IN (
                          'booking_created', 'booking_confirmed', 'booking_rescheduled',
                          'booking_cancelled', 'booking_reminder',
                          'team_booking_created', 'team_booking_cancelled')),
    -- Miembro del equipo destinatario; NULL = el cliente de la reserva.
    recipient_user_id uuid REFERENCES users (id) ON DELETE CASCADE,
    status            text NOT NULL DEFAULT 'pending'
                          CHECK (status IN ('pending', 'sent', 'skipped', 'failed')),
    attempts          integer NOT NULL DEFAULT 0,
    next_attempt_at   timestamptz NOT NULL DEFAULT now(),
    last_error        text CHECK (length(last_error) <= 300),
    sent_at           timestamptz,
    created_at        timestamptz NOT NULL DEFAULT now(),
    CHECK ((kind LIKE 'team_%') = (recipient_user_id IS NOT NULL)),
    FOREIGN KEY (tenant_id, booking_id) REFERENCES bookings (tenant_id, id) ON DELETE CASCADE
);
CREATE INDEX notifications_due_idx ON notifications (next_attempt_at) WHERE status = 'pending';
CREATE INDEX notifications_booking_idx ON notifications (tenant_id, booking_id);

GRANT SELECT, INSERT, UPDATE, DELETE ON booking_links, notifications TO reservapro_tenant;

ALTER TABLE booking_links ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON booking_links TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE notifications ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON notifications TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
