//! Capa HTTP de autenticación: cookies, códigos de estado y documentación OpenAPI.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
};
use axum_extra::extract::cookie::CookieJar;

use super::{
    device,
    dto::{
        ChangeEmailRequest, ChangePasswordRequest, ConfirmEmailChangeRequest, CsrfResponse,
        ForgotPasswordRequest, LoginRequest, LoginResponse, MeResponse, MembershipSummary,
        MessageResponse, PasswordAndCode, PasswordConfirmation, RecoveryCodes, RegisterRequest,
        ResetPasswordRequest, SessionDto, SwitchTenantRequest, TwoFactorCodeRequest,
        TwoFactorRequired, TwoFactorSetup, TwoFactorStatus, VerifyEmailRequest,
    },
    repo, service,
    session::{self, AuthSession, CHALLENGE_COOKIE, CSRF_COOKIE, SESSION_COOKIE},
    two_factor,
};
use crate::{
    error::{AppError, AppResult},
    extract::{IdPath, ValidatedJson},
    state::AppState,
};

/// Resumen del dispositivo para la sesión nueva (no se guarda la cabecera entera).
pub fn device_of(headers: &HeaderMap) -> String {
    device::describe(headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()))
}

/// Devuelve el token CSRF (y lo crea si no existe). El frontend lo llama al
/// arrancar y lo envía en la cabecera `X-CSRF-Token` de cada mutación.
#[utoipa::path(get, path = "/api/v1/auth/csrf", tag = "auth",
    responses((status = 200, body = CsrfResponse)))]
pub async fn csrf(
    State(state): State<AppState>,
    jar: CookieJar,
) -> AppResult<(CookieJar, Json<CsrfResponse>)> {
    if let Some(existing) =
        jar.get(CSRF_COOKIE).map(|c| c.value().to_string()).filter(|v| !v.is_empty())
    {
        return Ok((jar, Json(CsrfResponse { csrf_token: existing })));
    }
    let (token, _) = session::new_token()?;
    let jar = jar.add(session::csrf_cookie(token.clone(), state.config.cookie_secure));
    Ok((jar, Json(CsrfResponse { csrf_token: token })))
}

#[utoipa::path(post, path = "/api/v1/auth/register", tag = "auth",
    request_body = RegisterRequest,
    responses(
        (status = 201, body = MeResponse),
        (status = 409, description = "Email o dirección ya en uso", body = crate::error::ErrorBody),
        (status = 422, body = crate::error::ErrorBody),
        (status = 429, body = crate::error::ErrorBody)
    ))]
pub async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    ValidatedJson(req): ValidatedJson<RegisterRequest>,
) -> AppResult<(StatusCode, CookieJar, Json<MeResponse>)> {
    let new = service::register(
        &state.db,
        &state.mailer,
        &state.config.app_public_url,
        req,
        &device_of(&headers),
        state.config.billing.trial_days,
    )
    .await?;
    let (jar, me) = start_session(&state, jar, new).await?;
    Ok((StatusCode::CREATED, jar, Json(me)))
}

/// Con 2FA activa, una contraseña correcta todavía no abre sesión: responde
/// `{ "two_factor_required": true }` y pone la cookie `rp_2fa` para el segundo paso.
#[utoipa::path(post, path = "/api/v1/auth/login", tag = "auth",
    request_body = LoginRequest,
    responses(
        (status = 200, body = LoginResponse),
        (status = 401, description = "Credenciales incorrectas", body = crate::error::ErrorBody),
        (status = 429, body = crate::error::ErrorBody)
    ))]
pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    ValidatedJson(req): ValidatedJson<LoginRequest>,
) -> AppResult<(CookieJar, Json<LoginResponse>)> {
    match service::login(&state.db, req, &device_of(&headers)).await? {
        service::LoginOutcome::Session(new) => {
            let (jar, me) = start_session(&state, jar, new).await?;
            Ok((jar, Json(LoginResponse::Session(me))))
        }
        service::LoginOutcome::TwoFactorRequired { challenge_token } => {
            let jar =
                jar.add(session::challenge_cookie(challenge_token, state.config.cookie_secure));
            Ok((
                jar,
                Json(LoginResponse::TwoFactor(TwoFactorRequired { two_factor_required: true })),
            ))
        }
    }
}

