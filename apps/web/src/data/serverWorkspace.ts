import type {
  AgentSession,
  ChangedFile,
  ChangesResponse,
  ChangeTreeNode,
  RepoView,
  CodeGraph,
  CodeMatrix,
  Impact,
  ReviewCheck,
  TagAssignment,
} from '@fluid-coding/contracts';
import type { HealthSnapshot } from '../app/health';
import type {
  Cell,
  CheckResult,
  Edge,
  FileChange,
  FileTreeNode,
  Glyph,
  Session,
  TagRow,
} from '../mock/data';
import type { WorkspaceData } from './workspace';

export interface ServerSnapshotInput {
  health: HealthSnapshot;
  matrix: CodeMatrix;
  impact: Impact;
  graph: CodeGraph;
  tags: TagAssignment[];
  changes: ChangesResponse;
  checks: ReviewCheck[];
  sessions: AgentSession[];
  repo: RepoView;
}

function tagValues(assignment: TagAssignment | undefined): string[] {
  if (!assignment) return [];
  return Object.values(assignment.tags).flatMap((value) => (Array.isArray(value) ? value : [value]));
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
  const { health, matrix, impact, graph, tags: assignments, changes, checks, sessions, repo } = input;
  const changed = new Set(impact.changedCells);
  const distance = new Map(impact.impactedCells.map((cell) => [cell.id, cell.distance]));
  const entities = new Map(graph.entities.map((entity) => [entity.key, entity]));
  const assignmentByKey = new Map(assignments.map((assignment) => [assignment.target.key, assignment]));

  const cells: Cell[] = matrix.cells.map((cell) => ({
    id: cell.id,
    layer: cell.layer,
    domain: cell.domain,
    size: cell.size,
    changed: changed.has(cell.id),
    ...(distance.has(cell.id) ? { distance: distance.get(cell.id) } : {}),
  }));

  const glyphs: Record<string, Glyph[]> = {};
  for (const cell of matrix.cells) {
    glyphs[cell.id] = cell.symbolKeys.flatMap((key) => {
      const entity = entities.get(key);
      if (!entity) return [];
      return [
        {
          key,
          name: entity.name,
          kind: entity.kind,
          file: entity.file ?? '',
          tags: tagValues(assignmentByKey.get(key)),
          ...(entity.role === 'test' || entity.role === 'build-script' ? { role: entity.role } : {}),
        },
      ];
    });
  }

  const tags: TagRow[] = assignments.flatMap((assignment) =>
    assignment.status === 'rejected'
      ? []
      : [
          {
            id: assignment.id,
            target: assignment.target.name,
            kind: assignment.target.kind,
            file: assignment.target.file ?? '',
            tags: assignment.tags,
            ...(assignment.note !== undefined ? { note: assignment.note } : {}),
            provenance: assignment.provenance.by,
            status: assignment.status,
            ...(assignment.provenance.confidence !== undefined
              ? { confidence: assignment.provenance.confidence }
              : {}),
          },
        ],
  );

  const edges: Edge[] = matrix.edges.map((edge) => ({
    from: edge.from,
    to: edge.to,
    weight: edge.weight,
  }));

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
    layers: matrix.layers,
    domains: matrix.domains,
    cells,
    edges,
    glyphs,
    tags,
    fileChanges: changes.files.map(toFileChange),
    fileTree: changes.tree.map(toFileTreeNode),
    checks: checks.map(toCheck),
    sessions: sessions.map((session): Session => session),
  };
}
