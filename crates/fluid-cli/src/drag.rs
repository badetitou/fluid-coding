//! Transparent drag strip over the native macOS titlebar band.
//!
//! WKWebView does not implement Electron's `-webkit-app-region`, so a CSS-only
//! topbar cannot move the window. An AppKit view above the webview forwards
//! mouse-down to the window's native drag and zoom handlers instead.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSEvent, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use raw_window_handle::{AppKitWindowHandle, HasWindowHandle, RawWindowHandle};
use tao::window::Window;

/// Height of the native titlebar band, in logical points.
pub(crate) const STRIP_HEIGHT: f64 = 28.0;

define_class!(
    // SAFETY: NSView has no subclassing requirements and DragStrip has no Drop impl.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "FLUIDTitlebarDragStrip"]
    struct DragStrip;

    impl DragStrip {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let Some(window) = self.window() else {
                return;
            };
            if event.clickCount() > 1 {
                window.performZoom(None);
            } else {
                window.performWindowDragWithEvent(event);
            }
        }
    }
);

/// Keeps the strip inside the content view on unusually short windows.
pub(crate) fn strip_y(content_height: f64) -> f64 {
    (content_height - STRIP_HEIGHT).max(0.0)
}

/// Adds the drag strip above the webview. Traffic-light buttons belong to the
/// window frame and stay above it, so they remain clickable.
pub(crate) fn install(window: &Window) -> Option<Retained<NSView>> {
    let mtm = MainThreadMarker::new()?;
    let Ok(handle) = window.window_handle() else {
        return None;
    };
    let RawWindowHandle::AppKit(AppKitWindowHandle { ns_view, .. }) = handle.as_raw() else {
        return None;
    };
    // SAFETY: tao owns this NSView for the lifetime of the event loop; retain it while in use.
    let view = (unsafe { Retained::<NSView>::retain(ns_view.as_ptr().cast()) })?;
    let ns_window = view.window()?;
    let content = ns_window.contentView()?;
    let bounds = content.frame();
    let frame = NSRect {
        origin: NSPoint {
            x: 0.0,
            y: strip_y(bounds.size.height),
        },
        size: NSSize {
            width: bounds.size.width,
            height: STRIP_HEIGHT,
        },
    };
    // SAFETY: AppKit calls happen on the main thread, after tao created the window.
    let strip: Retained<DragStrip> =
        unsafe { msg_send![DragStrip::alloc(mtm), initWithFrame: frame] };
    strip.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMaxYMargin,
    );
    content.addSubview(&strip);
    Some(strip.into_super())
}

#[cfg(test)]
mod tests {
    use super::{STRIP_HEIGHT, strip_y};

    #[test]
    fn strip_pins_to_the_top_edge() {
        assert_eq!(strip_y(800.0), 800.0 - STRIP_HEIGHT);
        assert_eq!(strip_y(12.0), 0.0);
    }
}
