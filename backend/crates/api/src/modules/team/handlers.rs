use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use axum_extra::extract::cookie::CookieJar;
use chrono::{Duration, Utc};

use super::{
    dto::{
        AcceptInvitationRequest, CreateInvitationRequest, InvitationPreview, InvitationResponse,
        LookupQuery, MemberResponse,
    },
    repo::{self, NewInvitation},
};
use crate::{
    authz::{Permission, Role, TenantCtx},
    error::{AppError, AppResult, FieldError, is_unique_violation},
    extract::{ApiQuery, IdPath, ValidatedJson},
    mail::Email,
    modules::{
        auth::{
            dto::{MeResponse, normalize_email},
            handlers::device_of,
            password, repo as auth_repo, service as auth_service,
            session::{self, hash_token, new_token},
        },
        billing,
        employees::{handlers::ensure_owned, repo::OwnedTable},
    },
    state::AppState,
};

const INVITATION_TTL_DAYS: i64 = 7;

fn field(field: &str, message: &str) -> AppError {
    AppError::Validation(vec![FieldError { field: field.into(), message: message.into() }])
}

// --- Panel: miembros -----------------------------------------------------------

#[utoipa::path(get, path = "/api/v1/team/members", tag = "team",
    responses((status = 200, body = [MemberResponse]), (status = 403)))]
pub async fn list_members(
    State(s): State<AppState>,
    ctx: TenantCtx,
) -> AppResult<Json<Vec<MemberResponse>>> {
    ctx.require(Permission::MembersManage)?;
    let mut tx = ctx.begin(&s.db).await?;
    let members = repo::members(&mut tx, ctx.tenant_id).await?;
    tx.commit().await?;
    Ok(Json(members))
}

/// Retira a un miembro. El propietario no se puede retirar; un administrador
/// solo puede retirar a empleados; nadie se retira a sí mismo desde aquí.
#[utoipa::path(delete, path = "/api/v1/team/members/{id}", tag = "team",
    responses((status = 204), (status = 403), (status = 404), (status = 409)))]
pub async fn remove_member(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(user_id): IdPath,
) -> AppResult<StatusCode> {
    ctx.require(Permission::MembersManage)?;
    let mut tx = ctx.begin(&s.db).await?;
    let role =
        repo::member_role(&mut tx, ctx.tenant_id, user_id).await?.ok_or(AppError::NotFound)?;
    if user_id == ctx.user_id {
        return Err(AppError::Conflict {
            message: "No puedes retirarte a ti mismo".into(),
            field: None,
        });
    }
    match (ctx.role, role) {
        (_, Role::Owner) => {
            return Err(AppError::Conflict {
                message: "El propietario no se puede retirar".into(),
                field: None,
            });
        }
        (Role::Admin, Role::Admin) => return Err(AppError::Forbidden),
        _ => {}
    }
    repo::remove_member(&mut tx, ctx.tenant_id, user_id).await?;
    tx.commit().await?;
    tracing::info!(tenant_id = %ctx.tenant_id, %user_id, "miembro retirado");
    Ok(StatusCode::NO_CONTENT)
}

// --- Panel: invitaciones -------------------------------------------------------

#[utoipa::path(get, path = "/api/v1/team/invitations", tag = "team",
    responses((status = 200, body = [InvitationResponse]), (status = 403)))]
pub async fn list_invitations(
    State(s): State<AppState>,
    ctx: TenantCtx,
) -> AppResult<Json<Vec<InvitationResponse>>> {
    ctx.require(Permission::MembersManage)?;
    let mut tx = ctx.begin(&s.db).await?;
    let invitations = repo::pending(&mut tx, ctx.tenant_id).await?;
    tx.commit().await?;
    Ok(Json(invitations))
}

#[utoipa::path(post, path = "/api/v1/team/invitations", tag = "team", request_body = CreateInvitationRequest,
    responses((status = 201, body = InvitationResponse), (status = 403), (status = 409), (status = 422)))]
