//! Autorización: roles, permisos y contexto de empresa (`TenantCtx`).
//!
//! Regla: el `tenant_id` de una petición sale **siempre** de la sesión del
//! usuario, nunca del cuerpo, la ruta o la query. El rol se lee de la base de
//! datos en cada petición, así que revocar una membresía tiene efecto inmediato.

use axum::{extract::FromRequestParts, http::request::Parts};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db,
    error::{AppError, AppResult},
    modules::auth::session::AuthSession,
    state::AppState,
};

/// Rol de un usuario dentro de una empresa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Role {
    Owner,
    Admin,
    Employee,
}

/// Acciones protegidas. Se añaden según crecen los módulos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    TenantRead,
    TenantUpdate,
    /// Ver sucursales, horarios, servicios y empleados.
    CatalogRead,
    /// Crear, modificar o eliminar sucursales, horarios, servicios y empleados.
    CatalogWrite,
    /// Ver reservas y clientes.
    BookingsRead,
    /// Crear, reprogramar, cancelar y cambiar el estado de reservas; gestionar clientes.
    /// Los empleados atienden el mostrador, así que también pueden. (Limitarlos a sus
    /// propias reservas requiere enlazar empleado ↔ cuenta: pendiente de invitaciones.)
    BookingsWrite,
    /// Indicadores del negocio (incluyen ingresos): solo propietario y administradores.
    ReportsRead,
}

impl Role {
    /// Matriz rol → permisos. Única fuente de verdad de la autorización.
    pub fn can(self, permission: Permission) -> bool {
        use Permission::*;
        match permission {
            TenantRead | CatalogRead | BookingsRead | BookingsWrite => true,
            TenantUpdate | CatalogWrite | ReportsRead => matches!(self, Role::Owner | Role::Admin),
        }
    }
}

/// Usuario autenticado que actúa dentro de su empresa activa.
#[derive(Clone, Debug)]
pub struct TenantCtx {
    pub tenant_id: Uuid,
    pub user_id: Uuid,
    pub role: Role,
}

impl TenantCtx {
    pub fn require(&self, permission: Permission) -> AppResult<()> {
        if self.role.can(permission) {
            Ok(())
        } else {
            tracing::info!(user_id = %self.user_id, role = ?self.role, ?permission, "permiso denegado");
            Err(AppError::Forbidden)
        }
    }

    /// Abre una transacción con RLS activado para esta empresa.
    pub async fn begin(&self, pool: &sqlx::PgPool) -> AppResult<Transaction<'static, Postgres>> {
        Ok(db::begin_tenant_tx(pool, self.tenant_id).await?)
    }
}

impl FromRequestParts<AppState> for TenantCtx {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let session = AuthSession::from_request_parts(parts, state).await?;
        let (tenant_id, role) = session.tenant.ok_or(AppError::Forbidden)?;
        Ok(Self { tenant_id, user_id: session.user_id, role })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_matrix() {
        for role in [Role::Owner, Role::Admin, Role::Employee] {
            assert!(role.can(Permission::TenantRead));
            assert!(role.can(Permission::CatalogRead));
            assert!(role.can(Permission::BookingsRead));
            assert!(role.can(Permission::BookingsWrite));
        }
        for write in [Permission::TenantUpdate, Permission::CatalogWrite, Permission::ReportsRead] {
            assert!(Role::Owner.can(write));
            assert!(Role::Admin.can(write));
            assert!(!Role::Employee.can(write));
        }
    }
}
