//! Minimal macOS main menu. WKWebView needs AppKit menu items with first-responder selectors:
//! without them ⌘V/⌘C/⌘X/⌘A/⌘Z never reach text inputs in the webview.

use objc2::{MainThreadMarker, MainThreadOnly, runtime::Sel, sel};
use objc2_app_kit::{NSApp, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

pub(crate) struct EditCommand {
    pub(crate) title: &'static str,
    pub(crate) selector: &'static str,
    pub(crate) key: &'static str,
    pub(crate) shift: bool,
}

const EDIT_COMMANDS: [EditCommand; 6] = [
    EditCommand {
        title: "Undo",
        selector: "undo:",
        key: "z",
        shift: false,
    },
    EditCommand {
        title: "Redo",
        selector: "redo:",
        key: "z",
        shift: true,
    },
    EditCommand {
        title: "Cut",
        selector: "cut:",
        key: "x",
        shift: false,
    },
    EditCommand {
        title: "Copy",
        selector: "copy:",
        key: "c",
        shift: false,
    },
    EditCommand {
        title: "Paste",
        selector: "paste:",
        key: "v",
        shift: false,
    },
    EditCommand {
        title: "Select All",
        selector: "selectAll:",
        key: "a",
        shift: false,
    },
];

pub(crate) fn edit_commands() -> &'static [EditCommand] {
    &EDIT_COMMANDS
}

pub(crate) fn install() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: all AppKit calls happen on the main thread, after tao initialized NSApplication.
    unsafe { install_on_main_thread(mtm) };
}

unsafe fn install_on_main_thread(mtm: MainThreadMarker) {
    let app = NSApp(mtm);
    let main_menu = NSMenu::new(mtm);

    let app_item = NSMenuItem::new(mtm);
    app_item.setTitle(&NSString::from_str("fluid-coding"));
    let app_menu = NSMenu::new(mtm);
    app_menu.addItem(&item(
        "About fluid-coding",
        sel!(orderFrontStandardAboutPanel:),
        "",
        false,
        mtm,
    ));
    app_menu.addItem(&NSMenuItem::separatorItem(mtm));
    app_menu.addItem(&item("Hide fluid-coding", sel!(hide:), "h", false, mtm));
    app_menu.addItem(&item(
        "Hide Others",
        sel!(hideOtherApplications:),
        "h",
        true,
        mtm,
    ));
    app_menu.addItem(&item(
        "Quit fluid-coding",
        sel!(terminate:),
        "q",
        false,
        mtm,
    ));
    app_item.setSubmenu(Some(&app_menu));
    main_menu.addItem(&app_item);

    let edit_item = NSMenuItem::new(mtm);
    edit_item.setTitle(&NSString::from_str("Edit"));
    let edit_menu = NSMenu::new(mtm);
    for command in edit_commands() {
        let selector = selector_for(command.selector);
        edit_menu.addItem(&item(
            command.title,
            selector,
            command.key,
            command.shift,
            mtm,
        ));
    }
    edit_item.setSubmenu(Some(&edit_menu));
    main_menu.addItem(&edit_item);

    app.setMainMenu(Some(&main_menu));
    app.activate();
}

/// Compile-time selector for each fixed command; unknown names are a programmer error.
fn selector_for(name: &'static str) -> Sel {
    match name {
        "undo:" => sel!(undo:),
        "redo:" => sel!(redo:),
        "cut:" => sel!(cut:),
        "copy:" => sel!(copy:),
        "paste:" => sel!(paste:),
        "selectAll:" => sel!(selectAll:),
        _ => sel!(noop:),
    }
}

fn item(
    title: &str,
    action: Sel,
    key: &str,
    shift: bool,
    mtm: MainThreadMarker,
) -> objc2::rc::Retained<NSMenuItem> {
    // SAFETY: `action` is a registered selector for a first-responder method.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(key),
        )
    };
    let mut modifiers = NSEventModifierFlags::Command;
    if shift {
        modifiers |= NSEventModifierFlags::Shift;
    }
    item.setKeyEquivalentModifierMask(modifiers);
    item
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_menu_exposes_standard_first_responder_commands() {
        assert_eq!(edit_commands().len(), 6);
        let expected = [
            ("Undo", "undo:", "z", false),
            ("Redo", "redo:", "z", true),
            ("Cut", "cut:", "x", false),
            ("Copy", "copy:", "c", false),
            ("Paste", "paste:", "v", false),
            ("Select All", "selectAll:", "a", false),
        ];
        for (command, (title, selector, key, shift)) in edit_commands().iter().zip(expected) {
            assert_eq!(command.title, title);
            assert_eq!(command.selector, selector);
            assert_eq!(command.key, key);
            assert_eq!(command.shift, shift);
        }
    }
}