pub async fn create_invitation(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(req): ValidatedJson<CreateInvitationRequest>,
) -> AppResult<(StatusCode, Json<InvitationResponse>)> {
    ctx.require(Permission::MembersManage)?;
    match (ctx.role, req.role) {
        (_, Role::Owner) => return Err(field("role", "No se puede invitar a otro propietario")),
        // Solo el propietario nombra administradores.
        (Role::Admin, Role::Admin) => return Err(AppError::Forbidden),
        _ => {}
    }
    // Las invitaciones salen con el nombre del negocio: antes, quien invita debe
    // demostrar que su email es suyo.
    let mut conn = s.db.acquire().await?;
    let verified = auth_repo::is_email_verified(&mut conn, ctx.user_id).await?;
    drop(conn);
    if !verified {
        return Err(AppError::Conflict {
            message: "Confirma tu email para poder invitar a tu equipo".into(),
            field: None,
        });
    }
    let email = normalize_email(&req.email);
    let mut tx = ctx.begin(&s.db).await?;
    billing::service::ensure_team_accounts(&mut tx, ctx.tenant_id).await?;

    if repo::is_member_email(&mut tx, ctx.tenant_id, &email).await? {
        return Err(AppError::Conflict {
            message: "Ya forma parte del equipo".into(),
            field: Some("email"),
        });
    }
    if req.employee_id.is_some() && ctx.business_type.uses_courts() {
        return Err(field(
            "employee_id",
            "En un negocio de canchas las cuentas no se vinculan a una cancha",
        ));
    }
    if let Some(employee_id) = req.employee_id {
        ensure_owned(
            &mut tx,
            ctx.tenant_id,
            OwnedTable::Employees,
            &mut vec![employee_id],
            "employee_id",
        )
        .await?;
        if repo::employee_is_linked(&mut tx, ctx.tenant_id, employee_id).await? {
            return Err(field("employee_id", "Este empleado ya tiene una cuenta vinculada"));
        }
    }

    let (token, token_hash) = new_token()?;
    let id = repo::insert(
        &mut tx,
        ctx.tenant_id,
        NewInvitation {
            email: &email,
            role: req.role,
            employee_id: req.employee_id,
            token_hash: &token_hash,
            invited_by: ctx.user_id,
            expires_at: Utc::now() + Duration::days(INVITATION_TTL_DAYS),
        },
    )
    .await
    .map_err(|e| {
        if is_unique_violation(&e, "invitations_pending_email_key") {
            AppError::Conflict {
                message: "Ya hay una invitación pendiente para este email".into(),
                field: Some("email"),
            }
        } else {
            e.into()
        }
    })?;
    let invitation =
        repo::find_pending(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    let business: String = sqlx::query_scalar("SELECT name FROM tenants WHERE id = $1")
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;

    let role = if req.role == Role::Admin { "administrador" } else { "empleado" };
    s.mailer.send_in_background(Email {
        to: email,
        subject: format!("Te han invitado a {business} en ReservaPro"),
        text: format!(
            "Te han invitado a unirte a {business} como {role}.\n\n\
             Acepta la invitación (válida {INVITATION_TTL_DAYS} días):\n{url}/invitacion?token={token}\n\n\
             Si no esperabas esta invitación, ignora este mensaje.",
            url = s.config.app_public_url,
        ),
    });
    tracing::info!(tenant_id = %ctx.tenant_id, invitation_id = %id, "invitación enviada");
    Ok((StatusCode::CREATED, Json(invitation)))
}

#[utoipa::path(delete, path = "/api/v1/team/invitations/{id}", tag = "team",
    responses((status = 204), (status = 403), (status = 404)))]
