//! Durable `.fluid/tags/*.json` annotations. Invalid files are reported and skipped; a tag never
//! becomes graph evidence.

use std::{fs, path::Path};

use fluid_core::{
    Project, TagAssignment, namespaced_key, split_namespaced_key, validate_relative_path,
};

pub(crate) fn load(project: &Project, warnings: &mut Vec<String>) -> Vec<TagAssignment> {
    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut tags = Vec::new();

    for repo in repos {
        let directory = root
            .join(repo.local_path().unwrap_or("."))
            .join(".fluid")
            .join("tags");
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                warnings.push(format!("cannot read tags in repo `{}`: {error}", repo.key));
                continue;
            }
        };
        let mut names = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext == "json")
                    .then_some(name)
            })
            .collect::<Vec<_>>();
        names.sort();

        for name in names {
            let relative = format!(".fluid/tags/{name}");
            let file = match project.scope_path(&repo.key, &relative) {
                Ok(scoped) => scoped.absolute_path,
                Err(error) => {
                    warnings.push(format!("invalid tag path `{relative}`: {error}"));
                    continue;
                }
            };
            let text = match fs::read_to_string(&file) {
                Ok(text) => text,
                Err(error) => {
                    warnings.push(format!("cannot read tag `{relative}`: {error}"));
                    continue;
                }
            };
            let mut tag: TagAssignment = match serde_json::from_str(&text) {
                Ok(tag) => tag,
                Err(error) => {
                    warnings.push(format!("invalid tag `{relative}`: {error}"));
                    continue;
                }
            };
            if let Err(error) = tag.validate() {
                warnings.push(format!("invalid tag `{relative}`: {error}"));
                continue;
            }
            if let Some((owner, _)) = split_namespaced_key(&tag.target.key) {
                if owner != repo.key {
                    warnings.push(format!(
                        "tag `{relative}` targets repo `{owner}`, not `{}`; skipped",
                        repo.key
                    ));
                    continue;
                }
            } else {
                match namespaced_key(&repo.key, &tag.target.key) {
                    Ok(key) => tag.target.key = key,
                    Err(error) => {
                        warnings.push(format!("invalid tag `{relative}`: {error}"));
                        continue;
                    }
                }
            }
            prefix_file(&mut tag, &repo.key, &relative, warnings);
            tags.push(tag);
        }
    }
    tags.sort_by(|left, right| (&left.id, &left.target.key).cmp(&(&right.id, &right.target.key)));
    tags
}

fn prefix_file(
    tag: &mut TagAssignment,
    repo_key: &str,
    relative: &str,
    warnings: &mut Vec<String>,
) {
    let Some(file) = tag.target.file.as_deref() else {
        return;
    };
    if file.starts_with(&format!("{repo_key}/")) {
        return;
    }
    match validate_relative_path(file, false, "tag.target.file") {
        Ok(()) => tag.target.file = Some(format!("{repo_key}/{file}")),
        Err(error) => warnings.push(format!(
            "tag `{relative}` has an invalid target file `{file}`: {error}"
        )),
    }
}
