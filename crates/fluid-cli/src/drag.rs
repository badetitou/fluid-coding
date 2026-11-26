//! Transparent drag strip over the macOS titlebar band.
//!
//! WKWebView does not implement Electron's `-webkit-app-region`, so a CSS-only
//! topbar cannot move the window. An AppKit view above the webview forwards
//! mouse-down to the window's native drag and zoom handlers instead. The web
//! publishes the rects of its topbar controls through IPC; `hitTest:` lets
//! clicks on those rects reach the webview, so the rest of the band stays
//! draggable while the controls remain clickable.

use std::sync::Mutex;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSEvent, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use raw_window_handle::{AppKitWindowHandle, HasWindowHandle, RawWindowHandle};
use tao::window::Window;

/// Height of the draggable band, in logical points. It matches the web topbar
/// (`.topbar` `min-height: 52px` in `apps/web/src/styles.css`) so the whole bar
/// moves the window, not only its upper half.
pub(crate) const STRIP_HEIGHT: f64 = 52.0;

/// A topbar control rect in CSS viewport coordinates (origin top-left).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ControlRect {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// One transparent strip per app window; the web publishes its controls here.
static EXCLUSIONS: Mutex<Vec<ControlRect>> = Mutex::new(Vec::new());

define_class!(
    // SAFETY: NSView has no subclassing requirements and DragStrip has no Drop impl.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "FLUIDTitlebarDragStrip"]
    pub(crate) struct DragStrip;

    impl DragStrip {
        /// A click on an inactive window should start a drag, as on a native title bar.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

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

        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> Option<Retained<NSView>> {
            let frame = self.frame();
            let inside = point.x >= frame.origin.x
                && point.x <= frame.origin.x + frame.size.width
                && point.y >= frame.origin.y
                && point.y <= frame.origin.y + frame.size.height;
            if inside {
                let content_height = self
                    .window()
                    .and_then(|window| window.contentView())
                    .map(|content| content.frame().size.height)
                    .unwrap_or(frame.size.height);
                // CSS y grows downward; AppKit y grows upward.
                let css_y = content_height - point.y;
                let over_control = EXCLUSIONS
                    .lock()
                    .map(|rects| is_excluded(&rects, point.x, css_y))
                    .unwrap_or(false);
                if over_control {
                    None
                } else {
                    Some(self.retain().into_super())
                }
            } else {
                None
            }
        }
    }
);

/// Replaces the click-through zones with the latest topbar control rects.
pub(crate) fn set_exclusions(rects: Vec<ControlRect>) {
    if let Ok(mut stored) = EXCLUSIONS.lock() {
        *stored = rects;
    }
}

/// A couple of points of slack around controls keep their hit area usable.
fn is_excluded(rects: &[ControlRect], x: f64, css_y: f64) -> bool {
    const PAD: f64 = 2.0;
    rects.iter().any(|rect| {
        x >= rect.x - PAD
            && x <= rect.x + rect.width + PAD
            && css_y >= rect.y - PAD
            && css_y <= rect.y + rect.height + PAD
    })
}

/// Parses `{ kind: 'drag-exclusions', rects: [...] }` from the web IPC.
pub(crate) fn parse_exclusions(json: &str) -> Option<Vec<ControlRect>> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    if value.get("kind")?.as_str()? != "drag-exclusions" {
        return None;
    }
    let rects = value.get("rects")?.as_array()?;
    Some(
        rects
            .iter()
            .filter_map(|rect| {
                let x = rect.get("x")?.as_f64()?;
                let y = rect.get("y")?.as_f64()?;
                let width = rect.get("width")?.as_f64()?;
                let height = rect.get("height")?.as_f64()?;
                // Reject absurd values from a malformed or hostile page.
                if [x, y, width, height]
                    .iter()
                    .any(|value| !value.is_finite() || *value < -1000.0 || *value > 10000.0)
                {
                    return None;
                }
                if width <= 0.0 || height <= 0.0 {
                    return None;
                }
                Some(ControlRect {
                    x,
                    y,
                    width,
                    height,
                })
            })
            .collect(),
    )
}

/// Keeps the strip inside the content view on unusually short windows.
fn strip_y(content_height: f64) -> f64 {
    (content_height - STRIP_HEIGHT).max(0.0)
}

/// Geometry of the draggable band, pinned to the top of the content view.
fn strip_frame(content_height: f64, content_width: f64) -> NSRect {
    NSRect {
        origin: NSPoint {
            x: 0.0,
            y: strip_y(content_height),
        },
        size: NSSize {
            width: content_width,
            height: STRIP_HEIGHT,
        },
    }
}

/// Adds the drag strip above the webview. Traffic-light buttons belong to the
/// window frame and stay above it, so they remain clickable.
pub(crate) fn install(window: &Window) -> Option<Retained<DragStrip>> {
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
    let frame = strip_frame(bounds.size.height, bounds.size.width);
    // SAFETY: AppKit calls happen on the main thread, after tao created the window.
    let strip: Retained<DragStrip> =
        unsafe { msg_send![DragStrip::alloc(mtm), initWithFrame: frame] };
    // Keep the top edge pinned while the window resizes: the flexible margin is the
    // bottom one (`ViewMinYMargin`), since the origin is measured from the bottom.
    strip.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMinYMargin,
    );
    content.addSubview(&strip);
    Some(strip)
}

#[cfg(test)]
mod tests {
    use super::{ControlRect, STRIP_HEIGHT, is_excluded, parse_exclusions, strip_frame};

    #[test]
    fn strip_pins_to_the_top_edge_and_spans_the_band() {
        let frame = strip_frame(800.0, 1280.0);
        assert_eq!(frame.origin.x, 0.0);
        assert_eq!(frame.origin.y, 800.0 - STRIP_HEIGHT);
        assert_eq!(frame.size.width, 1280.0);
        assert_eq!(frame.size.height, STRIP_HEIGHT);
        assert_eq!(strip_frame(12.0, 900.0).origin.y, 0.0);
    }

    #[test]
    fn controls_are_click_through_but_empty_band_is_draggable() {
        let controls = [ControlRect {
            x: 80.0,
            y: 10.0,
            width: 220.0,
            height: 31.0,
        }];
        assert!(is_excluded(&controls, 81.0, 12.0));
        assert!(is_excluded(&controls, 300.0, 40.0));
        assert!(!is_excluded(&controls, 70.0, 12.0));
        assert!(!is_excluded(&controls, 500.0, 12.0));
    }

    #[test]
    fn ipc_exclusions_ignore_unknown_messages_and_bad_rects() {
        assert!(parse_exclusions("not json").is_none());
        assert!(parse_exclusions(r#"{"kind":"other","rects":[]}"#).is_none());
        let parsed = parse_exclusions(
            r#"{"kind":"drag-exclusions","rects":[
                {"x":10,"y":12,"width":30,"height":28},
                {"x":0,"y":0,"width":0,"height":10},
                {"x":"nope","y":0,"width":10,"height":10}
            ]}"#,
        )
        .expect("valid message");
        assert_eq!(
            parsed,
            vec![ControlRect {
                x: 10.0,
                y: 12.0,
                width: 30.0,
                height: 28.0
            }]
        );
    }
}
