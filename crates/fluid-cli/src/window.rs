//! Pure decision for when the local UI gets a native macOS window.

use crate::args::Options;

/// A native window is only wanted for an interactive macOS launch. Headless modes
/// (`--no-open`, `--print-url`) must keep working without one, on every platform.
pub(crate) fn requested(options: Options) -> bool {
    native_requested(cfg!(target_os = "macos"), options)
}

fn native_requested(is_macos: bool, options: Options) -> bool {
    is_macos && options.open && !options.print_url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_macos_open_without_print_url_wants_a_window() {
        let interactive = Options {
            port: 4200,
            open: true,
            print_url: false,
            workspace: None,
        };
        assert!(native_requested(true, interactive.clone()));
        assert!(!native_requested(false, interactive));

        for (open, print_url) in [(false, false), (true, true), (false, true)] {
            let options = Options {
                port: 4200,
                open,
                print_url,
                workspace: None,
            };
            assert!(!native_requested(true, options.clone()));
            assert!(!native_requested(false, options));
        }
    }

    #[test]
    fn requested_follows_the_host_platform() {
        let interactive = Options {
            port: 4200,
            open: true,
            print_url: false,
            workspace: None,
        };
        assert_eq!(requested(interactive), cfg!(target_os = "macos"));
    }
}
