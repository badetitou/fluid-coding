//! What an agent may do in its run (ADR-0040). Permissions are answered over ACP from this level.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn worktree() -> Workdir {
        Workdir::TaskWorktree(PathBuf::from("/repo/.fluid-coding/worktrees/local-1"))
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
}
