//! macOS app window hosting the local UI in WKWebView (wry), driven by tao's event loop.

use crate::{error::AppError, server::Bound};
use axum::Router;
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget},
    platform::macos::WindowBuilderExtMacOS,
    platform::run_return::EventLoopExtRunReturn,
    window::WindowBuilder,
};
use tokio::{runtime::Runtime, sync::oneshot};
use wry::{NewWindowResponse, WebViewBuilder};

const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 800.0;

/// Injected before page scripts: CSS indents topbar controls only in this shell,
/// never in a plain browser.
const SHELL_MARKER_JS: &str = "document.documentElement.dataset.shell='mac';\
                               document.documentElement.dataset.fullscreen='false';";

/// Publishes the interactive topbar rects to the native drag strip. The strip
/// covers the whole titlebar band, so only these controls must let clicks pass
/// through to the webview.
const DRAG_EXCLUSIONS_JS: &str = r#"(function () {
  var last = '';
  var queued = false;
  function publish() {
    queued = false;
    var bar = document.querySelector('.topbar');
    if (!bar || !window.ipc) return;
    var rects = [];
    var controls = bar.querySelectorAll('button, summary, a[href], input, select, [role="button"]');
    for (var i = 0; i < controls.length; i++) {
      var rect = controls[i].getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        rects.push({ x: rect.left, y: rect.top, width: rect.width, height: rect.height });
      }
    }
    var message = JSON.stringify({ kind: 'drag-exclusions', rects: rects });
    if (message === last) return;
    last = message;
    window.ipc.postMessage(message);
  }
  // Coalesce bursts of DOM changes into one publish per frame.
  function schedule() {
    if (queued) return;
    queued = true;
    requestAnimationFrame(publish);
  }
  window.__fluidPublishDragExclusions = schedule;
  function attach() {
    if (!document.querySelector('.topbar')) { requestAnimationFrame(attach); return; }
    // Observe the whole document: React may replace the topbar node on navigation,
    // and an observer bound to the old node would stop publishing.
    if (window.MutationObserver) {
      new MutationObserver(schedule).observe(document.documentElement, { childList: true, subtree: true, attributes: true });
    }
    window.addEventListener('resize', schedule);
    schedule();
  }
  requestAnimationFrame(attach);
})();"#;

/// AppKit hides the traffic lights in fullscreen, so the reserved band drops.
fn fullscreen_js(fullscreen: bool) -> String {
    format!("document.documentElement.dataset.fullscreen='{fullscreen}';")
}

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
    let mut event_loop: EventLoop<()> = EventLoop::new();
    // A bare tao window has no Edit menu, so AppKit never sends paste:/copy: to the webview.
    crate::menu::install();
    let window = WindowBuilder::new()
        .with_title("fluid-coding")
        .with_inner_size(LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
        .with_traffic_light_inset(LogicalPosition::new(16.0, 10.0))
        .build(&event_loop)?;
    let local_origin = url.to_string();
    let navigation_origin = local_origin.clone();
    // The page cannot read a file path; these two proxies let it ask the shell instead.
    let ipc_proxy = event_loop.create_proxy();
    let drop_proxy = event_loop.create_proxy();
    let webview = WebViewBuilder::new()
        .with_url(url)
        .with_transparent(true)
        .with_initialization_script(format!("{SHELL_MARKER_JS}\n{DRAG_EXCLUSIONS_JS}"))
        .with_ipc_handler(move |request| {
            if let Some(rects) = crate::drag::parse_exclusions(request.body()) {
                crate::drag::set_exclusions(rects);
                return;
            }
            crate::attachments::on_ipc(request.body(), &ipc_proxy);
        })
        .with_drag_drop_handler(move |event| crate::attachments::on_drag_drop(&event, &drop_proxy))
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
    // A CSS drag region cannot move a WKWebView window; the AppKit strip can.
    // It is hidden in fullscreen, where AppKit removes the traffic lights.
    let drag_strip = crate::drag::install(&window);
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
    let mut was_fullscreen = false;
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
                event: WindowEvent::Resized(_),
                ..
            } = &event
            {
                let is_fullscreen = window.fullscreen().is_some();
                if is_fullscreen != was_fullscreen {
                    was_fullscreen = is_fullscreen;
                    if let Some(strip) = drag_strip.as_ref() {
                        strip.setHidden(is_fullscreen);
                    }
                    let _ = webview.evaluate_script(&fullscreen_js(is_fullscreen));
                }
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
            // An attach request queued by the page: the panel and the pasteboard are main-thread only.
            if let Event::UserEvent(()) = event {
                crate::attachments::flush(&webview);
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
    use super::{DRAG_EXCLUSIONS_JS, SHELL_MARKER_JS, fullscreen_js, is_external};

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

    #[test]
    fn shell_marker_is_scoped_and_fullscreen_state_is_typed() {
        assert!(SHELL_MARKER_JS.contains("dataset.shell='mac'"));
        assert!(SHELL_MARKER_JS.contains("dataset.fullscreen='false'"));
        assert!(fullscreen_js(true).contains("dataset.fullscreen='true'"));
        assert!(fullscreen_js(false).contains("dataset.fullscreen='false'"));
    }

    #[test]
    fn drag_exclusions_are_published_from_the_topbar_controls() {
        assert!(DRAG_EXCLUSIONS_JS.contains("querySelectorAll('button, summary"));
        assert!(DRAG_EXCLUSIONS_JS.contains("kind: 'drag-exclusions'"));
        assert!(DRAG_EXCLUSIONS_JS.contains("window.addEventListener('resize', schedule)"));
        assert!(DRAG_EXCLUSIONS_JS.contains("observe(document.documentElement"));
        assert!(DRAG_EXCLUSIONS_JS.contains("if (message === last) return;"));
    }
}
