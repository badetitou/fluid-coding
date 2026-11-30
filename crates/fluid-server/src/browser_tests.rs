//! `fetch` against a loopback page server. Production rules refuse loopback addresses, so these
//! tests drive `fetch` with a plain client; the host rules are tested in `fluid-core`.

use std::time::Duration;

use axum::{
    Router,
    body::Body,
    http::{StatusCode, header},
    response::Response,
    routing::get,
};
use fluid_core::BrowserError;
use reqwest::{Client, Url};
use tokio::net::TcpListener;

use super::{MAX_BODY_BYTES, fetch};

async fn serve() -> String {
    let app = Router::new()
        .route(
            "/html",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                    "<title>Fixture</title><h1>Hello</h1><script>ignored()</script>",
                )
            }),
        )
        .route(
            "/plain",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/plain")],
                    "line one\n\nline two",
                )
            }),
        )
        .route(
            "/json",
            get(|| async { ([(header::CONTENT_TYPE, "application/json")], "{}") }),
        )
        .route(
            "/untyped",
            get(|| async { Response::new(Body::from("no content type")) }),
        )
        .route("/missing", get(|| async { StatusCode::NOT_FOUND }))
        .route(
            "/big",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/plain")],
                    "a".repeat(MAX_BODY_BYTES + 1),
                )
            }),
        )
        .route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_secs(2)).await;
                "late"
            }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.ok();
    });
    format!("http://{address}")
}

fn plain_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .expect("client")
}

fn url(base: &str, path: &str) -> Url {
    Url::parse(&format!("{base}{path}")).expect("test url")
}

#[tokio::test]
async fn html_page_yields_title_and_visible_text() {
    let base = serve().await;
    let page = fetch(&plain_client(), &url(&base, "/html"))
        .await
        .expect("page");
    assert_eq!(page.title.as_deref(), Some("Fixture"));
    assert_eq!(page.text, "Hello");
    assert!(!page.text_truncated);
    assert!(page.url.ends_with("/html"));
}

#[tokio::test]
async fn plain_text_page_keeps_its_words() {
    let base = serve().await;
    let page = fetch(&plain_client(), &url(&base, "/plain"))
        .await
        .expect("page");
    assert_eq!(page.title, None);
    assert_eq!(page.text, "line one line two");
}

#[tokio::test]
async fn other_content_types_are_refused_not_shown_empty() {
    let base = serve().await;
    assert_eq!(
        fetch(&plain_client(), &url(&base, "/json")).await,
        Err(BrowserError::UnsupportedContent("application/json".into()))
    );
    assert_eq!(
        fetch(&plain_client(), &url(&base, "/untyped")).await,
        Err(BrowserError::UnsupportedContent("(none)".into()))
    );
}

#[tokio::test]
async fn http_errors_carry_their_status() {
    let base = serve().await;
    assert_eq!(
        fetch(&plain_client(), &url(&base, "/missing")).await,
        Err(BrowserError::HttpStatus(404))
    );
}

#[tokio::test]
async fn oversized_bodies_are_refused() {
    let base = serve().await;
    assert_eq!(
        fetch(&plain_client(), &url(&base, "/big")).await,
        Err(BrowserError::TooLarge)
    );
}

#[tokio::test]
async fn slow_pages_time_out_with_a_typed_error() {
    let base = serve().await;
    let client = Client::builder()
        .timeout(Duration::from_millis(200))
        .build()
        .expect("client");
    assert_eq!(
        fetch(&client, &url(&base, "/slow")).await,
        Err(BrowserError::Timeout)
    );
}

#[tokio::test]
async fn unreachable_servers_are_load_failures() {
    // Bind and drop a listener to get a port nothing listens on.
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    drop(listener);
    let result = fetch(&plain_client(), &url(&format!("http://{address}"), "/")).await;
    assert!(
        matches!(result, Err(BrowserError::LoadFailed(_))),
        "{result:?}"
    );
}
