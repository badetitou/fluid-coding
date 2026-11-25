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
use wry::WebViewBuilder;

const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 800.0;

/// Runs the tao event loop on the calling (main) thread while axum serves on the runtime.
pub(crate) fn run(url: &str, app: Router, bound: Bound, runtime: &Runtime) -> Result<(), AppError> {
    let mut event_loop = EventLoop::new();
    // A bare tao window has no Edit menu, so AppKit never sends paste:/copy: to the webview.
    crate::menu::install();
    let window = WindowBuilder::new()
        .with_title("fluid-coding")
        .with_inner_size(LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .build(&event_loop)?;
    let webview = WebViewBuilder::new().with_url(url).build(&window)?;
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