pub async fn revoke_invitation(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<StatusCode> {
    ctx.require(Permission::MembersManage)?;
    let mut tx = ctx.begin(&s.db).await?;
    if !repo::revoke(&mut tx, ctx.tenant_id, id).await? {
        return Err(AppError::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// --- Público: abrir y aceptar la invitación --------------------------------------

fn invalid_invitation() -> AppError {
    AppError::BadRequest("La invitación no es válida o ha caducado".into())
}

#[utoipa::path(get, path = "/api/v1/invitations/lookup", tag = "team", params(LookupQuery),
    responses((status = 200, body = InvitationPreview), (status = 400)))]
pub async fn lookup(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<LookupQuery>,
) -> AppResult<Json<InvitationPreview>> {
    let mut conn = s.db.acquire().await?;
    let preview =
        repo::preview(&mut conn, &hash_token(&q.token)).await?.ok_or_else(invalid_invitation)?;
    Ok(Json(preview))
}

/// Acepta la invitación: crea la cuenta (o verifica la contraseña de la
/// existente), une a la empresa, vincula la ficha de empleado e inicia sesión.
#[utoipa::path(post, path = "/api/v1/invitations/accept", tag = "team", request_body = AcceptInvitationRequest,
    responses((status = 200, body = MeResponse), (status = 400), (status = 401), (status = 422), (status = 429)))]
pub async fn accept(
    State(s): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    ValidatedJson(req): ValidatedJson<AcceptInvitationRequest>,
) -> AppResult<(CookieJar, Json<MeResponse>)> {
    let mut tx = s.db.begin().await?;
    let invitation = repo::valid_by_token(&mut tx, &hash_token(&req.token))
        .await?
        .ok_or_else(invalid_invitation)?;
    // Invitación enviada durante la prueba y aceptada cuando la empresa ya es Free.
    if !billing::service::effective_plan(&mut tx, invitation.tenant_id)
        .await?
        .limits()
        .team_accounts
    {
        return Err(AppError::Conflict {
            message: "Este negocio no puede añadir cuentas de equipo con su plan actual".into(),
            field: None,
        });
    }

    let user_id = match auth_repo::find_credentials(&mut tx, &invitation.email).await? {
        // Cuenta existente: debe demostrar que es suya.
        Some(creds) => {
            if !password::verify(req.password.clone(), creds.password_hash).await? {
                return Err(AppError::InvalidCredentials);
            }
            creds.id
        }
        // Cuenta nueva: nombre y contraseña segura.
        None => {
            let full_name = req.full_name.as_deref().map(str::trim).filter(|n| !n.is_empty());
            let Some(full_name) = full_name else {
                return Err(field("full_name", "Indica tu nombre"));
            };
            if !(8..=128).contains(&req.password.chars().count()) {
                return Err(field("password", "La contraseña debe tener entre 8 y 128 caracteres"));
            }
            let hash = password::hash(req.password.clone()).await?;
            auth_repo::insert_user(&mut tx, &invitation.email, &hash, full_name).await?
        }
    };

    repo::add_membership(&mut tx, invitation.tenant_id, user_id, invitation.role).await?;
    if let Some(employee_id) = invitation.employee_id {
        repo::link_employee(&mut tx, invitation.tenant_id, employee_id, user_id).await.map_err(
            |e| {
                if is_unique_violation(&e, "employees_tenant_user_key") {
                    AppError::Conflict {
                        message:
                            "Tu cuenta ya está vinculada a otra ficha de empleado en este negocio"
                                .into(),
                        field: None,
                    }
                } else {
                    e.into()
                }
            },
        )?;
    }
    repo::mark_accepted(&mut tx, invitation.tenant_id, invitation.id).await?;
    // La invitación llegó a su buzón: el email queda verificado.
    auth_repo::mark_email_verified(&mut tx, user_id).await?;
    let token =
        session::create(&mut tx, user_id, Some(invitation.tenant_id), &device_of(&headers)).await?;
    tx.commit().await?;
    tracing::info!(tenant_id = %invitation.tenant_id, %user_id, "invitación aceptada");

    let me = auth_service::me(&s.db, user_id, Some(invitation.tenant_id)).await?;
    Ok((jar.add(session::session_cookie(token, s.config.cookie_secure)), Json(me)))
}
