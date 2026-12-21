-- F3.2: sucursales, horario comercial, servicios, empleados y servicios por empleado.
--
-- Aislamiento: toda tabla lleva tenant_id. Las referencias entre tablas de
-- negocio usan FKs compuestas (tenant_id, id): es imposible enlazar un empleado
-- de la empresa A con un servicio de la empresa B, aunque la aplicación fallara.

-- ---------------------------------------------------------------------------
-- Sucursales. El MVP muestra una sola en la interfaz, pero el modelo admite varias.
-- ---------------------------------------------------------------------------
CREATE TABLE branches (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id  uuid NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    name       text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    address    text CHECK (length(address) <= 300),
    phone      text CHECK (length(phone) <= 40),
    -- Zona IANA en la que se interpretan los horarios de esta sucursal.
    timezone   text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, id)
);
CREATE INDEX branches_tenant_idx ON branches (tenant_id);
CREATE TRIGGER branches_set_updated_at BEFORE UPDATE ON branches
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Cada empresa existente recibe su sucursal principal.
INSERT INTO branches (tenant_id, name, timezone)
SELECT t.id, t.name, t.timezone FROM tenants t
WHERE NOT EXISTS (SELECT 1 FROM branches b WHERE b.tenant_id = t.id);

-- ---------------------------------------------------------------------------
-- Horario comercial: varios tramos por día (p. ej. 09:00–13:00 y 15:00–19:00).
-- weekday: 1 = lunes … 7 = domingo (ISO 8601).
-- ---------------------------------------------------------------------------
CREATE TYPE timerange AS RANGE (subtype = time);

CREATE TABLE business_hours (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id  uuid NOT NULL,
    branch_id  uuid NOT NULL,
    weekday    smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    opens_at   time NOT NULL,
    closes_at  time NOT NULL,
    CHECK (opens_at < closes_at),
    FOREIGN KEY (tenant_id, branch_id) REFERENCES branches (tenant_id, id) ON DELETE CASCADE,
    -- Dos tramos del mismo día no pueden solaparse (la API ya lo valida; esto es la red de seguridad).
    CONSTRAINT business_hours_no_overlap EXCLUDE USING gist (
        branch_id WITH =, weekday WITH =, timerange(opens_at, closes_at) WITH &&
    )
);
CREATE INDEX business_hours_branch_idx ON business_hours (tenant_id, branch_id);

-- ---------------------------------------------------------------------------
-- Servicios. Precio en la unidad mínima de la moneda de la empresa.
-- ---------------------------------------------------------------------------
CREATE TABLE services (
    id               uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id        uuid NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    name             text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    description      text CHECK (length(description) <= 1000),
    price_cents      bigint NOT NULL CHECK (price_cents BETWEEN 0 AND 100000000),
    duration_minutes integer NOT NULL CHECK (duration_minutes BETWEEN 5 AND 720),
    -- Tiempo de preparación o limpieza tras el servicio; bloquea la agenda pero no se cobra.
    buffer_minutes   integer NOT NULL DEFAULT 0 CHECK (buffer_minutes BETWEEN 0 AND 240),
    is_active        boolean NOT NULL DEFAULT true,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, id)
);
CREATE UNIQUE INDEX services_tenant_name_key ON services (tenant_id, lower(name));
CREATE TRIGGER services_set_updated_at BEFORE UPDATE ON services
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------------------
-- Empleados: recursos reservables. `user_id` enlazará con una cuenta cuando
-- existan las invitaciones; hoy un empleado puede no tener acceso al panel.
-- ---------------------------------------------------------------------------
CREATE TABLE employees (
    id           uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id    uuid NOT NULL,
    branch_id    uuid NOT NULL,
    user_id      uuid REFERENCES users (id) ON DELETE SET NULL,
    display_name text NOT NULL CHECK (length(display_name) BETWEEN 1 AND 120),
    email        citext CHECK (length(email) <= 254),
    phone        text CHECK (length(phone) <= 40),
    is_active    boolean NOT NULL DEFAULT true,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, id),
    -- RESTRICT: no se puede borrar una sucursal con empleados.
    CONSTRAINT employees_branch_fkey FOREIGN KEY (tenant_id, branch_id)
        REFERENCES branches (tenant_id, id) ON DELETE RESTRICT
);
CREATE INDEX employees_tenant_idx ON employees (tenant_id, branch_id);
CREATE TRIGGER employees_set_updated_at BEFORE UPDATE ON employees
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------------------
-- Qué servicios ofrece cada empleado.
-- ---------------------------------------------------------------------------
CREATE TABLE employee_services (
    tenant_id   uuid NOT NULL,
    employee_id uuid NOT NULL,
    service_id  uuid NOT NULL,
    PRIMARY KEY (employee_id, service_id),
    FOREIGN KEY (tenant_id, employee_id) REFERENCES employees (tenant_id, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant_id, service_id) REFERENCES services (tenant_id, id) ON DELETE CASCADE
);
CREATE INDEX employee_services_service_idx ON employee_services (tenant_id, service_id);

-- ---------------------------------------------------------------------------
-- RLS: mismas reglas que tenants/memberships.
-- ---------------------------------------------------------------------------
GRANT SELECT, INSERT, UPDATE, DELETE
    ON branches, business_hours, services, employees, employee_services TO reservapro_tenant;

ALTER TABLE branches ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON branches TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE business_hours ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON business_hours TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE services ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON services TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE employees ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON employees TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE employee_services ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON employee_services TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
