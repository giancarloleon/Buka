//! Módulos de dominio. Cada uno expone un `router()` que se monta en `app.rs`.

pub mod auth;
pub mod health;
pub mod tenants;
