-- F3.1: identidad, empresas (tenants), membresías, sesiones y recuperación de contraseña.

-- ---------------------------------------------------------------------------
-- Usuarios: identidad global. El rol dentro de cada empresa vive en memberships.
-- ---------------------------------------------------------------------------
CREATE TABLE users (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    email         citext NOT NULL UNIQUE CHECK (length(email) <= 254),
    password_hash text NOT NULL,
    full_name     text NOT NULL CHECK (length(full_name) BETWEEN 1 AND 120),
    -- Administración global de la plataforma. Nunca se asigna desde la API pública.
    is_superadmin boolean NOT NULL DEFAULT false,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER users_set_updated_at BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------------------
-- Empresas. `slug` forma la URL pública (/b/<slug>).
-- ---------------------------------------------------------------------------
CREATE TABLE tenants (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    slug          text NOT NULL UNIQUE
                  CHECK (slug ~ '^[a-z0-9]([a-z0-9-]{1,61}[a-z0-9])$'),
    name          text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    -- Se amplía al incorporar verticales (canchas, restaurantes).
    business_type text NOT NULL CHECK (business_type IN ('barbershop', 'hair_salon')),
    -- Nombre IANA (p. ej. America/Lima); la API lo valida contra la base tz.
    timezone      text NOT NULL,
    -- Código ISO 4217. Los precios se guardan en la unidad mínima (céntimos).
    currency      text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER tenants_set_updated_at BEFORE UPDATE ON tenants
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ---------------------------------------------------------------------------
-- Pertenencia usuario ↔ empresa con su rol. Base de la autorización.
-- ---------------------------------------------------------------------------
CREATE TABLE memberships (
    tenant_id  uuid NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    role       text NOT NULL CHECK (role IN ('owner', 'admin', 'employee')),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, user_id)
);
CREATE INDEX memberships_user_id_idx ON memberships (user_id);

-- ---------------------------------------------------------------------------
-- Sesiones opacas (ADR 0004). Solo se guarda el SHA-256 del token de la cookie.
-- ---------------------------------------------------------------------------
CREATE TABLE sessions (
    id                  uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id             uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- Empresa activa de la sesión; el tenant de cada petición sale de aquí.
    tenant_id           uuid REFERENCES tenants (id) ON DELETE SET NULL,
    token_hash          bytea NOT NULL UNIQUE,
    created_at          timestamptz NOT NULL DEFAULT now(),
    last_seen_at        timestamptz NOT NULL DEFAULT now(),
    idle_expires_at     timestamptz NOT NULL,
    absolute_expires_at timestamptz NOT NULL,
    revoked_at          timestamptz
);
CREATE INDEX sessions_active_user_idx ON sessions (user_id) WHERE revoked_at IS NULL;

-- ---------------------------------------------------------------------------
-- Tokens de recuperación de contraseña: un solo uso, caducidad corta, hasheados.
-- ---------------------------------------------------------------------------
CREATE TABLE password_reset_tokens (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL,
    used_at    timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX password_reset_tokens_user_id_idx ON password_reset_tokens (user_id);

-- ---------------------------------------------------------------------------
-- Row Level Security (ADR 0003): segunda capa de aislamiento entre empresas.
--
-- Las operaciones de negocio se ejecutan dentro de una transacción que hace
--   SELECT set_config('app.tenant_id', '<uuid>', true);
--   SET LOCAL ROLE reservapro_tenant;
-- Ese rol no es dueño de las tablas, así que las políticas se le aplican.
-- Los flujos sin empresa (login, registro) usan el rol de conexión.
-- ---------------------------------------------------------------------------
DO $$
BEGIN
    CREATE ROLE reservapro_tenant NOLOGIN;
EXCEPTION
    -- El rol es global al clúster: puede existir ya (otra base, tests en paralelo).
    WHEN duplicate_object OR unique_violation THEN NULL;
END
$$;

DO $$
BEGIN
    EXECUTE format('GRANT reservapro_tenant TO %I', current_user);
EXCEPTION
    WHEN duplicate_object OR unique_violation THEN NULL;
END
$$;

GRANT USAGE ON SCHEMA public TO reservapro_tenant;
GRANT SELECT, UPDATE ON tenants TO reservapro_tenant;
GRANT SELECT, INSERT, UPDATE, DELETE ON memberships TO reservapro_tenant;

ALTER TABLE tenants ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON tenants TO reservapro_tenant
    USING (id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);

ALTER TABLE memberships ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON memberships TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
