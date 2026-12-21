//! Hash de contraseñas con Argon2id (parámetros por defecto, recomendados por OWASP).
//!
//! Argon2 consume CPU y memoria a propósito (~decenas de ms): se ejecuta en
//! `spawn_blocking` para no bloquear los hilos del runtime de Tokio.

use std::sync::LazyLock;

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};

use crate::error::{AppError, AppResult};

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("argon2: {e}").into())
}

pub async fn hash(password: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default().hash_password(password.as_bytes()).map(|h| h.to_string())
    })
    .await
    .map_err(internal)?
    .map_err(internal)
}

/// Verifica `password` contra un hash PHC. `Ok(false)` si no coincide.
pub async fn verify(password: String, phc: String) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&phc).map_err(internal)?;
        Ok(Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
    })
    .await
    .map_err(internal)?
}

/// Hash de una contraseña aleatoria. Cuando el email no existe se verifica contra
/// él, para que el tiempo de respuesta no revele qué cuentas existen.
static DUMMY_HASH: LazyLock<Option<String>> = LazyLock::new(|| {
    Argon2::default().hash_password(b"reservapro-dummy-password").map(|h| h.to_string()).ok()
});

pub async fn verify_dummy(password: String) {
    let dummy = tokio::task::spawn_blocking(|| DUMMY_HASH.clone()).await.ok().flatten();
    if let Some(phc) = dummy {
        let _ = verify(password, phc).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hash_and_verify() {
        let phc = hash("correct horse".into()).await.unwrap();
        assert!(phc.starts_with("$argon2id$"));
        assert!(verify("correct horse".into(), phc.clone()).await.unwrap());
        assert!(!verify("wrong".into(), phc).await.unwrap());
    }

    #[tokio::test]
    async fn same_password_produces_different_hashes() {
        let a = hash("same".into()).await.unwrap();
        let b = hash("same".into()).await.unwrap();
        assert_ne!(a, b, "cada hash debe usar una sal aleatoria");
    }
}
