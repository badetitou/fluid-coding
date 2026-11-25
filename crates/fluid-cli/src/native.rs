//! macOS app window hosting the local UI in WKWebView (wry), driven by tao's event loop.

use crate::{error::AppError, server::Bound};
use axum::Router;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget},
    platform::run_return::EventLoopExtRunReturn,
    window::WindowBuilder,
};
use tokio::{runtime::Runtime, sync::oneshot};
use wry::{NewWindowResponse, WebViewBuilder};

const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 800.0;

/// Links that leave the app: forge verification pages, issue URLs and the VS Code escape hatch.
/// The local server origin is excluded so in-app navigation keeps working.
fn is_external(url: &str, local_origin: &str) -> bool {
    let local_path = url.strip_prefix(local_origin);
    if local_path.is_some_and(|rest| {
        rest.is_empty() || rest.starts_with('/') || rest.starts_with('?') || rest.starts_with('#')
    }) {
        return false;
    }
    url.starts_with("https://") || url.starts_with("http://") || url.starts_with("vscode:")
}

/// WKWebView does not hand `target="_blank"` or custom schemes to the OS by itself. `open` is the
/// macOS launcher and never runs a shell, so the URL cannot become a command.
#[cfg(target_os = "macos")]
fn open_external(url: &str) -> bool {
    std::process::Command::new("open").arg(url).spawn().is_ok()
}

#[cfg(not(target_os = "macos"))]
fn open_external(url: &str) -> bool {
    if cfg!(target_os = "windows") {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .is_ok()
    } else {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .is_ok()
    }
}

/// Runs the tao event loop on the calling (main) thread while axum serves on the runtime.
pub(crate) fn run(url: &str, app: Router, bound: Bound, runtime: &Runtime) -> Result<(), AppError> {
    let mut event_loop = EventLoop::new();
    // A bare tao window has no Edit menu, so AppKit never sends paste:/copy: to the webview.
    crate::menu::install();
    let window = WindowBuilder::new()
        .with_title("fluid-coding")
        .with_inner_size(LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .build(&event_loop)?;
    let local_origin = url.to_string();
    let navigation_origin = local_origin.clone();
    let webview = WebViewBuilder::new()
        .with_url(url)
        .with_navigation_handler(move |candidate| {
            if is_external(&candidate, &navigation_origin) {
                open_external(&candidate);
                false
            } else {
                true
            }
        })
        .with_new_window_req_handler(move |candidate, _| {
            if is_external(&candidate, &local_origin) {
                open_external(&candidate);
                NewWindowResponse::Deny
            } else {
                NewWindowResponse::Allow
            }
        })
        .build(&window)?;
    window.set_focus();
    let _ = webview.focus();

    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let server = runtime.spawn(async move {
        axum::serve(bound.listener, app)
            .with_graceful_shutdown(async move {
                tokio::select! {
                    result = shutdown_rx => {
                        if result.is_ok() {
                            eprintln!("\nfluid-coding: window closed; shutting down");
                        }
                    }
                    _ = crate::server::shutdown_signal() => {}
                }
            })
            .await
    });

    let mut shutdown = Some(shutdown_tx);
    event_loop.run_return(
        |event: Event<'_, ()>, _: &EventLoopWindowTarget<()>, control_flow| {
            *control_flow = ControlFlow::Wait;
            if let Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            } = &event
            {
                let _ = webview.focus();
            }
            if let Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } = event
            {
                if let Some(tx) = shutdown.take() {
                    let _ = tx.send(());
                }
                *control_flow = ControlFlow::Exit;
            }
        },
    );

    drop(webview);
    drop(window);
    runtime.block_on(server)??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_external;

    #[test]
    fn external_links_are_detected_without_capturing_the_local_app() {
        let origin = "http://127.0.0.1:4310";
        assert!(!is_external(origin, origin));
        assert!(!is_external(&format!("{origin}/tasks"), origin));
        assert!(is_external(&format!("{origin}.evil.example/tasks"), origin));
        assert!(is_external("https://github.com/login/device", origin));
        assert!(is_external("https://gitlab.com/oauth/device", origin));
        assert!(is_external("vscode://file/Users/me/repo/src/a.ts", origin));
        assert!(!is_external("javascript:alert(1)", origin));
    }
}
