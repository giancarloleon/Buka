-- Fundación: extensiones y utilidades compartidas por todas las tablas.
-- Las tablas de dominio se crean en las migraciones de la Fase 3.

-- Email sin distinción de mayúsculas (users.email).
CREATE EXTENSION IF NOT EXISTS citext;

-- Necesaria para la restricción EXCLUDE de bookings
-- (employee_id WITH =, during WITH &&).
CREATE EXTENSION IF NOT EXISTS btree_gist;

-- Mantiene updated_at al día en cualquier tabla que use el trigger.
CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$;
