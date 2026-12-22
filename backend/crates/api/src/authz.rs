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
    modules::{auth::session::AuthSession, tenants::domain::BusinessType},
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
    /// Los empleados también pueden, pero solo sobre su propia agenda (`booking_scope`).
    BookingsWrite,
    /// Indicadores del negocio (incluyen ingresos): solo propietario y administradores.
    ReportsRead,
    /// Invitar y retirar miembros del equipo.
    MembersManage,
    /// Ver el plan, la prueba y el uso frente a los límites (incluye el precio).
    BillingRead,
}

impl Role {
    /// Matriz rol → permisos. Única fuente de verdad de la autorización.
    pub fn can(self, permission: Permission) -> bool {
        use Permission::*;
        match permission {
            TenantRead | CatalogRead | BookingsRead | BookingsWrite => true,
            TenantUpdate | CatalogWrite | ReportsRead | MembersManage | BillingRead => {
                matches!(self, Role::Owner | Role::Admin)
            }
        }
    }
}

/// Usuario autenticado que actúa dentro de su empresa activa.
#[derive(Clone, Debug)]
pub struct TenantCtx {
    pub tenant_id: Uuid,
    pub user_id: Uuid,
    pub role: Role,
    /// Ficha de empleado vinculada a la cuenta, si la hay.
    pub employee_id: Option<Uuid>,
    pub business_type: BusinessType,
}

/// Qué reservas puede ver y gestionar el usuario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookingScope {
    /// Todas las de la empresa (propietario y administradores; en canchas, también recepción).
    All,
    /// Solo las de su ficha de empleado.
    Employee(Uuid),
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

    /// Reservas a las que tiene acceso. Un empleado sin ficha vinculada no gestiona ninguna,
    /// salvo en canchas: allí el rol empleado es recepción y gestiona todas.
    pub fn booking_scope(&self) -> AppResult<BookingScope> {
        match self.role {
            Role::Owner | Role::Admin => Ok(BookingScope::All),
            Role::Employee if self.business_type.uses_courts() => Ok(BookingScope::All),
            Role::Employee => {
                self.employee_id.map(BookingScope::Employee).ok_or(AppError::Forbidden)
            }
        }
    }

    /// ¿Puede modificar el horario y los bloqueos de este empleado? Propietario y
    /// administradores, los de cualquiera; un empleado, solo los suyos.
    /// En canchas, recepción gestiona los horarios y bloqueos de todas las canchas.
    pub fn can_manage_employee_agenda(&self, employee_id: Uuid) -> bool {
        self.role.can(Permission::CatalogWrite)
            || self.business_type.uses_courts()
            || self.employee_id == Some(employee_id)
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
        let business_type = session.business_type.ok_or(AppError::Forbidden)?;
        Ok(Self {
            tenant_id,
            user_id: session.user_id,
            role,
            // En canchas las cuentas no se vinculan a un recurso.
            employee_id: session.employee_id.filter(|_| !business_type.uses_courts()),
            business_type,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(role: Role, employee_id: Option<Uuid>) -> TenantCtx {
        TenantCtx {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role,
            employee_id,
            business_type: BusinessType::Barbershop,
        }
    }

    #[test]
    fn court_front_desk_manages_every_booking_and_court() {
        let court =
            TenantCtx { business_type: BusinessType::SportsCourt, ..ctx(Role::Employee, None) };
        assert_eq!(court.booking_scope().ok(), Some(BookingScope::All));
        assert!(court.can_manage_employee_agenda(Uuid::now_v7()));
        // Pero no toca el catálogo ni el equipo.
        assert!(court.require(Permission::CatalogWrite).is_err());
        assert!(court.require(Permission::MembersManage).is_err());
    }

    #[test]
    fn booking_scope_by_role() {
        let e = Uuid::now_v7();
        assert_eq!(ctx(Role::Owner, None).booking_scope().ok(), Some(BookingScope::All));
        assert_eq!(ctx(Role::Admin, Some(e)).booking_scope().ok(), Some(BookingScope::All));
        assert_eq!(
            ctx(Role::Employee, Some(e)).booking_scope().ok(),
            Some(BookingScope::Employee(e))
        );
        assert!(ctx(Role::Employee, None).booking_scope().is_err(), "empleado sin ficha: nada");
    }

    #[test]
    fn employees_manage_only_their_own_agenda() {
        let (mine, other) = (Uuid::now_v7(), Uuid::now_v7());
        assert!(ctx(Role::Employee, Some(mine)).can_manage_employee_agenda(mine));
        assert!(!ctx(Role::Employee, Some(mine)).can_manage_employee_agenda(other));
        assert!(ctx(Role::Admin, None).can_manage_employee_agenda(other));
    }

    #[test]
    fn permission_matrix() {
        for role in [Role::Owner, Role::Admin, Role::Employee] {
            assert!(role.can(Permission::TenantRead));
            assert!(role.can(Permission::CatalogRead));
            assert!(role.can(Permission::BookingsRead));
            assert!(role.can(Permission::BookingsWrite));
        }
        for write in [
            Permission::TenantUpdate,
            Permission::CatalogWrite,
            Permission::ReportsRead,
            Permission::MembersManage,
            Permission::BillingRead,
        ] {
            assert!(Role::Owner.can(write));
            assert!(Role::Admin.can(write));
            assert!(!Role::Employee.can(write));
        }
    }
}
