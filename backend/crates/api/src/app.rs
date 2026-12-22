//! Construcción del `Router` de Axum con todas las capas transversales.
//!
//! Se separa de `main.rs` para que los tests de integración puedan levantar
//! la aplicación completa sin abrir un puerto TCP.

use axum::{
    Json, Router,
    http::{HeaderName, HeaderValue, Method, StatusCode, header},
    middleware,
    routing::get,
};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};
use utoipa::OpenApi;

use crate::{
    error::AppError,
    modules::{self, auth},
    state::AppState,
};

const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

#[derive(OpenApi)]
#[openapi(
    info(title = "ReservaPro API", version = "0.1.0"),
    paths(
        modules::health::live,
        modules::health::ready,
        auth::handlers::csrf,
        auth::handlers::register,
        auth::handlers::login,
        auth::handlers::logout,
        auth::handlers::me,
        auth::handlers::forgot_password,
        auth::handlers::reset_password,
        auth::handlers::verify_email,
        auth::handlers::resend_verification,
        auth::handlers::change_password,
        auth::handlers::list_sessions,
        auth::handlers::revoke_session,
        auth::handlers::revoke_other_sessions,
        auth::handlers::login_two_factor,
        auth::handlers::two_factor_status,
        auth::handlers::two_factor_setup,
        auth::handlers::two_factor_enable,
        auth::handlers::two_factor_disable,
        auth::handlers::two_factor_recovery_codes,
        auth::handlers::request_email_change,
        auth::handlers::confirm_email_change,
        modules::tenants::handlers::get_current,
        modules::tenants::handlers::update_current,
        modules::billing::handlers::get,
        modules::branches::handlers::list,
        modules::branches::handlers::create,
        modules::branches::handlers::get,
        modules::branches::handlers::update,
        modules::branches::handlers::delete,
        modules::branches::handlers::get_hours,
        modules::branches::handlers::put_hours,
        modules::services::handlers::list,
        modules::services::handlers::create,
        modules::services::handlers::get,
        modules::services::handlers::update,
        modules::services::handlers::delete,
        modules::services::handlers::put_employees,
        modules::services::handlers::get_rates,
        modules::services::handlers::put_rates,
        modules::employees::handlers::list,
        modules::employees::handlers::create,
        modules::employees::handlers::get,
        modules::employees::handlers::update,
        modules::employees::handlers::delete,
        modules::employees::handlers::put_services,
        modules::employees::handlers::get_schedule,
        modules::employees::handlers::put_schedule,
        modules::time_blocks::handlers::list,
        modules::time_blocks::handlers::create,
        modules::time_blocks::handlers::delete,
        modules::availability::handlers::get,
        modules::customers::handlers::list,
        modules::customers::handlers::create,
        modules::customers::handlers::get,
        modules::customers::handlers::update,
        modules::bookings::handlers::list,
        modules::bookings::handlers::create,
        modules::bookings::handlers::get,
        modules::bookings::handlers::reschedule,
        modules::bookings::handlers::change_status,
        modules::series::handlers::preview,
        modules::series::handlers::create,
        modules::series::handlers::list,
        modules::series::handlers::cancel,
        modules::dashboard::summary,
        modules::analytics::occupancy::occupancy,
        modules::analytics::customers::customers,
        modules::analytics::comparison::comparison,
        modules::analytics::export::bookings_csv,
        auth::handlers::tenants,
        auth::handlers::switch_tenant,
        modules::team::handlers::list_members,
        modules::team::handlers::remove_member,
        modules::team::handlers::list_invitations,
        modules::team::handlers::create_invitation,
        modules::team::handlers::revoke_invitation,
        modules::team::handlers::lookup,
        modules::team::handlers::accept,
        modules::public::handlers::profile,
        modules::public::handlers::availability,
        modules::public::handlers::available_days,
        modules::public::handlers::create_booking_public,
        modules::public::handlers::view_booking,
        modules::public::handlers::cancel_booking,
        modules::public::handlers::reschedule_booking,
    ),
    components(schemas(
        modules::health::HealthResponse,
        crate::error::ErrorBody,
        crate::error::ErrorDetail,
        crate::error::FieldError
    ))
)]
pub struct ApiDoc;

pub fn build(state: AppState) -> Router {
    let cors = cors_layer(&state.config.cors_allowed_origins);
    let timeout = state.config.request_timeout;

    // API de negocio versionada. Toda mutación exige el token CSRF.
    let api_v1 = Router::new()
        .merge(auth::router(state.config.trust_proxy_headers))
        .merge(modules::tenants::router())
        .merge(modules::billing::router())
        .merge(modules::branches::router())
        .merge(modules::services::router())
        .merge(modules::employees::router())
        .merge(modules::time_blocks::router())
        .merge(modules::availability::router())
        .merge(modules::customers::router())
        .merge(modules::bookings::router())
        .merge(modules::series::router())
        .merge(modules::dashboard::router())
        .merge(modules::analytics::router())
        .merge(modules::team::router(state.config.trust_proxy_headers))
        .merge(modules::public::router(state.config.trust_proxy_headers))
        .layer(middleware::from_fn(auth::csrf::require_csrf));

    Router::new()
        .nest("/api/v1", api_v1)
        .nest("/health", modules::health::router())
        .route("/api/openapi.json", get(|| async { Json(ApiDoc::openapi()) }))
        .fallback(|| async { AppError::NotFound })
        .with_state(state)
        // Las capas se aplican de abajo hacia arriba: la última añadida es la
        // primera en ver la petición.
        .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, timeout))
        .layer(cors)
        .layer(PropagateRequestIdLayer::new(REQUEST_ID_HEADER))
        .layer(TraceLayer::new_for_http().make_span_with(|req: &axum::http::Request<_>| {
            let request_id =
                req.headers().get(REQUEST_ID_HEADER).and_then(|v| v.to_str().ok()).unwrap_or("-");
            // Solo método, ruta e id: nunca cabeceras (cookies, Authorization).
            tracing::info_span!(
                "http",
                method = %req.method(),
                path = %req.uri().path(),
                request_id = %request_id,
            )
        }))
        .layer(SetRequestIdLayer::new(REQUEST_ID_HEADER, MakeRequestUuid))
}

/// CORS con credenciales (cookies) exige una lista explícita de orígenes.
/// Sin orígenes configurados, no se permite ningún origen cruzado.
fn cors_layer(origins: &[String]) -> CorsLayer {
    let origins: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|o| match HeaderValue::from_str(o) {
            Ok(v) => Some(v),
            Err(_) => {
                tracing::warn!(origin = %o, "origen CORS inválido ignorado");
                None
            }
        })
        .collect();

    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([
            header::CONTENT_TYPE,
            header::ACCEPT,
            HeaderName::from_static("x-csrf-token"),
        ])
        .allow_credentials(true)
}