/// Segundo paso del login: código de la app (6 dígitos) o uno de recuperación.
/// Tras 5 códigos incorrectos hay que volver a introducir la contraseña.
#[utoipa::path(post, path = "/api/v1/auth/login/2fa", tag = "auth",
    request_body = TwoFactorCodeRequest,
    responses(
        (status = 200, body = MeResponse),
        (status = 400, description = "Login caducado o demasiados intentos: volver a la contraseña", body = crate::error::ErrorBody),
        (status = 422, description = "Código incorrecto", body = crate::error::ErrorBody),
        (status = 429, body = crate::error::ErrorBody)
    ))]
pub async fn login_two_factor(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    ValidatedJson(req): ValidatedJson<TwoFactorCodeRequest>,
) -> AppResult<(CookieJar, Json<MeResponse>)> {
    let challenge = jar.get(CHALLENGE_COOKIE).map(|c| c.value().to_string());
    let new = two_factor::complete_login(
        &state.db,
        &state.config.totp_key.0,
        challenge.as_deref(),
        &req.code,
        &device_of(&headers),
    )
    .await?;
    let jar = jar.remove(session::removal_cookie(CHALLENGE_COOKIE));
    let (jar, me) = start_session(&state, jar, new).await?;
    Ok((jar, Json(me)))
}

/// Idempotente: sin sesión válida también responde 204 y limpia la cookie.
#[utoipa::path(post, path = "/api/v1/auth/logout", tag = "auth",
    responses((status = 204, description = "Sesión cerrada")))]
pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> AppResult<(StatusCode, CookieJar)> {
    if let Some(token) = jar.get(SESSION_COOKIE).map(|c| c.value().to_string()) {
        let mut conn = state.db.acquire().await?;
        session::revoke_by_token(&mut conn, &token).await?;
    }
    Ok((StatusCode::NO_CONTENT, jar.remove(session::removal_cookie(SESSION_COOKIE))))
}

#[utoipa::path(get, path = "/api/v1/auth/me", tag = "auth",
    responses(
        (status = 200, body = MeResponse),
        (status = 401, body = crate::error::ErrorBody)
    ))]
pub async fn me(State(state): State<AppState>, auth: AuthSession) -> AppResult<Json<MeResponse>> {
    let tenant_id = auth.tenant.map(|(id, _)| id);
    Ok(Json(service::me(&state.db, auth.user_id, tenant_id).await?))
}

#[utoipa::path(post, path = "/api/v1/auth/password/forgot", tag = "auth",
    request_body = ForgotPasswordRequest,
    responses((status = 202, body = MessageResponse), (status = 429, body = crate::error::ErrorBody)))]
pub async fn forgot_password(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<ForgotPasswordRequest>,
) -> AppResult<(StatusCode, Json<MessageResponse>)> {
    service::forgot_password(&state.db, &state.mailer, &state.config.app_public_url, req).await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(MessageResponse {
            message:
                "Si el email está registrado, recibirás un enlace para restablecer la contraseña"
                    .into(),
        }),
    ))
}

#[utoipa::path(post, path = "/api/v1/auth/password/reset", tag = "auth",
    request_body = ResetPasswordRequest,
    responses(
        (status = 204, description = "Contraseña cambiada; todas las sesiones se cierran"),
        (status = 400, description = "Enlace inválido o caducado", body = crate::error::ErrorBody),
        (status = 422, body = crate::error::ErrorBody)
    ))]
