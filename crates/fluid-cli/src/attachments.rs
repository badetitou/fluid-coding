//! Chat attachments picked, dropped or pasted in the native shell (ADR-0069).
//!
//! WKWebView never gives page scripts a file's absolute path, so the shell resolves the path here,
//! on the AppKit side, and hands the page an array of them. The server still decides what an
//! attachment is and whether it can be read (ADR-0049): the shell only says where the file is.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tao::event_loop::EventLoopProxy;
use wry::{DragDropEvent, WebView};

/// The global the page installs to receive absolute paths. It is the only channel back in.
const RECEIVER: &str = "__fluidAttachPaths";

/// A composer is on screen: its file drops become attachments. The page arms and disarms this.
static DROPS_ARMED: AtomicBool = AtomicBool::new(false);

/// Work that may only run on the main thread: AppKit panels and the pasteboard.
static QUEUE: Mutex<Vec<Request>> = Mutex::new(Vec::new());

/// One unit of shell work, queued by an IPC message or a drop and drained on the main thread.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Pick,
    Paste,
    Paths(Vec<String>),
}

/// An IPC message from the page, parsed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Message {
    Request(Request),
    ArmDrops(bool),
}

/// Reads one `window.ipc.postMessage` body; anything else is ignored, never an error.
pub(crate) fn parse(body: &str) -> Option<Message> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    match value.get("kind")?.as_str()? {
        "attach-pick" => Some(Message::Request(Request::Pick)),
        "attach-paste" => Some(Message::Request(Request::Paste)),
        "attach-drop" => Some(Message::ArmDrops(value.get("enabled")?.as_bool()?)),
        _ => None,
    }
}

/// Routes one IPC body: arming is local, a panel or a paste is queued for the event loop.
pub(crate) fn on_ipc(body: &str, proxy: &EventLoopProxy<()>) {
    match parse(body) {
        Some(Message::ArmDrops(enabled)) => DROPS_ARMED.store(enabled, Ordering::Relaxed),
        Some(Message::Request(request)) => enqueue(request, proxy),
        None => {}
    }
}

/// A file drop is always taken: WebKit would otherwise navigate the webview to the file. The paths
/// become attachments only while a composer armed the window.
pub(crate) fn on_drag_drop(event: &DragDropEvent, proxy: &EventLoopProxy<()>) -> bool {
    let DragDropEvent::Drop { paths, .. } = event else {
        return false;
    };
    let intent = drop_intent(paths.len(), DROPS_ARMED.load(Ordering::Relaxed));
    if intent == DropIntent::Attach {
        let paths = paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        enqueue(Request::Paths(paths), proxy);
    }
    intent != DropIntent::Pass
}

/// What a file drop means. Pure so the gate is testable without a webview.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DropIntent {
    /// Not a file drop (a text drag): the webview keeps its own drag and drop.
    Pass,
    /// Take the drop and do nothing with it: a file dropped where no composer waits.
    Swallow,
    /// Take the drop and attach its paths to the composer on screen.
    Attach,
}

pub(crate) fn drop_intent(files: usize, armed: bool) -> DropIntent {
    if files == 0 {
        DropIntent::Pass
    } else if armed {
        DropIntent::Attach
    } else {
        DropIntent::Swallow
    }
}

fn enqueue(request: Request, proxy: &EventLoopProxy<()>) {
    if let Ok(mut queue) = QUEUE.lock() {
        queue.push(request);
    }
    let _ = proxy.send_event(());
}

/// Runs the queued work on the main thread, where a panel and the pasteboard are allowed.
pub(crate) fn flush(webview: &WebView) {
    let requests = QUEUE
        .lock()
        .map(|mut queue| queue.drain(..).collect::<Vec<_>>())
        .unwrap_or_default();
    for request in requests {
        let paths = match request {
            Request::Pick => picked_files(),
            Request::Paste => pasted_files(),
            Request::Paths(paths) => paths,
        };
        // A cancelled pick or a paste without a file is not an error: the page simply keeps its state.
        if !paths.is_empty() {
            let _ = webview.evaluate_script(&delivery_js(&paths));
        }
    }
}

/// The script that hands paths to the page. The receiver may not be installed yet (first paint).
pub(crate) fn delivery_js(paths: &[String]) -> String {
    let payload = serde_json::to_string(paths).unwrap_or_else(|_| "[]".to_owned());
    format!("window.{RECEIVER} && window.{RECEIVER}({payload});")
}

fn picked_files() -> Vec<String> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::NSString;

    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(true);
    panel.setResolvesAliases(true);
    panel.setMessage(Some(&NSString::from_str("Files to attach to your message")));
    if panel.runModal() != NSModalResponseOK {
        return Vec::new();
    }
    panel
        .URLs()
        .iter()
        .filter_map(|url| url.path().map(|path| path.to_string()))
        .collect()
}

/// A file copied in Finder carries its path on the pasteboard; a screenshot carries only pixels,
/// which have no path to reference and are left alone.
fn pasted_files() -> Vec<String> {
    use objc2::ClassType;
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::{NSArray, NSURL};

    let pasteboard = NSPasteboard::generalPasteboard();
    let classes = NSArray::from_slice(&[NSURL::class()]);
    // SAFETY: the array holds exactly the `NSURL` class the panel contract asks for, and the
    // pasteboard only returns objects of a class in that array.
    let objects = unsafe { pasteboard.readObjectsForClasses_options(&classes, None) };
    let Some(objects) = objects else {
        return Vec::new();
    };
    objects
        .iter()
        .filter_map(|object| {
            let url = object.downcast_ref::<NSURL>()?;
            if !url.isFileURL() {
                return None;
            }
            // `filePathURL` resolves a file reference URL (`file:///.file/id=…`) to a real path.
            Some(url.filePathURL()?.path()?.to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{DropIntent, Message, Request, delivery_js, drop_intent, parse};

    #[test]
    fn the_page_commands_are_parsed_and_anything_else_ignored() {
        assert_eq!(
            parse(r#"{"kind":"attach-pick"}"#),
            Some(Message::Request(Request::Pick))
        );
        assert_eq!(
            parse(r#"{"kind":"attach-paste"}"#),
            Some(Message::Request(Request::Paste))
        );
        assert_eq!(
            parse(r#"{"kind":"attach-drop","enabled":true}"#),
            Some(Message::ArmDrops(true))
        );
        assert_eq!(
            parse(r#"{"kind":"attach-drop","enabled":false}"#),
            Some(Message::ArmDrops(false))
        );
        assert_eq!(parse(r#"{"kind":"attach-drop"}"#), None);
        assert_eq!(parse(r#"{"kind":"drag-exclusions","rects":[]}"#), None);
        assert_eq!(parse("not json"), None);
    }

    #[test]
    fn a_drop_is_swallowed_anywhere_and_attached_only_when_a_composer_armed_it() {
        assert_eq!(drop_intent(0, true), DropIntent::Pass);
        assert_eq!(drop_intent(0, false), DropIntent::Pass);
        assert_eq!(drop_intent(2, true), DropIntent::Attach);
        assert_eq!(drop_intent(2, false), DropIntent::Swallow);
    }

    #[test]
    fn the_delivery_script_is_escaped_json_and_tolerates_a_missing_receiver() {
        let js = delivery_js(&["/a/b \"quoted\".png".to_owned()]);
        assert!(js.contains("window.__fluidAttachPaths"));
        assert!(js.contains(r#"/a/b \"quoted\".png"#));
        assert_eq!(
            delivery_js(&[]),
            "window.__fluidAttachPaths && window.__fluidAttachPaths([]);"
        );
    }
}
