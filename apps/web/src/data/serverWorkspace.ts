import type {
  AgentSession,
  ChangedFile,
  ChangesResponse,
  ChangeTreeNode,
  RepoView,
  ReviewCheck,
} from '@fluid-coding/contracts';
import type { HealthSnapshot } from '../app/health';
import type { CheckResult, FileChange, FileTreeNode, Session } from '../mock/data';
import type { WorkspaceData } from './workspace';

interface ServerSnapshotInput {
  health: HealthSnapshot;
  changes: ChangesResponse;
  checks: ReviewCheck[];
  sessions: AgentSession[];
  repo: RepoView;
}

function toFileChange(file: ChangedFile): FileChange {
  return {
    path: file.path,
    status: file.status,
    additions: file.additions,
    deletions: file.deletions,
    lines: file.lines.map((line) => ({
      kind: line.kind,
      ...(line.old !== undefined ? { old: line.old } : {}),
      ...(line.new !== undefined ? { new: line.new } : {}),
      text: line.text,
    })),
  };
}

function toFileTreeNode(node: ChangeTreeNode): FileTreeNode {
  return {
    path: node.path,
    label: node.label,
    kind: node.kind,
    ...(node.status !== undefined ? { status: node.status } : {}),
    additions: node.additions,
    deletions: node.deletions,
    files: node.files,
    children: node.children.map(toFileTreeNode),
  };
}

function toCheck(check: ReviewCheck): CheckResult {
  return {
    id: check.id,
    label: check.label,
    status: check.status,
    message: check.message ?? '',
    evidence: check.evidence,
  };
}

/**
 * Pure adapter from the Rust wire shapes to the view model the shell renders.
 * Every list comes from the server; a missing list is an empty list, never demo data.
 */
export function serverWorkspace(input: ServerSnapshotInput): WorkspaceData {
  const { health, changes, checks, sessions, repo } = input;
  return {
    source: health.dataSource,
    projectId: health.projectId,
    generation: health.generation,
    health,
    warnings: health.warnings,
    repo: {
      name: repo.name ?? health.projectId ?? 'workspace',
      owner: null,
      remoteUrl: repo.remoteUrl,
      branch: repo.branch,
      ahead: repo.ahead,
      base: repo.base,
      root: repo.root,
    },
    fileChanges: changes.files.map(toFileChange),
    fileTree: changes.tree.map(toFileTreeNode),
    checks: checks.map(toCheck),
    sessions: sessions.map((session): Session => session),
  };
}
