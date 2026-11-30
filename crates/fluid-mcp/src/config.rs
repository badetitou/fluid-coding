//! Command line and environment for `fluid-coding mcp`.

use std::time::Duration;

use crate::error::BridgeError;

pub const USAGE: &str = "usage: fluid-coding mcp --server <url> --run <run-id> [--timeout-secs <n>]\n\
  the bearer token is read from the FLUID_MCP_TOKEN environment variable";

/// Environment variable carrying the per-run bearer token. Never accepted in argv.
pub const TOKEN_ENV: &str = "FLUID_MCP_TOKEN";

#[derive(Clone, PartialEq, Eq)]
pub struct BridgeConfig {
    /// Base URL of the running fluid-server, for example `http://127.0.0.1:4200`.
    pub server: String,
    pub run: String,
    pub token: String,
    /// Overall time allowed for one delegation. `None` waits as long as the member works.
    pub timeout: Option<Duration>,
}

impl std::fmt::Debug for BridgeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BridgeConfig")
            .field("server", &self.server)
            .field("run", &self.run)
            .field("token", &"<redacted>")
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl BridgeConfig {
    /// Parse the arguments that follow `mcp`. `token` is the value of [`TOKEN_ENV`].
    pub fn parse<I, S>(args: I, token: Option<String>) -> Result<Self, BridgeError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let (mut server, mut run, mut timeout) = (None, None, None);
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let arg = arg.as_ref();
            let (flag, inline) = match arg.split_once('=') {
                Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_owned())),
                _ => (arg, None),
            };
            let slot = match flag {
                "--server" | "--run" | "--timeout-secs" => flag,
                other => return Err(BridgeError::usage(format!("unknown argument `{other}`"))),
            };
            let value = match inline {
                Some(value) => value,
                None => args
                    .next()
                    .map(|v| v.as_ref().to_owned())
                    .ok_or_else(|| BridgeError::usage(format!("`{slot}` needs a value")))?,
            };
            match slot {
                "--server" => server = Some(value),
                "--run" => run = Some(value),
                _ => {
                    let secs = value.parse::<u64>().map_err(|_| {
                        BridgeError::usage(format!("invalid `--timeout-secs` value `{value}`"))
                    })?;
                    // Zero means no timeout, like the default.
                    timeout = (secs > 0).then(|| Duration::from_secs(secs));
                }
            }
        }
        let server = non_empty(server, "--server")?;
        let run = non_empty(run, "--run")?;
        let token = token
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| BridgeError::usage(format!("{TOKEN_ENV} is not set")))?;
        Ok(Self {
            server: server.trim_end_matches('/').to_owned(),
            run,
            token,
            timeout,
        })
    }
}

fn non_empty(value: Option<String>, flag: &str) -> Result<String, BridgeError> {
    value
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| BridgeError::usage(format!("missing required `{flag}`")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tok() -> Option<String> {
        Some("secret".into())
    }

    #[test]
    fn parses_both_flag_forms() {
        let cfg = BridgeConfig::parse(["--server", "http://x:1/", "--run=r1"], tok()).unwrap();
        assert_eq!(cfg.server, "http://x:1");
        assert_eq!(cfg.run, "r1");
        assert_eq!(cfg.timeout, None);
        let cfg = BridgeConfig::parse(["--server=u", "--run=r", "--timeout-secs=60"], tok());
        assert_eq!(cfg.unwrap().timeout, Some(Duration::from_secs(60)));
    }

    #[test]
    fn rejects_missing_pieces_and_unknown_flags() {
        assert!(BridgeConfig::parse(["--run", "r"], tok()).is_err());
        assert!(BridgeConfig::parse(["--server", "u"], tok()).is_err());
        assert!(BridgeConfig::parse(["--server", "u", "--run", "r"], None).is_err());
        assert!(BridgeConfig::parse(["--server", "u", "--run", "r"], Some(" ".into())).is_err());
        assert!(BridgeConfig::parse(["--server", "u", "--run"], tok()).is_err());
        assert!(BridgeConfig::parse(["--token", "x"], tok()).is_err());
        assert!(
            BridgeConfig::parse(
                ["--server", "u", "--run", "r", "--timeout-secs", "x"],
                tok()
            )
            .is_err()
        );
    }

    #[test]
    fn debug_never_prints_the_token() {
        let cfg = BridgeConfig::parse(["--server", "u", "--run", "r"], tok()).unwrap();
        assert!(!format!("{cfg:?}").contains("secret"));
    }
}
