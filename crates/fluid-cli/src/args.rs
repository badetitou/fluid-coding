use crate::error::AppError;

pub(crate) const HELP: &str = "\
fluid-coding — local-first structure workbench

usage: fluid-coding [--port <n>] [--no-open] [--print-url] [--help]

  --port <n>   prefer this loopback port; the next 19 ports are tried if busy
  --no-open    do not open the app (native window on macOS, browser elsewhere)
  --print-url  print only the URL on stdout (still serves until Ctrl-C)
  --help       show this help
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Options {
    pub port: u16,
    pub open: bool,
    pub print_url: bool,
}

/// `None` means `--help` was requested.
pub(crate) fn parse<I, S>(args: I) -> Result<Option<Options>, AppError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut options = Options {
        port: 4200,
        open: true,
        print_url: false,
    };
    let mut seen_no_open = false;
    let mut args = args.into_iter().skip(1);

    while let Some(arg) = args.next() {
        let arg = arg.as_ref();
        match arg {
            "--help" | "-h" => return Ok(None),
            "--print-url" => options.print_url = true,
            "--no-open" if !seen_no_open => {
                seen_no_open = true;
                options.open = false;
            }
            "--no-open" => return Err(AppError::Usage("`--no-open` given twice".into())),
            "--port" => {
                let raw = args
                    .next()
                    .ok_or_else(|| AppError::Usage("`--port` needs a number".into()))?;
                options.port = port(raw.as_ref())?;
            }
            _ if arg.starts_with("--port=") => options.port = port(&arg[7..])?,
            _ => return Err(AppError::Usage(format!("unknown argument `{arg}`"))),
        }
    }
    Ok(Some(options))
}

fn port(raw: &str) -> Result<u16, AppError> {
    raw.parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| AppError::InvalidPort(raw.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_local_and_open() {
        let parsed = parse(["fluid-coding"]).unwrap().unwrap();
        assert_eq!(
            parsed,
            Options {
                port: 4200,
                open: true,
                print_url: false
            }
        );
    }

    #[test]
    fn parses_flags_and_both_port_forms() {
        let parsed = parse(["fluid-coding", "--no-open", "--port", "4321", "--print-url"])
            .unwrap()
            .unwrap();
        assert_eq!(
            parsed,
            Options {
                port: 4321,
                open: false,
                print_url: true
            }
        );

        let parsed = parse(["fluid-coding", "--port=5000"]).unwrap().unwrap();
        assert_eq!(parsed.port, 5000);
    }

    #[test]
    fn rejects_bad_ports_and_unknown_flags() {
        assert!(matches!(
            parse(["fluid-coding", "--port", "0"]),
            Err(AppError::InvalidPort(_))
        ));
        assert!(matches!(
            parse(["fluid-coding", "--port", "x"]),
            Err(AppError::InvalidPort(_))
        ));
        assert!(matches!(
            parse(["fluid-coding", "--nope"]),
            Err(AppError::Usage(_))
        ));
        assert!(matches!(
            parse(["fluid-coding", "--port"]),
            Err(AppError::Usage(_))
        ));
    }

    #[test]
    fn help_short_circuits() {
        assert!(parse(["fluid-coding", "--help"]).unwrap().is_none());
        assert!(parse(["fluid-coding", "-h", "--nope"]).unwrap().is_none());
    }

    #[test]
    fn rejects_repeated_no_open() {
        assert!(matches!(
            parse(["fluid-coding", "--no-open", "--no-open"]),
            Err(AppError::Usage(_))
        ));
    }

    #[test]
    fn print_url_keeps_the_open_flag_for_the_window_decision() {
        let parsed = parse(["fluid-coding", "--print-url", "--port=4321"])
            .unwrap()
            .unwrap();
        assert_eq!(
            parsed,
            Options {
                port: 4321,
                open: true,
                print_url: true
            }
        );
    }
}