pub async fn reset_password(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<ResetPasswordRequest>,
) -> AppResult<StatusCode> {
    service::reset_password(&state.db, req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pone la cookie de sesión y devuelve el perfil para que el frontend no
/// necesite otra petición a `/me`.
async fn start_session(
    state: &AppState,
    jar: CookieJar,
    new: service::NewSession,
) -> AppResult<(CookieJar, MeResponse)> {
    let me = service::me(&state.db, new.user_id, new.tenant_id).await?;
    let jar = jar.add(session::session_cookie(new.token, state.config.cookie_secure));
    Ok((jar, me))
}

/// Empresas a las que pertenece el usuario.
#[utoipa::path(get, path = "/api/v1/auth/tenants", tag = "auth",
    responses((status = 200, body = [MembershipSummary]), (status = 401)))]
pub async fn tenants(
    State(state): State<AppState>,
    auth: AuthSession,
) -> AppResult<Json<Vec<MembershipSummary>>> {
    let mut conn = state.db.acquire().await?;
    Ok(Json(repo::memberships_of(&mut conn, auth.user_id).await?))
}

/// Cambia la empresa activa de la sesión.
#[utoipa::path(post, path = "/api/v1/auth/switch-tenant", tag = "auth", request_body = SwitchTenantRequest,
    responses((status = 200, body = MeResponse), (status = 401), (status = 404)))]
pub async fn switch_tenant(
    State(state): State<AppState>,
    auth: AuthSession,
    ValidatedJson(req): ValidatedJson<SwitchTenantRequest>,
) -> AppResult<Json<MeResponse>> {
    let mut conn = state.db.acquire().await?;
    // No pertenecer a la empresa se responde como si no existiera.
    if !repo::switch_session_tenant(&mut conn, auth.session_id, auth.user_id, req.tenant_id).await?
    {
        return Err(crate::error::AppError::NotFound);
    }
    drop(conn);
    Ok(Json(service::me(&state.db, auth.user_id, Some(req.tenant_id)).await?))
}

// --- Verificación de email ------------------------------------------------

/// Confirma el email con el token del correo. No requiere sesión.
#[utoipa::path(post, path = "/api/v1/auth/email/verify", tag = "auth", request_body = VerifyEmailRequest,
    responses(
        (status = 204, description = "Email verificado"),
        (status = 400, description = "Enlace inválido, usado o caducado", body = crate::error::ErrorBody),
        (status = 429, body = crate::error::ErrorBody)
    ))]
pub async fn verify_email(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<VerifyEmailRequest>,
) -> AppResult<StatusCode> {
    service::verify_email(&state.db, &req.token).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reenvía el enlace de verificación al email de la cuenta.
#[utoipa::path(post, path = "/api/v1/auth/email/resend", tag = "auth",
    responses((status = 202, body = MessageResponse), (status = 401), (status = 429)))]
pub async fn resend_verification(
    State(state): State<AppState>,
    auth: AuthSession,
) -> AppResult<(StatusCode, Json<MessageResponse>)> {
    service::resend_verification(
        &state.db,
        &state.mailer,
        &state.config.app_public_url,
        auth.user_id,
    )
    .await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(MessageResponse { message: "Te hemos enviado un enlace nuevo".into() }),
    ))
}

// --- Contraseña y sesiones ----------------------------------------------------

/// Cambia la contraseña. Las demás sesiones se cierran; esta sigue abierta.
#[utoipa::path(post, path = "/api/v1/auth/password/change", tag = "auth", request_body = ChangePasswordRequest,
    responses(
        (status = 204, description = "Contraseña cambiada"),
        (status = 401),
        (status = 422, description = "Contraseña actual incorrecta o nueva no válida", body = crate::error::ErrorBody),
        (status = 429)
    ))]
pub async fn change_password(
    State(state): State<AppState>,
    auth: AuthSession,
    ValidatedJson(req): ValidatedJson<ChangePasswordRequest>,
) -> AppResult<StatusCode> {
    service::change_password(&state.db, auth.user_id, auth.session_id, req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sesiones abiertas del usuario (la actual, primero).
#[utoipa::path(get, path = "/api/v1/auth/sessions", tag = "auth",
    responses((status = 200, body = [SessionDto]), (status = 401)))]
pub async fn list_sessions(
    State(state): State<AppState>,
    auth: AuthSession,
) -> AppResult<Json<Vec<SessionDto>>> {
    let mut conn = state.db.acquire().await?;
    Ok(Json(repo::active_sessions(&mut conn, auth.user_id, auth.session_id).await?))
}

