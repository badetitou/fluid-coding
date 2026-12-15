use std::path::{Path, PathBuf};

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request},
    http::header::{CACHE_CONTROL, HeaderValue},
    middleware,
    response::Response,
    routing::post,
};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing::info;

mod agents;
mod ai_review;
mod analysis_plugins;
#[cfg(test)]
mod analysis_plugins_tests;
mod app_state;
mod autowork;
mod autowork_stacked;
mod chat_history;
mod chat_sessions;
mod chat_turn_measure;
mod demo;
mod error;
mod forge;
mod inspect_service;
mod marketplace;
mod model_service;
mod pairing;
mod plugin_registry;
mod prices;
mod process_path;
mod process_plugin;
mod process_spawn;
mod projects;
mod refactorings_plugin;
mod review;
mod routes;
mod security;
mod session_traces;
mod settings;
mod setup;
mod structure_service;
#[cfg(test)]
mod structure_service_tests;
mod tags;
mod tags_map_service;
#[cfg(test)]
mod tags_map_service_tests;
mod telemetry;
mod time;
mod verify;
mod wasm_plugin;
mod workspace;
#[cfg(test)]
mod workspace_plugin_tests;

#[cfg(test)]
mod security_tests;
#[cfg(test)]
mod session_traces_tests;
#[cfg(test)]
mod workspace_tests;

pub(crate) use app_state::AppState;
pub(crate) use projects::{CreateProjectRequest, ProjectPatch, ProjectRegistry, RegistryError};

/// `port` is the loopback port the listener is bound to; it defines the allowed Host and Origin.
pub fn demo_app(port: u16) -> Result<Router, serde_json::Error> {
    let state = AppState::try_new()?;
    autowork::settle_interrupted_turns(&state);
    autowork::spawn(state.clone());
    spawn_model(state.clone());
    Ok(secured_app(state, security::Policy::from_env(port)))
}

/// Builds the Model in the background; the server answers requests while it runs.
fn spawn_model(state: AppState) {
    tokio::spawn(async move { model_service::start(&state).await });
}

fn secured_app(state: AppState, policy: security::Policy) -> Router {
    security::secure(app(state), policy)
}

/// Which listener a request came in on; handlers that must stay on this computer read it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Surface {
    Loopback,
    Lan,
}

fn app(state: AppState) -> Router {
    build(state, Surface::Loopback)
}

/// The router of the opt-in pairing listener (ADR-0049): same API and assets, but every API call
/// needs a paired device, pairing management is absent and the Host must be the LAN address.
pub(crate) fn lan_app(state: AppState, origin: &str) -> Router {
    let service = state.inner.pairing.clone();
    let guarded = build(state, Surface::Lan).layer(middleware::from_fn_with_state(
        service,
        pairing::require_device,
    ));
    security::secure(guarded, security::Policy::for_origin(origin))
}

fn build(state: AppState, surface: Surface) -> Router {
    let pairing = match surface {
        Surface::Loopback => pairing::manage_routes(state.clone()),
        Surface::Lan => pairing::lan_routes(state.clone()),
    };
    let api = routes::api(state.clone()).merge(pairing);
    let telemetry = if surface == Surface::Loopback {
        Router::new()
            .route(
                "/_telemetry/v1/traces",
                post(telemetry::ingest).layer(DefaultBodyLimit::max(telemetry::MAX_OTLP_BYTES + 1)),
            )
            .with_state(state)
    } else {
        Router::new()
    };

    let mut app = Router::new()
        .nest("/api", api)
        .merge(telemetry)
        .layer(axum::Extension(surface))
        .layer(TraceLayer::new_for_http());
    if let Some(dist) = web_dist() {
        info!(dist = %dist.display(), "serving web assets");
        app = app.fallback_service(static_files(&dist));
    }
    app
}

/// The built web bundle served next to the API, when one exists. Unit tests run without a
/// bundle so routing results never depend on whether `apps/web` was built.
fn web_dist() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let dist =
        PathBuf::from(std::env::var("FLUID_WEB_DIST").unwrap_or_else(|_| "apps/web/dist".into()));
    dist.join("index.html").exists().then_some(dist)
}

fn static_files(dist: &Path) -> Router {
    // WKWebView caches the SPA shell too eagerly: a stale index.html means a stale JS bundle
    // and stale UI code until the native cache is cleared. Always revalidate the HTML shell.
    let serve = ServeDir::new(dist).fallback(ServeFile::new(dist.join("index.html")));
    Router::new()
        .fallback_service(serve)
        .layer(middleware::from_fn(no_cache_html))
}

async fn no_cache_html(request: Request, next: middleware::Next) -> Response {
    let path = request.uri().path();
    let is_html = path.ends_with(".html") || Path::new(path).extension().is_none();
    let mut response = next.run(request).await;
    if is_html {
        response
            .headers_mut()
            .insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use std::fs;
    use tower::ServiceExt;

    #[tokio::test]
    async fn spa_fallback_is_never_cached() {
        let dist =
            std::env::temp_dir().join(format!("fluid-server-no-cache-{}", std::process::id()));
        fs::create_dir_all(&dist).expect("create temp dist");
        fs::write(dist.join("index.html"), "shell").expect("write temp index");

        let response = static_files(&dist)
            .oneshot(
                Request::get("/structure")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(CACHE_CONTROL).expect("cache header"),
            "no-cache"
        );
        fs::remove_dir_all(dist).expect("remove temp dist");
    }
}
