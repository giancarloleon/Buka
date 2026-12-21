-- Cuentas de equipo: invitaciones y vínculo empleado ↔ cuenta de usuario.

CREATE TABLE invitations (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id   uuid NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    email       citext NOT NULL CHECK (length(email) <= 254),
    role        text NOT NULL CHECK (role IN ('admin', 'employee')),
    -- Ficha de empleado que quedará vinculada a la cuenta al aceptar (opcional).
    employee_id uuid,
    -- SHA-256 del token del enlace; el token en claro solo viaja en el email.
    token_hash  bytea NOT NULL UNIQUE,
    invited_by  uuid REFERENCES users (id) ON DELETE SET NULL,
    expires_at  timestamptz NOT NULL,
    accepted_at timestamptz,
    revoked_at  timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (tenant_id, employee_id) REFERENCES employees (tenant_id, id) ON DELETE CASCADE
);
-- Una sola invitación vigente por email y empresa.
CREATE UNIQUE INDEX invitations_pending_email_key ON invitations (tenant_id, email)
    WHERE accepted_at IS NULL AND revoked_at IS NULL;

-- Una cuenta corresponde como mucho a una ficha de empleado por empresa.
CREATE UNIQUE INDEX employees_tenant_user_key ON employees (tenant_id, user_id) WHERE user_id IS NOT NULL;

GRANT SELECT, INSERT, UPDATE, DELETE ON invitations TO reservapro_tenant;

-- Miembros de la empresa actual con su nombre y email. `users` es global (no admite RLS), así que el rol
-- restringido no recibe acceso a la tabla: solo a esta vista, que se ejecuta con los permisos de su dueño
-- y filtra por la empresa fijada en la transacción. Nadie ve usuarios de otras empresas.
CREATE VIEW tenant_members AS
SELECT m.tenant_id, m.user_id, m.role, m.created_at, u.email::text AS email, u.full_name
FROM memberships m
JOIN users u ON u.id = m.user_id
WHERE m.tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid;
GRANT SELECT ON tenant_members TO reservapro_tenant;

ALTER TABLE invitations ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON invitations TO reservapro_tenant
    USING (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid)
    WITH CHECK (tenant_id = NULLIF(current_setting('app.tenant_id', true), '')::uuid);