/// Cierra otra sesión del usuario. Una sesión ajena responde como si no existiera.
#[utoipa::path(delete, path = "/api/v1/auth/sessions/{id}", tag = "auth",
    responses(
        (status = 204),
        (status = 401),
        (status = 404),
        (status = 409, description = "Es la sesión actual: usa cerrar sesión", body = crate::error::ErrorBody)
    ))]
pub async fn revoke_session(
    State(state): State<AppState>,
    auth: AuthSession,
    IdPath(id): IdPath,
) -> AppResult<StatusCode> {
    if id == auth.session_id {
        return Err(AppError::Conflict {
            message: "Para cerrar esta sesión usa «Cerrar sesión»".into(),
            field: None,
        });
    }
    let mut conn = state.db.acquire().await?;
    if !repo::revoke_session(&mut conn, auth.user_id, id).await? {
        return Err(AppError::NotFound);
    }
    tracing::info!(user_id = %auth.user_id, session_id = %id, "sesión cerrada desde otra");
    Ok(StatusCode::NO_CONTENT)
}

/// Cierra todas las sesiones del usuario menos la actual.
#[utoipa::path(post, path = "/api/v1/auth/sessions/revoke-others", tag = "auth",
    responses((status = 204), (status = 401)))]
pub async fn revoke_other_sessions(
    State(state): State<AppState>,
    auth: AuthSession,
) -> AppResult<StatusCode> {
    let mut conn = state.db.acquire().await?;
    let closed = repo::revoke_other_sessions(&mut conn, auth.user_id, auth.session_id).await?;
    tracing::info!(user_id = %auth.user_id, closed_sessions = closed, "otras sesiones cerradas");
    Ok(StatusCode::NO_CONTENT)
}

// --- Verificación en dos pasos -----------------------------------------------------

#[utoipa::path(get, path = "/api/v1/auth/2fa", tag = "auth",
    responses((status = 200, body = TwoFactorStatus), (status = 401)))]
pub async fn two_factor_status(
    State(state): State<AppState>,
    auth: AuthSession,
) -> AppResult<Json<TwoFactorStatus>> {
    Ok(Json(two_factor::status(&state.db, auth.user_id).await?))
}

/// Empieza a activar la 2FA: devuelve el secreto para la app de autenticación.
#[utoipa::path(post, path = "/api/v1/auth/2fa/setup", tag = "auth", request_body = PasswordConfirmation,
    responses(
        (status = 200, body = TwoFactorSetup),
        (status = 401),
        (status = 409, description = "Ya está activada", body = crate::error::ErrorBody),
        (status = 422, description = "Contraseña incorrecta", body = crate::error::ErrorBody),
        (status = 429)
    ))]
pub async fn two_factor_setup(
    State(state): State<AppState>,
    auth: AuthSession,
    ValidatedJson(req): ValidatedJson<PasswordConfirmation>,
) -> AppResult<Json<TwoFactorSetup>> {
    let setup =
        two_factor::setup(&state.db, &state.config.totp_key.0, auth.user_id, req.password).await?;
    Ok(Json(setup))
}

/// Confirma la activación con el primer código. Devuelve los códigos de recuperación
/// (solo esta vez) y cierra las demás sesiones.
#[utoipa::path(post, path = "/api/v1/auth/2fa/enable", tag = "auth", request_body = TwoFactorCodeRequest,
    responses(
        (status = 200, body = RecoveryCodes),
        (status = 401),
        (status = 409, description = "Ya activada o sin activación en curso", body = crate::error::ErrorBody),
        (status = 422, description = "Código incorrecto", body = crate::error::ErrorBody),
        (status = 429)
    ))]
pub async fn two_factor_enable(
    State(state): State<AppState>,
    auth: AuthSession,
    ValidatedJson(req): ValidatedJson<TwoFactorCodeRequest>,
) -> AppResult<Json<RecoveryCodes>> {
    let codes = two_factor::enable(
        &state.db,
        &state.mailer,
        &state.config.totp_key.0,
        auth.user_id,
        auth.session_id,
        &req.code,
    )
    .await?;
    Ok(Json(codes))
}

