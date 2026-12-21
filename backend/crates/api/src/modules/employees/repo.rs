//! SQL de empleados y de la relación empleado ↔ servicio.
//! Siempre dentro de `TenantCtx::begin` (RLS) y filtrando por `tenant_id`.

use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::{CreateEmployeeRequest, EmployeeResponse, UpdateEmployeeRequest};

const SELECT: &str = "
    SELECT e.id, e.branch_id, e.user_id, e.display_name, e.email::text AS email, e.phone, e.is_active,
           e.created_at, e.updated_at,
           COALESCE(array_agg(es.service_id ORDER BY es.service_id)
                    FILTER (WHERE es.service_id IS NOT NULL), '{}') AS service_ids
    FROM employees e
    LEFT JOIN employee_services es ON es.tenant_id = e.tenant_id AND es.employee_id = e.id
    WHERE e.tenant_id = $1";

pub async fn list(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<Vec<EmployeeResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} GROUP BY e.id ORDER BY lower(e.display_name), e.id"
    )))
    .bind(tenant_id)
    .fetch_all(conn)
    .await
}

pub async fn find(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<EmployeeResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} AND e.id = $2 GROUP BY e.id")))
        .bind(tenant_id)
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    req: &CreateEmployeeRequest,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO employees (tenant_id, branch_id, display_name, email, phone, is_active)
         VALUES ($1, $2, btrim($3), NULLIF(lower(btrim($4)), ''), NULLIF(btrim($5), ''), $6)
         RETURNING id",
    )
    .bind(tenant_id)
    .bind(req.branch_id)
    .bind(&req.display_name)
    .bind(req.email.as_deref())
    .bind(req.phone.as_deref())
    .bind(req.is_active)
    .fetch_one(conn)
    .await
}

pub async fn update(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    req: &UpdateEmployeeRequest,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE employees SET
             branch_id = COALESCE($3, branch_id),
             display_name = COALESCE(btrim($4), display_name),
             email = CASE WHEN $5::text IS NULL THEN email ELSE NULLIF(lower(btrim($5)), '') END,
             phone = CASE WHEN $6::text IS NULL THEN phone ELSE NULLIF(btrim($6), '') END,
             is_active = COALESCE($7, is_active)
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(req.branch_id)
    .bind(req.display_name.as_deref())
    .bind(req.email.as_deref())
    .bind(req.phone.as_deref())
    .bind(req.is_active)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn delete(conn: &mut PgConnection, tenant_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM employees WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() == 1)
}

/// Cuántos de `ids` existen en `table` para esta empresa. Sirve para rechazar
/// con 422 ids inexistentes o de otra empresa antes de escribir.
pub async fn count_existing(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    table: OwnedTable,
    ids: &[Uuid],
) -> sqlx::Result<usize> {
    let sql = match table {
        OwnedTable::Branches => {
            "SELECT count(*) FROM branches WHERE tenant_id = $1 AND id = ANY($2)"
        }
        OwnedTable::Services => {
            "SELECT count(*) FROM services WHERE tenant_id = $1 AND id = ANY($2)"
        }
        OwnedTable::Employees => {
            "SELECT count(*) FROM employees WHERE tenant_id = $1 AND id = ANY($2)"
        }
        OwnedTable::Customers => {
            "SELECT count(*) FROM customers WHERE tenant_id = $1 AND id = ANY($2)"
        }
    };
    let n: i64 = sqlx::query_scalar(sql).bind(tenant_id).bind(ids).fetch_one(conn).await?;
    Ok(usize::try_from(n).unwrap_or(0))
}

#[derive(Clone, Copy)]
pub enum OwnedTable {
    Branches,
    Services,
    Employees,
    Customers,
}

/// Sustituye los servicios de un empleado.
pub async fn replace_services_of_employee(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    employee_id: Uuid,
    service_ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM employee_services WHERE tenant_id = $1 AND employee_id = $2")
        .bind(tenant_id)
        .bind(employee_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO employee_services (tenant_id, employee_id, service_id)
         SELECT $1, $2, s FROM unnest($3::uuid[]) AS s ON CONFLICT DO NOTHING",
    )
    .bind(tenant_id)
    .bind(employee_id)
    .bind(service_ids)
    .execute(conn)
    .await?;
    Ok(())
}

/// Sustituye los empleados que realizan un servicio.
pub async fn replace_employees_of_service(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    service_id: Uuid,
    employee_ids: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM employee_services WHERE tenant_id = $1 AND service_id = $2")
        .bind(tenant_id)
        .bind(service_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO employee_services (tenant_id, employee_id, service_id)
         SELECT $1, e, $2 FROM unnest($3::uuid[]) AS e ON CONFLICT DO NOTHING",
    )
    .bind(tenant_id)
    .bind(service_id)
    .bind(employee_ids)
    .execute(conn)
    .await?;
    Ok(())
}
