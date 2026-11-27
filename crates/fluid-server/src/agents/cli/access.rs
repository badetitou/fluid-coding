//! What a configured agent may do in its run, and the provider flags that grant it (ADR-0040).
//! Only a task worktree ever receives write access; the main checkout stays read-only.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fluid_core::{AttachmentRef, AttachmentStatus, TrustMode};

/// Where an agent process runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Workdir {
    /// The active project's checkout, which may hold the user's uncommitted work.
    Project(PathBuf),
    /// An isolated git worktree created by Start Work for one task.
    TaskWorktree(PathBuf),
}

impl Workdir {
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Project(path) | Self::TaskWorktree(path) => path,
        }
    }
}

/// Access level resolved from the trust mode and the working directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    /// Read the repository, answer with patch proposals.
    ReadOnly,
    /// Edit files in the task worktree.
    Edit,
    /// Edit files and run commands (checks, commit) in the task worktree.
    EditAndRun,
}

impl Access {
    pub(crate) fn resolve(trust: TrustMode, workdir: Option<&Workdir>) -> Self {
        match (trust, workdir) {
            (TrustMode::Edit, Some(Workdir::TaskWorktree(_))) => Self::Edit,
            (TrustMode::Auto, Some(Workdir::TaskWorktree(_))) => Self::EditAndRun,
            _ => Self::ReadOnly,
        }
    }
}

/// One flag a provider needs: the names that mean the user already set it, and the argv to add.
struct Grant {
    names: &'static [&'static str],
    args: &'static [&'static str],
}

const CLAUDE_EDIT: Grant = Grant {
    names: &["--permission-mode", "--dangerously-skip-permissions"],
    args: &["--permission-mode", "acceptEdits"],
};
// `--allowedTools` is variadic: only the `=` form keeps the prompt that follows as the prompt.
// A permission mode chosen by the user (for example `plan`) also suppresses shell access.
const CLAUDE_RUN: Grant = Grant {
    names: &[
        "--allowedTools",
        "--allowed-tools",
        "--permission-mode",
        "--dangerously-skip-permissions",
    ],
    args: &["--allowedTools=Bash"],
};
const OPENCODE_AUTO: Grant = Grant {
    names: &["--auto"],
    args: &["--auto"],
};

fn grants(provider_id: &str, access: Access) -> &'static [Grant] {
    match (provider_id, access) {
        (_, Access::ReadOnly) => &[],
        ("claude", Access::Edit) => &[CLAUDE_EDIT],
        ("claude", Access::EditAndRun) => &[CLAUDE_EDIT, CLAUDE_RUN],
        // opencode edits without flags; `--auto` also approves shell, so only edit + run gets it.
        ("opencode", Access::EditAndRun) => &[OPENCODE_AUTO],
        _ => &[],
    }
}

/// Extra argv for the provider, inserted before the prompt. A flag already present in the user's
/// command wins, so an override in General settings is never contradicted.
pub(crate) fn permission_args(provider_id: &str, access: Access, argv: &[String]) -> Vec<String> {
    let present = |name: &str| {
        argv.iter()
            .any(|arg| arg == name || arg.starts_with(&format!("{name}=")))
    };
    grants(provider_id, access)
        .iter()
        .filter(|grant| !grant.names.iter().any(|name| present(name)))
        .flat_map(|grant| grant.args.iter().map(|arg| (*arg).to_string()))
        .collect()
}

