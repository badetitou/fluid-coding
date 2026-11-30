//! Reading and writing `.fluid/teams.json`. The file is the source of truth; a missing file is an
//! empty list, a malformed one is a typed error naming the path, and every write is a temp file in
//! the same directory, `fsync`, then `rename`.

use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use fluid_core::TeamsDocument;

#[derive(Debug, thiserror::Error)]
pub enum TeamsFileError {
    #[error("cannot read `{path}`: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("`{path}` is not a valid teams file: {source}")]
    Malformed {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("cannot write `{path}`: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

pub fn teams_path(workspace_root: &Path) -> PathBuf {
    workspace_root.join(".fluid").join("teams.json")
}

pub fn load_teams(workspace_root: &Path) -> Result<TeamsDocument, TeamsFileError> {
    let path = teams_path(workspace_root);
    let shown = path.display().to_string();
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(TeamsDocument::default());
        }
        Err(source) => {
            return Err(TeamsFileError::Read {
                path: shown,
                source,
            });
        }
    };
    serde_json::from_str(&text).map_err(|source| TeamsFileError::Malformed {
        path: shown,
        source,
    })
}

pub fn save_teams(workspace_root: &Path, teams: &TeamsDocument) -> Result<(), TeamsFileError> {
    let path = teams_path(workspace_root);
    let shown = path.display().to_string();
    let write_error = |source| TeamsFileError::Write {
        path: shown.clone(),
        source,
    };
    let dir = path.parent().unwrap_or(workspace_root);
    fs::create_dir_all(dir).map_err(write_error)?;
    let mut text = serde_json::to_string_pretty(teams)
        .map_err(|error| write_error(std::io::Error::other(error)))?;
    text.push('\n');
    // Each save gets its own temp file (process id + counter), so concurrent saves never share one.
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!(".teams.json.{}.{sequence}.tmp", std::process::id()));
    let written = (|| {
        let mut file = File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, &path)
    })();
    if let Err(source) = written {
        // Best effort: the write error is the one to report. A leftover temp file is never read
        // by a load, so a failed cleanup does not change the teams.
        let _ = fs::remove_file(&temp);
        return Err(write_error(source));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::{Team, TeamMember};

    fn root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("fluid-teams-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn missing_file_is_an_empty_list() {
        assert_eq!(
            load_teams(&root("missing")).expect("load"),
            TeamsDocument::default()
        );
    }

    #[test]
    fn saved_teams_reload_and_leave_no_temp_file() {
        let root = root("roundtrip");
        let doc = TeamsDocument {
            teams: vec![Team {
                id: "core".into(),
                name: "Core".into(),
                members: vec![TeamMember {
                    id: "a".into(),
                    role: "dev".into(),
                    provider_id: "opencode".into(),
                    model: Some("m".into()),
                    instructions: None,
                }],
                lead: Some("a".into()),
            }],
        };
        save_teams(&root, &doc).expect("save");
        save_teams(&root, &doc).expect("overwrite");
        assert_eq!(load_teams(&root).expect("load"), doc);
        let count = fs::read_dir(root.join(".fluid"))
            .expect("dir")
            .flatten()
            .count();
        assert_eq!(count, 1);
    }

    #[test]
    fn malformed_file_is_a_typed_error_with_the_path() {
        let root = root("bad");
        fs::create_dir_all(root.join(".fluid")).expect("dir");
        fs::write(teams_path(&root), "{ nope").expect("write");
        let error = load_teams(&root).expect_err("malformed");
        assert!(matches!(error, TeamsFileError::Malformed { .. }));
        assert!(error.to_string().contains("teams.json"));
    }
}
