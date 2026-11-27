//! What a configured agent may do in its run, and the provider flags that grant it (ADR-0040).
//! Only a task worktree ever receives write access; the main checkout stays read-only.

use std::path::{Path, PathBuf};

use fluid_core::TrustMode;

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
}
