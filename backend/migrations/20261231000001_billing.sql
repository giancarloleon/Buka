-- F6.2: planes y suscripciones (sin pasarela de pago todavía).
--
-- Cada empresa tiene una fila en `subscriptions`. El plan que se aplica de verdad
-- lo decide la API (`billing::domain::effective_plan`): un Pro cuyo `pro_until` ya
-- pasó funciona como Free, sin que ningún proceso tenga que "apagarlo" y sin
-- borrar ningún dato.

CREATE TABLE subscriptions (
    tenant_id  uuid PRIMARY KEY REFERENCES tenants (id) ON DELETE CASCADE,
    plan       text NOT NULL CHECK (plan IN ('free', 'pro')),
    -- Fin del periodo Pro (prueba o pagado). NULL con `pro` = sin caducidad
    -- (empresas anteriores a esta fase); siempre NULL con `free`.
    pro_until  timestamptz,
    -- El periodo Pro actual es la prueba gratuita del registro.
    trial      boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (plan = 'pro' OR (pro_until IS NULL AND NOT trial)),
    CHECK (NOT trial OR pro_until IS NOT NULL)
);
CREATE TRIGGER subscriptions_set_updated_at BEFORE UPDATE ON subscriptions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Historial de cambios de plan: quién, qué y cuándo (soporte y futura pasarela).
CREATE TABLE subscription_events (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id  uuid NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    kind       text NOT NULL CHECK (kind IN ('trial_started', 'activated', 'downgraded', 'grandfathered')),
    plan       text NOT NULL CHECK (plan IN ('free', 'pro')),
    pro_until  timestamptz,
    -- Origen del cambio: 'signup', 'cli', 'migration' (y, en el futuro, la pasarela).
    source     text NOT NULL CHECK (length(source) BETWEEN 1 AND 40),
    note       text CHECK (length(note) <= 300),
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX subscription_events_tenant_idx ON subscription_events (tenant_id, created_at DESC);

-- Las empresas que ya existían conservan todas sus funciones: Pro sin caducidad.
INSERT INTO subscriptions (tenant_id, plan) SELECT id, 'pro' FROM tenants;
INSERT INTO subscription_events (tenant_id, kind, plan, source)
SELECT id, 'grandfathered', 'pro', 'migration' FROM tenants;

-- Contar las reservas creadas en el mes (límite del plan Free).
CREATE INDEX bookings_tenant_created_idx ON bookings (tenant_id, created_at);

-- El rol de las peticiones solo lee el plan y lo crea al registrarse: nunca lo
-- cambia. Activar o bajar de plan es cosa del operador (`api billing`).
GRANT SELECT, INSERT ON subscriptions, subscription_events TO reservapro_tenant;

ALTER TABLE subscriptions ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON subscriptions TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE subscription_events ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON subscription_events TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
