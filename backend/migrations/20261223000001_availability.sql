-- F3.3: configuración de reservas, horario de empleados y bloqueos puntuales.

-- ---------------------------------------------------------------------------
-- Configuración de reservas por empresa.
-- ---------------------------------------------------------------------------
ALTER TABLE tenants
    -- Cada cuántos minutos se ofrecen horas de inicio (9:00, 9:15, 9:30…).
    ADD COLUMN slot_interval_minutes integer NOT NULL DEFAULT 15
        CHECK (slot_interval_minutes IN (5, 10, 15, 20, 30, 60)),
    -- Antelación mínima: no se puede reservar para dentro de menos de N minutos.
    ADD COLUMN min_advance_minutes integer NOT NULL DEFAULT 60
        CHECK (min_advance_minutes BETWEEN 0 AND 10080),
    -- Antelación máxima: hasta cuántos días vista se puede reservar.
    ADD COLUMN max_advance_days integer NOT NULL DEFAULT 60
        CHECK (max_advance_days BETWEEN 1 AND 365);

-- ---------------------------------------------------------------------------
-- Horario semanal de cada empleado. Mismo formato que business_hours: los
-- huecos entre tramos de un día son sus descansos. Un empleado sin filas
-- trabaja en el horario del local. La disponibilidad real es la intersección
-- de ambos horarios.
-- ---------------------------------------------------------------------------
CREATE TABLE employee_schedules (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id   uuid NOT NULL,
    employee_id uuid NOT NULL,
    weekday     smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    opens_at    time NOT NULL,
    closes_at   time NOT NULL,
    CHECK (opens_at < closes_at),
    FOREIGN KEY (tenant_id, employee_id) REFERENCES employees (tenant_id, id) ON DELETE CASCADE,
    CONSTRAINT employee_schedules_no_overlap EXCLUDE USING gist (
        employee_id WITH =, weekday WITH =, timerange(opens_at, closes_at) WITH &&
    )
);
CREATE INDEX employee_schedules_employee_idx ON employee_schedules (tenant_id, employee_id);

-- ---------------------------------------------------------------------------
-- Bloqueos puntuales: vacaciones, citas, festivos. Con employee_id NULL el
-- bloqueo afecta a toda la sucursal.
-- ---------------------------------------------------------------------------
CREATE TABLE time_blocks (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id   uuid NOT NULL,
    branch_id   uuid NOT NULL,
    employee_id uuid,
    starts_at   timestamptz NOT NULL,
    ends_at     timestamptz NOT NULL,
    reason      text CHECK (length(reason) <= 200),
    created_at  timestamptz NOT NULL DEFAULT now(),
    CHECK (starts_at < ends_at),
    FOREIGN KEY (tenant_id, branch_id) REFERENCES branches (tenant_id, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant_id, employee_id) REFERENCES employees (tenant_id, id) ON DELETE CASCADE
);
CREATE INDEX time_blocks_range_idx ON time_blocks (tenant_id, branch_id, starts_at, ends_at);

-- ---------------------------------------------------------------------------
-- RLS
-- ---------------------------------------------------------------------------
GRANT SELECT, INSERT, UPDATE, DELETE ON employee_schedules, time_blocks TO reservapro_tenant;

ALTER TABLE employee_schedules ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON employee_schedules TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE time_blocks ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON time_blocks TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
