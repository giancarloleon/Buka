-- F7.3: el cliente reserva varias horas de una vez desde la página pública (p. ej.
-- 18:00 y 19:00 en una cancha). Se crean como reservas separadas, en una sola
-- transacción: cada hora tiene su precio de franja y su enlace de gestión.
ALTER TABLE tenants ADD COLUMN max_public_slots integer NOT NULL DEFAULT 1
    CHECK (max_public_slots BETWEEN 1 AND 4);
UPDATE tenants SET max_public_slots = 2 WHERE business_type = 'sports_court';
