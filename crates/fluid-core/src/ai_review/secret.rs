//! Paths that look like they hold secrets (#319). The AI review sends the changed files to an agent
//! that may be a remote model, so a file whose name says "key", "credentials" or ".env" is left out of
//! what is sent, and the answer counts how many were. A name heuristic, not a secret scanner: a secret
//! pasted into an ordinary file still goes, which is why the idle notice says "looking".

/// Directory names whose whole content is credentials.
const SECRET_DIRS: &[&str] = &[".ssh", ".aws", ".gnupg", ".kube"];

/// File names (lower case) that are credentials by themselves.
const SECRET_NAMES: &[&str] = &[
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".htpasswd",
    ".git-credentials",
];

/// Prefixes of a lower-cased file name.
const SECRET_PREFIXES: &[&str] = &[
    ".env",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    "credentials",
    "secrets",
    "secret.",
];

/// Extensions of a lower-cased file name.
const SECRET_EXTENSIONS: &[&str] = &[".pem", ".key", ".p12", ".pfx", ".keystore", ".jks"];

/// Whether `path` (the diff's own, `/` separated) looks like a file of secrets.
pub fn is_secret_path(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_lowercase();
    let mut parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    let Some(name) = parts.pop() else {
        return false;
    };
    parts.iter().any(|dir| SECRET_DIRS.contains(dir))
        || SECRET_NAMES.contains(&name)
        || SECRET_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
        || SECRET_EXTENSIONS.iter().any(|ext| name.ends_with(ext))
}

#[cfg(test)]
mod tests {
    use super::is_secret_path;

    #[test]
    fn names_that_say_secret_are_left_out_in_any_case_and_any_folder() {
        for path in [
            ".env",
            "app/.env.local",
            "config/.ENV.production",
            "certs/server.pem",
            "deploy/tls.KEY",
            "home/.ssh/config",
            "keys/id_rsa",
            "keys/id_ed25519.pub",
            "aws/credentials",
            "src/credentials.json",
            "ops/secrets.yaml",
            "ops/secret.toml",
            ".npmrc",
            "store.p12",
        ] {
            assert!(is_secret_path(path), "{path}");
        }
    }

    #[test]
    fn ordinary_files_stay_in() {
        for path in [
            "src/env.rs",
            "src/environment.ts",
            "src/keyboard.ts",
            "docs/secretary.md",
            "src/credential_store.rs",
            "README.md",
            "",
        ] {
            assert!(!is_secret_path(path), "{path}");
        }
    }
}
