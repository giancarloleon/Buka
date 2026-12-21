-- F3.5: reservas desde la página pública.

-- Hash (SHA-256) del token del enlace "gestionar mi reserva" que recibe el cliente.
-- Solo existe en reservas hechas desde la página pública.
ALTER TABLE bookings ADD COLUMN public_token_hash bytea UNIQUE;
