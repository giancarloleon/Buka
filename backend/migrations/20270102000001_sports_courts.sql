-- F7.1: tipo de negocio «Cancha deportiva». Reutiliza el motor de reservas: cada
-- cancha es un recurso de `employees` y cada modalidad (Fútbol 5, 60 min) un `services`.
ALTER TABLE tenants DROP CONSTRAINT tenants_business_type_check;
ALTER TABLE tenants ADD CONSTRAINT tenants_business_type_check
    CHECK (business_type IN ('barbershop', 'hair_salon', 'sports_court'));
