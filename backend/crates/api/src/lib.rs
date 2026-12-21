//! ReservaPro API: monolito modular sobre Axum + PostgreSQL.

pub mod app;
pub mod authz;
pub mod config;
pub mod db;
pub mod error;
pub mod extract;
pub mod healthcheck;
pub mod mail;
pub mod modules;
pub mod rate_limit;
pub mod serde_time;
pub mod state;
pub mod telemetry;
pub mod validation;
