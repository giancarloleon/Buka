//! SQL de clientes. Siempre dentro de `TenantCtx::begin` (RLS).

use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::{CreateCustomerRequest, CustomerResponse, UpdateCustomerRequest};

const SELECT: &str = "
    SELECT c.id, c.full_name, c.email::text AS email, c.phone, c.notes, c.created_at, c.updated_at,
           count(b.id) AS bookings_count, max(b.starts_at) AS last_booking_at
    FROM customers c
    LEFT JOIN bookings b ON b.tenant_id = c.tenant_id AND b.customer_id = c.id
    WHERE c.tenant_id = $1";

/// Como mucho 200 resultados: para más, se afina la búsqueda.
pub async fn list(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    q: Option<&str>,
) -> sqlx::Result<Vec<CustomerResponse>> {
    // Comodines de LIKE escapados: buscar "50%" busca literalmente "50%".
    let pattern = q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")));
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} AND ($2::text IS NULL OR c.full_name ILIKE $2 OR c.email::text ILIKE $2 OR c.phone ILIKE $2)
         GROUP BY c.id ORDER BY lower(c.full_name), c.id LIMIT 200"
    )))
    .bind(tenant_id)
    .bind(pattern)
    .fetch_all(conn)
    .await
}

pub async fn find(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<CustomerResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} AND c.id = $2 GROUP BY c.id")))
        .bind(tenant_id)
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    req: &CreateCustomerRequest,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO customers (tenant_id, full_name, email, phone, notes)
         VALUES ($1, btrim($2), NULLIF(lower(btrim($3)), ''), NULLIF(btrim($4), ''), NULLIF(btrim($5), ''))
         RETURNING id",
    )
    .bind(tenant_id)
    .bind(&req.full_name)
    .bind(req.email.as_deref())
    .bind(req.phone.as_deref())
    .bind(req.notes.as_deref())
    .fetch_one(conn)
    .await
}

pub async fn update(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    req: &UpdateCustomerRequest,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE customers SET
             full_name = COALESCE(btrim($3), full_name),
             email = CASE WHEN $4::text IS NULL THEN email ELSE NULLIF(lower(btrim($4)), '') END,
             phone = CASE WHEN $5::text IS NULL THEN phone ELSE NULLIF(btrim($5), '') END,
             notes = CASE WHEN $6::text IS NULL THEN notes ELSE NULLIF(btrim($6), '') END
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(req.full_name.as_deref())
    .bind(req.email.as_deref())
    .bind(req.phone.as_deref())
    .bind(req.notes.as_deref())
    .execute(conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// Cliente con el mismo email **y** teléfono (ambos obligatorios para coincidir).
/// Lo usa la página pública para no duplicar fichas sin permitir que alguien
/// añada reservas a la ficha de otro conociendo solo uno de los dos datos.
pub async fn find_by_contact(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    req: &CreateCustomerRequest,
) -> sqlx::Result<Option<Uuid>> {
    let email = req.email.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let phone = req.phone.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let (Some(email), Some(phone)) = (email, phone) else {
        return Ok(None);
    };
    sqlx::query_scalar(
        "SELECT id FROM customers WHERE tenant_id = $1 AND email = $2 AND phone = $3
         ORDER BY created_at LIMIT 1",
    )
    .bind(tenant_id)
    .bind(email)
    .bind(phone)
    .fetch_optional(conn)
    .await
}
