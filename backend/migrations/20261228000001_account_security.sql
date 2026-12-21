-- F5.2: verificación de email y sesiones visibles para su usuario.

-- Las cuentas anteriores a esta migración se dan por verificadas.
ALTER TABLE users ADD COLUMN email_verified_at timestamptz;
UPDATE users SET email_verified_at = created_at;

-- Dispositivo resumido a partir del User-Agent ("Chrome en Windows"). No se guarda la IP.
ALTER TABLE sessions ADD COLUMN device text CHECK (length(device) <= 100);

-- Enlaces de verificación: un solo uso, caducidad de 24 h, hasheados (como los de recuperación).
-- Identidad global: sin empresa, así que sin RLS (igual que users y password_reset_tokens).
CREATE TABLE email_verification_tokens (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL,
    used_at    timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX email_verification_tokens_user_idx ON email_verification_tokens (user_id);
