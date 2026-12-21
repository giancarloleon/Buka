-- F5.4: cambio del email de la cuenta y verificación en dos pasos (TOTP).
-- Identidad global (sin empresa): sin RLS, igual que users y sus tokens.

-- Cambio de email pendiente: el email no cambia hasta abrir el enlace enviado a la dirección nueva.
CREATE TABLE email_change_requests (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    new_email  citext NOT NULL CHECK (length(new_email) <= 254),
    token_hash bytea NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL,
    used_at    timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX email_change_requests_user_idx ON email_change_requests (user_id);

-- 2FA. `totp_secret` = nonce (12 bytes) || secreto cifrado con AES-256-GCM (clave TOTP_ENCRYPTION_KEY).
-- Con secreto y sin `totp_enabled_at`, la activación está a medias (falta confirmar el primer código).
-- `totp_last_step` es el último periodo de 30 s aceptado: un código no vale dos veces.
ALTER TABLE users
    ADD COLUMN totp_secret     bytea,
    ADD COLUMN totp_enabled_at timestamptz,
    ADD COLUMN totp_last_step  bigint,
    ADD CONSTRAINT users_totp_enabled_has_secret
        CHECK (totp_enabled_at IS NULL OR totp_secret IS NOT NULL);

-- Códigos de recuperación de un solo uso. Solo se guarda su SHA-256.
CREATE TABLE recovery_codes (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    code_hash  bytea NOT NULL,
    used_at    timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, code_hash)
);

-- Login a medias: contraseña correcta, falta el segundo paso. Token hasheado en la cookie `rp_2fa`.
CREATE TABLE login_challenges (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE,
    attempts   integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    expires_at timestamptz NOT NULL,
    used_at    timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX login_challenges_user_idx ON login_challenges (user_id);
