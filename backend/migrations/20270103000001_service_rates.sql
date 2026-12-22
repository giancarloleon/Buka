-- F7.2: tarifas por franja. Una modalidad (o servicio) puede costar distinto según
-- el día y la hora de inicio: p. ej. Fútbol 5 a S/ 60 de día y S/ 90 desde las 18:00.
-- Fuera de las franjas se aplica `services.price_cents`. El precio se congela en la
-- reserva al crearla, como hasta ahora.
CREATE TABLE service_rates (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id   uuid NOT NULL,
    service_id  uuid NOT NULL,
    -- 1 = lunes … 7 = domingo; la hora es la local de la sucursal.
    weekday     smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    starts_at   time NOT NULL,
    ends_at     time NOT NULL,
    price_cents bigint NOT NULL CHECK (price_cents >= 0),
    CHECK (starts_at < ends_at),
    FOREIGN KEY (tenant_id, service_id) REFERENCES services (tenant_id, id) ON DELETE CASCADE,
    -- Dos franjas del mismo día no se solapan (la API ya lo valida; esto es la red de seguridad).
    CONSTRAINT service_rates_no_overlap EXCLUDE USING gist (
        service_id WITH =, weekday WITH =, timerange(starts_at, ends_at) WITH &&
    )
);
CREATE INDEX service_rates_service_idx ON service_rates (tenant_id, service_id, weekday);

GRANT SELECT, INSERT, UPDATE, DELETE ON service_rates TO reservapro_tenant;
ALTER TABLE service_rates ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON service_rates TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
