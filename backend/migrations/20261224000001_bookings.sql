-- F3.4: clientes y reservas.

-- Si es true, las reservas nuevas quedan `pending` hasta que el negocio las confirme.
ALTER TABLE tenants ADD COLUMN require_booking_approval boolean NOT NULL DEFAULT false;

-- ---------------------------------------------------------------------------
-- Clientes de cada empresa. Pueden no tener cuenta (reservan con nombre y contacto).
-- ---------------------------------------------------------------------------
CREATE TABLE customers (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id  uuid NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    full_name  text NOT NULL CHECK (length(full_name) BETWEEN 1 AND 120),
    email      citext CHECK (length(email) <= 254),
    phone      text CHECK (length(phone) <= 40),
    notes      text CHECK (length(notes) <= 1000),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, id)
);
CREATE INDEX customers_tenant_name_idx ON customers (tenant_id, lower(full_name));
CREATE TRIGGER customers_set_updated_at BEFORE UPDATE ON customers
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------------------
-- Reservas.
-- ---------------------------------------------------------------------------
CREATE TABLE bookings (
    id                  uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id           uuid NOT NULL,
    branch_id           uuid NOT NULL,
    employee_id         uuid NOT NULL,
    service_id          uuid NOT NULL,
    customer_id         uuid NOT NULL,
    starts_at           timestamptz NOT NULL,
    -- Fin del servicio (lo que ve el cliente).
    ends_at             timestamptz NOT NULL,
    -- Fin de la ocupación: servicio + limpieza. Es lo que no puede solaparse.
    occupied_until      timestamptz NOT NULL,
    status              text NOT NULL
                        CHECK (status IN ('pending', 'confirmed', 'cancelled', 'completed', 'no_show')),
    -- Precio y moneda congelados al reservar: cambiar el precio del servicio no altera reservas hechas.
    price_cents         bigint NOT NULL CHECK (price_cents >= 0),
    currency            text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    notes               text CHECK (length(notes) <= 1000),
    cancellation_reason text CHECK (length(cancellation_reason) <= 300),
    cancelled_at        timestamptz,
    created_by          uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),
    CHECK (starts_at < ends_at AND ends_at <= occupied_until),
    FOREIGN KEY (tenant_id, branch_id) REFERENCES branches (tenant_id, id),
    FOREIGN KEY (tenant_id, employee_id) REFERENCES employees (tenant_id, id),
    FOREIGN KEY (tenant_id, service_id) REFERENCES services (tenant_id, id),
    FOREIGN KEY (tenant_id, customer_id) REFERENCES customers (tenant_id, id),
    -- La garantía central: un empleado no puede tener dos reservas activas que se
    -- solapen, aunque lleguen a la vez. La comprueba PostgreSQL, no la aplicación.
    CONSTRAINT bookings_no_overlap EXCLUDE USING gist (
        employee_id WITH =,
        tstzrange(starts_at, occupied_until, '[)') WITH &&
    ) WHERE (status IN ('pending', 'confirmed'))
);
CREATE INDEX bookings_tenant_start_idx ON bookings (tenant_id, starts_at);
CREATE INDEX bookings_customer_idx ON bookings (tenant_id, customer_id, starts_at DESC);
CREATE TRIGGER bookings_set_updated_at BEFORE UPDATE ON bookings
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Con reservas, borrar un servicio o un empleado rompería el historial: las FKs
-- anteriores (sin ON DELETE) lo impiden y la API responde 409 sugiriendo desactivarlo.

-- ---------------------------------------------------------------------------
-- RLS
-- ---------------------------------------------------------------------------
GRANT SELECT, INSERT, UPDATE, DELETE ON customers, bookings TO reservapro_tenant;

ALTER TABLE customers ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON customers TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE bookings ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON bookings TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
