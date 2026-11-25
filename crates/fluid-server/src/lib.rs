use std::path::PathBuf;

use axum::Router;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing::info;

mod agents;
mod app_state;
mod chat_sessions;
mod demo;
mod error;
mod forge;
mod llm;
mod projects;
mod routes;
mod settings;
mod setup;
mod time;

pub(crate) use app_state::AppState;
pub(crate) use projects::{CreateProjectRequest, ProjectPatch, ProjectRegistry, RegistryError};

pub fn demo_app() -> Result<Router, serde_json::Error> {
    Ok(app(AppState::try_new()?))
}

fn app(state: AppState) -> Router {
    let api = routes::api(state);

    let dist = std::env::var("FLUID_WEB_DIST").unwrap_or_else(|_| "apps/web/dist".into());
    let index = PathBuf::from(&dist).join("index.html");
    let mut app = Router::new()
        .nest("/api", api)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());
    if index.exists() {
        let serve = ServeDir::new(&dist).fallback(ServeFile::new(&index));
        app = app.fallback_service(serve);
        info!(dist, "serving web assets");
    }
    app
}
