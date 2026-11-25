use crate::{assets, error::AppError};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// Extracts the embedded web assets into `~/.cache/fluid-coding/web-<hash>`.
pub(crate) fn extract() -> Result<PathBuf, AppError> {
    let home = env::var("HOME").map_err(|_| AppError::NoHome)?;
    let dir = PathBuf::from(home)
        .join(".cache")
        .join("fluid-coding")
        .join(format!("web-{}", assets::fingerprint()));
    fs::create_dir_all(&dir)?;
    write_assets(&dir, assets::all())?;
    Ok(dir)
}

fn write_assets(dir: &Path, assets: &[assets::EmbeddedAsset]) -> Result<(), AppError> {
    for asset in assets {
        let relative = asset.path.trim_start_matches('/');
        let target = dir.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        if fs::read(&target).ok().as_deref() != Some(asset.bytes) {
            fs::write(&target, asset.bytes)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            let path = env::temp_dir().join(format!(
                "fluid-coding-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .expect("clock")
                    .as_nanos()
            ));
            fs::create_dir_all(&path).expect("scratch dir");
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn writes_nested_assets_and_is_idempotent() {
        let scratch = Scratch::new("extract");
        let files = [
            assets::EmbeddedAsset {
                path: "/index.html",
                bytes: b"<h1>fluid-coding</h1>",
            },
            assets::EmbeddedAsset {
                path: "/assets/app.js",
                bytes: b"console.log(1)",
            },
        ];

        write_assets(&scratch.0, &files).unwrap();
        assert_eq!(
            fs::read(scratch.0.join("assets/app.js")).unwrap(),
            b"console.log(1)"
        );

        fs::write(scratch.0.join("assets/app.js"), b"stale").unwrap();
        write_assets(&scratch.0, &files).unwrap();
        assert_eq!(
            fs::read(scratch.0.join("assets/app.js")).unwrap(),
            b"console.log(1)"
        );
    }
}
