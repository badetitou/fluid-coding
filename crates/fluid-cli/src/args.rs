use std::{fs, path::PathBuf};

use crate::error::AppError;

pub(crate) const HELP: &str = "\
fluid-coding — local-first structure workbench

usage: fluid-coding [PROJECT_PATH] [--workspace <path>] [--port <n>] [--no-open] [--print-url] [--help]

  PROJECT_PATH  connect the app to this local project directory
  --workspace   same as PROJECT_PATH, as an explicit flag (do not use both)
  --port <n>    prefer this loopback port; the next 19 ports are tried if busy
  --no-open     do not open the app (native window on macOS, browser elsewhere)
  --print-url   print only the URL on stdout (still serves until Ctrl-C)
  --help        show this help

subcommand: fluid-coding mcp --server <url> --run <run-id>   (token in FLUID_MCP_TOKEN)
  serves the MCP `delegate` tool over stdio for team runs
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Options {
    pub port: u16,
    pub open: bool,
    pub print_url: bool,
    /// Canonical project directory; `None` keeps the inherited `FLUID_WORKSPACE`/current directory.
    pub workspace: Option<PathBuf>,
}

/// Arguments after `mcp` when the first argument selects the MCP bridge subcommand.
pub(crate) fn mcp_args<I, S>(args: I) -> Option<Vec<String>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut args = args.into_iter().skip(1);
    match args.next() {
        Some(first) if first.as_ref() == "mcp" => {
            Some(args.map(|a| a.as_ref().to_owned()).collect())
        }
        _ => None,
    }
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
        workspace: None,
    };
    let mut seen_no_open = false;
    let mut positional: Option<String> = None;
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
            "--workspace" => {
                let raw = args
                    .next()
                    .ok_or_else(|| AppError::Usage("`--workspace` needs a directory".into()))?;
                set_workspace(&mut options.workspace, raw.as_ref())?;
            }
            _ if arg.starts_with("--workspace=") => {
                set_workspace(&mut options.workspace, &arg[12..])?;
            }
            _ if arg.starts_with('-') => {
                return Err(AppError::Usage(format!("unknown argument `{arg}`")));
            }
            other => {
                if positional.is_some() {
                    return Err(AppError::Usage(
                        "only one project path is allowed; use [PROJECT_PATH] or --workspace"
                            .into(),
                    ));
                }
                positional = Some(other.to_string());
            }
        }
    }
    if let Some(raw) = positional {
        set_workspace(&mut options.workspace, &raw)?;
    }
    Ok(Some(options))
}

fn set_workspace(slot: &mut Option<PathBuf>, raw: &str) -> Result<(), AppError> {
    if slot.is_some() {
        return Err(AppError::Usage(
            "use either [PROJECT_PATH] or --workspace, not both".into(),
        ));
    }
    *slot = Some(workspace(raw)?);
    Ok(())
}

/// Canonicalize up front: the server must bind to the exact directory the user named.
fn workspace(raw: &str) -> Result<PathBuf, AppError> {
    let expanded = if raw == "~" {
        Some(home()?)
    } else if let Some(rest) = raw.strip_prefix("~/") {
        Some(home()?.join(rest))
    } else {
        None
    };
    let path = expanded.unwrap_or_else(|| PathBuf::from(raw));
    let canonical =
        fs::canonicalize(&path).map_err(|_| AppError::InvalidWorkspace(raw.to_owned()))?;
    if canonical.is_dir() {
        Ok(canonical)
    } else {
        Err(AppError::InvalidWorkspace(raw.to_owned()))
    }
}

fn home() -> Result<PathBuf, AppError> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or(AppError::NoHome)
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

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("fluid-cli-args-{name}-{nanos}"));
        fs::create_dir_all(&path).expect("temp directory");
        path
    }

    #[test]
    fn defaults_are_local_and_open() {
        let parsed = parse(["fluid-coding"]).unwrap().unwrap();
        assert_eq!(
            parsed,
            Options {
                port: 4200,
                open: true,
                print_url: false,
                workspace: None,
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
                print_url: true,
                workspace: None,
            }
        );

        let parsed = parse(["fluid-coding", "--port=5000"]).unwrap().unwrap();
        assert_eq!(parsed.port, 5000);
    }

    #[test]
    fn accepts_a_positional_project_and_an_explicit_workspace() {
        let project = temp_dir("project");
        let canonical = fs::canonicalize(&project).expect("canonical");
        let positional = parse(["fluid-coding", project.to_str().expect("utf8")])
            .unwrap()
            .unwrap();
        assert_eq!(positional.workspace, Some(canonical.clone()));

        let flag = parse([
            "fluid-coding",
            "--workspace",
            project.to_str().expect("utf8"),
            "--port=4321",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(flag.workspace, Some(canonical));
        assert_eq!(flag.port, 4321);
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn rejects_both_project_path_forms_and_extra_paths() {
        let project = temp_dir("conflict");
        let path = project.to_str().expect("utf8");
        assert!(matches!(
            parse(["fluid-coding", path, "--workspace", path]),
            Err(AppError::Usage(_))
        ));
        assert!(matches!(
            parse(["fluid-coding", path, path]),
            Err(AppError::Usage(_))
        ));
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn rejects_missing_or_non_directory_project_paths() {
        let project = temp_dir("file");
        let file = project.join("not-a-dir");
        fs::write(&file, "x").expect("file");
        assert!(matches!(
            parse(["fluid-coding", "/definitely/not/a/fluid/project"]),
            Err(AppError::InvalidWorkspace(_))
        ));
        assert!(matches!(
            parse(["fluid-coding", "--workspace", file.to_str().expect("utf8")]),
            Err(AppError::InvalidWorkspace(_))
        ));
        let _ = fs::remove_dir_all(project);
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
    fn mcp_subcommand_is_only_the_first_argument() {
        let rest = mcp_args(["fluid-coding", "mcp", "--run", "r1"]).unwrap();
        assert_eq!(rest, ["--run", "r1"]);
        assert!(mcp_args(["fluid-coding"]).is_none());
        assert!(mcp_args(["fluid-coding", "--no-open", "mcp"]).is_none());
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
                print_url: true,
                workspace: None,
            }
        );
    }

    #[test]
    fn help_lists_the_workspace_arguments() {
        assert!(HELP.contains("[PROJECT_PATH]"));
        assert!(HELP.contains("--workspace"));
    }
}
