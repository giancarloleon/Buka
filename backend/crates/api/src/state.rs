use std::sync::Arc;

use sqlx::PgPool;

use crate::{config::Config, mail::Mailer};

/// Estado compartido por todos los handlers. Clonarlo es barato (Arc + pool).
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub mailer: Mailer,
}
