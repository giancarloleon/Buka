//! Módulos de dominio. Cada uno expone un `router()` que se monta en `app.rs`.

pub mod analytics;
pub mod auth;
pub mod availability;
pub mod billing;
pub mod bookings;
pub mod branches;
pub mod customers;
pub mod dashboard;
pub mod employees;
pub mod health;
pub mod notifications;
pub mod public;
pub mod series;
pub mod services;
pub mod team;
pub mod tenants;
pub mod time_blocks;
