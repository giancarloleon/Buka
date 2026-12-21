# ADR 0001 — Monolito modular

- Estado: aceptado (2026-12-20)

## Contexto
Producto nuevo, con un equipo pequeño y un dominio aún en descubrimiento (reservas para varios verticales).

## Opciones
- **Microservicios:** escalado independiente, pero con un coste operativo alto (red, consistencia
  distribuida, despliegues, observabilidad) sin una necesidad medida.
- **Monolito modular:** un binario y una base de datos, con módulos por dominio y fronteras explícitas.
  Transacciones ACID entre módulos (clave para las reservas).

## Decisión
Monolito modular en Rust/Axum. Los módulos solo se comunican mediante sus servicios públicos, nunca
accediendo a las tablas de otro módulo desde su repo.

## Consecuencias
Despliegue y depuración simples. Si en el futuro un módulo (p. ej. notificaciones) necesita escalar aparte,
su frontera ya existe para extraerlo.