#[utoipa::path(post, path = "/api/v1/auth/2fa/disable", tag = "auth", request_body = PasswordAndCode,
    responses(
        (status = 204, description = "2FA desactivada"),
        (status = 401),
        (status = 409, description = "No estaba activada", body = crate::error::ErrorBody),
        (status = 422, description = "Contraseña o código incorrectos", body = crate::error::ErrorBody),
        (status = 429)
    ))]
pub async fn two_factor_disable(
    State(state): State<AppState>,
    auth: AuthSession,
    ValidatedJson(req): ValidatedJson<PasswordAndCode>,
) -> AppResult<StatusCode> {
    two_factor::disable(&state.db, &state.mailer, &state.config.totp_key.0, auth.user_id, req)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Genera diez códigos de recuperación nuevos; los anteriores dejan de valer.
#[utoipa::path(post, path = "/api/v1/auth/2fa/recovery-codes", tag = "auth", request_body = PasswordAndCode,
    responses(
        (status = 200, body = RecoveryCodes),
        (status = 401),
        (status = 409, description = "La 2FA no está activada", body = crate::error::ErrorBody),
        (status = 422, description = "Contraseña o código incorrectos", body = crate::error::ErrorBody),
        (status = 429)
    ))]
pub async fn two_factor_recovery_codes(
    State(state): State<AppState>,
    auth: AuthSession,
    ValidatedJson(req): ValidatedJson<PasswordAndCode>,
) -> AppResult<Json<RecoveryCodes>> {
    let codes = two_factor::regenerate_recovery_codes(
        &state.db,
        &state.config.totp_key.0,
        auth.user_id,
        req,
    )
    .await?;
    Ok(Json(codes))
}

// --- Cambio de email ---------------------------------------------------------------

/// Pide cambiar el email de la cuenta. Envía un enlace al email nuevo y un aviso al actual.
#[utoipa::path(post, path = "/api/v1/auth/email/change", tag = "auth", request_body = ChangeEmailRequest,
    responses(
        (status = 202, body = MessageResponse),
        (status = 401),
        (status = 409, description = "El email ya lo usa otra cuenta", body = crate::error::ErrorBody),
        (status = 422, description = "Contraseña incorrecta o email no válido", body = crate::error::ErrorBody),
        (status = 429)
    ))]
pub async fn request_email_change(
    State(state): State<AppState>,
    auth: AuthSession,
    ValidatedJson(req): ValidatedJson<ChangeEmailRequest>,
) -> AppResult<(StatusCode, Json<MessageResponse>)> {
    service::request_email_change(
        &state.db,
        &state.mailer,
        &state.config.app_public_url,
        auth.user_id,
        req,
    )
    .await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(MessageResponse {
            message: "Te hemos enviado un enlace al email nuevo para confirmarlo".into(),
        }),
    ))
}

/// Confirma el email nuevo con el token del correo. No requiere sesión; cierra las
/// sesiones de la cuenta salvo la de este navegador.
#[utoipa::path(post, path = "/api/v1/auth/email/change/confirm", tag = "auth",
    request_body = ConfirmEmailChangeRequest,
    responses(
        (status = 204, description = "Email cambiado"),
        (status = 400, description = "Enlace inválido, usado o caducado", body = crate::error::ErrorBody),
        (status = 409, description = "El email ya lo usa otra cuenta", body = crate::error::ErrorBody),
        (status = 429)
    ))]
pub async fn confirm_email_change(
    State(state): State<AppState>,
    jar: CookieJar,
    ValidatedJson(req): ValidatedJson<ConfirmEmailChangeRequest>,
) -> AppResult<StatusCode> {
    let current = jar.get(SESSION_COOKIE).map(|c| c.value().to_string());
    service::confirm_email_change(&state.db, &req.token, current.as_deref()).await?;
    Ok(StatusCode::NO_CONTENT)
}