/// Read access for the files a message attaches (ADR-0049). Claude Code only reads outside its working
/// directory when that directory is granted, so each folder of a ready attachment gets one
/// `--add-dir=<dir>`. The `=` form keeps the prompt that follows from being read as a directory. Other
/// providers get nothing here: their reads of these files are not granted by the server.
pub(crate) fn attachment_dir_args(provider_id: &str, attachments: &[AttachmentRef]) -> Vec<String> {
    if provider_id != "claude" {
        return Vec::new();
    }
    let folders: BTreeSet<String> = attachments
        .iter()
        .filter(|attachment| attachment.status == Some(AttachmentStatus::Ready))
        .filter_map(|attachment| Path::new(&attachment.absolute_path).parent())
        .map(|folder| folder.to_string_lossy().into_owned())
        .collect();
    folders
        .into_iter()
        .map(|folder| format!("--add-dir={folder}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worktree() -> Workdir {
        Workdir::TaskWorktree(PathBuf::from("/repo/.fluid-coding/worktrees/local-1"))
    }

    fn argv(command: &str) -> Vec<String> {
        command.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn only_a_task_worktree_gets_write_access() {
        let project = Workdir::Project(PathBuf::from("/repo"));
        for trust in [TrustMode::Propose, TrustMode::Edit, TrustMode::Auto] {
            assert_eq!(Access::resolve(trust, Some(&project)), Access::ReadOnly);
            assert_eq!(Access::resolve(trust, None), Access::ReadOnly);
        }
        let tree = worktree();
        assert_eq!(
            Access::resolve(TrustMode::Propose, Some(&tree)),
            Access::ReadOnly
        );
        assert_eq!(Access::resolve(TrustMode::Edit, Some(&tree)), Access::Edit);
        assert_eq!(
            Access::resolve(TrustMode::Auto, Some(&tree)),
            Access::EditAndRun
        );
    }

    #[test]
    fn read_only_adds_no_flag() {
        for provider in ["claude", "opencode", "codex", "copilot", "ollama"] {
            assert!(permission_args(provider, Access::ReadOnly, &[]).is_empty());
        }
    }

    #[test]
    fn claude_gets_accept_edits_and_bash_in_the_equals_form() {
        let base = argv("claude -p --output-format json");
        assert_eq!(
            permission_args("claude", Access::Edit, &base),
            ["--permission-mode", "acceptEdits"]
        );
        assert_eq!(
            permission_args("claude", Access::EditAndRun, &base),
            ["--permission-mode", "acceptEdits", "--allowedTools=Bash"]
        );
    }

    #[test]
    fn opencode_auto_approves_only_edit_and_run() {
        let base = argv("opencode run --format json");
        assert!(permission_args("opencode", Access::Edit, &base).is_empty());
        assert_eq!(
            permission_args("opencode", Access::EditAndRun, &base),
            ["--auto"]
        );
    }

    #[test]
    fn a_flag_in_the_saved_command_wins() {
        let custom = argv("claude -p --permission-mode plan --allowedTools=Read");
        assert!(permission_args("claude", Access::EditAndRun, &custom).is_empty());
        let skip = argv("claude -p --dangerously-skip-permissions");
        assert!(permission_args("claude", Access::EditAndRun, &skip).is_empty());
        let plan = argv("claude -p --permission-mode plan");
        assert!(permission_args("claude", Access::EditAndRun, &plan).is_empty());
        let auto = argv("opencode run --auto --format json");
        assert!(permission_args("opencode", Access::EditAndRun, &auto).is_empty());
    }

    #[test]
    fn providers_without_verified_flags_get_none() {
        for provider in ["codex", "copilot", "ollama"] {
            assert!(permission_args(provider, Access::EditAndRun, &[]).is_empty());
        }
    }

    #[test]
    fn claude_may_read_the_folder_of_each_ready_attachment_only() {
        let reference = |path: &str, status| AttachmentRef {
            id: path.into(),
            name: "f".into(),
            absolute_path: path.into(),
            media_type: "application/pdf".into(),
            size_bytes: None,
            modified_at: None,
            status: Some(status),
        };
        let attachments = [
            reference("/Users/me/Documents/spec.pdf", AttachmentStatus::Ready),
            reference("/Users/me/Documents/other.pdf", AttachmentStatus::Ready),
            reference("/Users/me/Movies/demo.mp4", AttachmentStatus::Unsupported),
            reference("/Users/me/Desktop/gone.png", AttachmentStatus::Missing),
        ];
        assert_eq!(
            attachment_dir_args("claude", &attachments),
            vec!["--add-dir=/Users/me/Documents".to_string()]
        );
        assert!(attachment_dir_args("opencode", &attachments).is_empty());
        assert!(attachment_dir_args("claude", &[]).is_empty());
    }
}
