use std::time::Duration;

use sqlx::{PgPool, Postgres, Transaction, postgres::PgPoolOptions};
use uuid::Uuid;

use crate::config::Config;

/// Migraciones embebidas en el binario en tiempo de compilación.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

pub async fn connect(config: &Config) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(config.database_max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
}

/// Abre una transacción en la que PostgreSQL solo deja ver y modificar filas
/// de `tenant_id` (Row Level Security). Es la segunda capa de aislamiento:
/// las consultas siguen filtrando por `tenant_id` explícitamente.
///
/// `SET LOCAL` y `set_config(..., true)` se deshacen al terminar la
/// transacción, así que la conexión vuelve limpia al pool.
pub async fn begin_tenant_tx(
    pool: &PgPool,
    tenant_id: Uuid,
) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
        .bind(tenant_id.to_string())
        .execute(&mut *tx)
        .await?;
    // Rol sujeto a las políticas RLS (ver migración auth_tenants).
    sqlx::query("SET LOCAL ROLE reservapro_tenant").execute(&mut *tx).await?;
    Ok(tx)
}
