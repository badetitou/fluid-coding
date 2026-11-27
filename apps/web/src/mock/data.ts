export type LayerId = 'entry' | 'business' | 'persistence' | 'model' | 'util';

export interface Cell {
  id: string;
  layer: string;
  domain: string;
  size: number;
  changed?: boolean;
  distance?: number;
}

export interface Edge {
  from: string;
  to: string;
  weight: number;
}

export interface Glyph {
  key: string;
  name: string;
  kind: string;
  file: string;
  tags: string[];
  /** Set by the server for tests and build scripts; absent means architecture source. */
  role?: 'test' | 'build-script';
}

export interface DiffLine {
  kind: 'ctx' | 'add' | 'del' | 'hunk';
  old?: number;
  new?: number;
  text: string;
}

export interface FileChange {
  path: string;
  status: 'added' | 'modified' | 'deleted';
  additions: number;
  deletions: number;
  lines: DiffLine[];
}

/** Pre-shaped by the Rust core in server mode; demo mode carries the same wire shape as a fixture. */
export interface FileTreeNode {
  path: string;
  label: string;
  kind: 'folder' | 'file';
  status?: FileChange['status'];
  additions: number;
  deletions: number;
  files: number;
  children: FileTreeNode[];
}

export interface TagRow {
  id: string;
  target: string;
  kind: string;
  file: string;
  tags: Record<string, string | string[]>;
  note?: string;
  provenance: 'human' | 'agent' | 'rule' | 'import';
  status: 'accepted' | 'proposed' | 'orphaned';
  confidence?: number;
}

export interface CheckResult {
  id: string;
  label: string;
  status: 'pass' | 'warn' | 'fail';
  message: string;
  evidence: string[];
}

export interface Session {
  id: string;
  provider: string;
  /** Null when the run did not report its model. */
  model: string | null;
  title: string;
  status: 'review' | 'applied' | 'watching' | 'idle';
  files: number;
  /** Null when the run did not report line counts. */
  additions: number | null;
  deletions: number | null;
  note: string;
}

export { repo } from './repo';

export const layers: { id: string; label: string; order: number }[] = [
  { id: 'entry', label: 'entry', order: 0 },
  { id: 'business', label: 'business', order: 1 },
  { id: 'persistence', label: 'persistence', order: 2 },
  { id: 'model', label: 'model', order: 3 },
  { id: 'util', label: 'util', order: 4 },
];

export const domains = ['workspace', 'codegraph', 'tags', 'review', 'agents', 'views'];

const cell = (layer: LayerId, domain: string, size: number, extra: Partial<Cell> = {}): Cell => ({
  id: `${layer}:${domain}`,
  layer,
  domain,
  size,
  ...extra,
});

export const cells: Cell[] = [
  cell('entry', 'workspace', 2),
  cell('entry', 'codegraph', 1),
  cell('entry', 'tags', 1),
  cell('entry', 'review', 1),
  cell('entry', 'agents', 1),
  cell('entry', 'views', 2),
  cell('business', 'workspace', 3),
  cell('business', 'codegraph', 4, { changed: true }),
  cell('business', 'tags', 3, { changed: true }),
  cell('business', 'review', 3, { distance: 1 }),
  cell('business', 'agents', 3, { distance: 2 }),
  cell('business', 'views', 2),
  cell('persistence', 'workspace', 1),
  cell('persistence', 'codegraph', 2, { distance: 1 }),
  cell('persistence', 'tags', 2, { distance: 1 }),
  cell('persistence', 'review', 1),
  cell('persistence', 'agents', 2),
  cell('persistence', 'views', 1),
  cell('model', 'workspace', 2),
  cell('model', 'codegraph', 3, { distance: 1 }),
  cell('model', 'tags', 2),
  cell('model', 'review', 2),
  cell('model', 'agents', 2),
  cell('model', 'views', 2),
  cell('util', 'workspace', 1),
  cell('util', 'codegraph', 2),
  cell('util', 'tags', 1),
  cell('util', 'review', 1),
  cell('util', 'agents', 1),
  cell('util', 'views', 1),
];

export const edges: Edge[] = [
  { from: 'business:codegraph', to: 'persistence:codegraph', weight: 7 },
  { from: 'business:codegraph', to: 'business:review', weight: 4 },
  { from: 'business:codegraph', to: 'model:codegraph', weight: 6 },
  { from: 'business:tags', to: 'persistence:tags', weight: 5 },
  { from: 'business:tags', to: 'business:review', weight: 3 },
  { from: 'business:agents', to: 'business:codegraph', weight: 3 },
  { from: 'business:agents', to: 'business:tags', weight: 2 },
  { from: 'entry:workspace', to: 'business:workspace', weight: 4 },
  { from: 'business:workspace', to: 'business:codegraph', weight: 4 },
  { from: 'business:review', to: 'business:codegraph', weight: 3 },
  { from: 'business:views', to: 'business:codegraph', weight: 2 },
  { from: 'entry:views', to: 'business:views', weight: 3 },
  { from: 'business:workspace', to: 'persistence:workspace', weight: 2 },
  { from: 'business:agents', to: 'persistence:agents', weight: 2 },
  { from: 'business:review', to: 'persistence:review', weight: 1 },
];

const glyph = (name: string, kind: Glyph['kind'], file: string, tags: string[]): Glyph => ({
  key: `${file}#${name}`,
  name,
  kind,
  file,
  tags,
});

export const glyphs: Record<string, Glyph[]> = {
  'business:codegraph': [
    glyph('CodeGraphService', 'class', 'src/codegraph/CodeGraphService.ts', ['core', 'codegraph']),
    glyph('SymbolLinker', 'class', 'src/codegraph/SymbolLinker.ts', ['core', 'codegraph']),
    glyph('ImpactAnalyzer', 'class', 'src/review/ImpactAnalyzer.ts', ['core', 'review']),
    glyph('buildChangeBrief', 'function', 'src/review/ChangeBriefBuilder.ts', ['core', 'review']),
  ],
  'business:tags': [
    glyph('TagStore', 'class', 'src/tags/TagStore.ts', ['core', 'tags']),
    glyph('Taxonomy', 'class', 'src/tags/Taxonomy.ts', ['core', 'tags']),
    glyph('TagProposalService', 'class', 'src/tags/TagProposalService.ts', ['core', 'tags']),
    glyph('OrphanDetector', 'class', 'src/tags/OrphanDetector.ts', ['core', 'tags']),
  ],
  'business:review': [
    glyph('ChangeBriefBuilder', 'class', 'src/review/ChangeBriefBuilder.ts', ['core', 'review']),
    glyph('RiskAnalyzer', 'class', 'src/review/RiskAnalyzer.ts', ['core', 'review']),
    glyph('CheckRunner', 'class', 'src/review/CheckRunner.ts', ['core', 'review']),
  ],
  'business:agents': [
    glyph('AgentPort', 'interface', 'src/agents/AgentPort.ts', ['core', 'agents']),
    glyph('AgentSession', 'class', 'src/agents/AgentSession.ts', ['core', 'agents']),
    glyph('PatchProposal', 'class', 'src/agents/PatchProposal.ts', ['core', 'agents']),
  ],
  'business:workspace': [
    glyph('WorkspaceService', 'class', 'src/workspace/WorkspaceService.ts', ['core']),
    glyph('GitService', 'class', 'src/workspace/GitService.ts', ['core']),
    glyph('IndexScheduler', 'class', 'src/workspace/IndexScheduler.ts', ['core']),
  ],
  'business:views': [
    glyph('ViewRepository', 'class', 'src/views/ViewRepository.ts', ['core']),
    glyph('ViewRunner', 'class', 'src/views/ViewRunner.ts', ['core']),
  ],
  'entry:workspace': [
    glyph('WorkspaceServer', 'class', 'src/server/WorkspaceServer.ts', ['entry']),
    glyph('WorkspaceWatcher', 'class', 'src/server/WorkspaceWatcher.ts', ['entry']),
  ],
  'entry:views': [
    glyph('WebShell', 'class', 'src/app/Shell.tsx', ['entry']),
    glyph('StructureMap', 'class', 'src/components/StructureMap.tsx', ['entry']),
  ],
  'entry:agents': [glyph('AgentDock', 'class', 'src/layout/AgentDock.tsx', ['entry'])],
  'persistence:codegraph': [
    glyph('GraphCache', 'class', 'src/store/GraphCache.ts', ['persistence']),
    glyph('SqliteCodeStore', 'class', 'src/store/SqliteCodeStore.ts', ['persistence']),
  ],
  'persistence:tags': [
    glyph('TagFileStore', 'class', 'src/store/TagFileStore.ts', ['persistence']),
    glyph('TagIndex', 'class', 'src/store/TagIndex.ts', ['persistence']),
  ],
  'persistence:agents': [
    glyph('SessionLog', 'class', 'src/store/SessionLog.ts', ['persistence']),
    glyph('CheckpointStore', 'class', 'src/store/CheckpointStore.ts', ['persistence']),
  ],
  'model:codegraph': [
    glyph('CodeEntity', 'type', 'packages/contracts/src/code-graph.ts', ['contract']),
    glyph('CodeRelation', 'type', 'packages/contracts/src/code-graph.ts', ['contract']),
    glyph('CodeMatrix', 'type', 'packages/contracts/src/code-graph.ts', ['contract']),
  ],
  'model:tags': [
    glyph('TagAssignment', 'type', 'packages/contracts/src/tags.ts', ['contract']),
    glyph('Taxonomy', 'type', 'packages/contracts/src/tags.ts', ['contract']),
  ],
  'model:review': [
    glyph('ChangeBrief', 'type', 'packages/contracts/src/change-brief.ts', ['contract']),
    glyph('CheckResult', 'type', 'packages/contracts/src/change-brief.ts', ['contract']),
  ],
  'model:agents': [
    glyph('LanguageProvider', 'type', 'packages/contracts/src/language-provider.ts', ['contract']),
    glyph('PharoConfig', 'type', 'packages/contracts/src/language-provider.ts', ['contract']),
  ],
  'util:codegraph': [glyph('hashKey', 'function', 'src/util/hashKey.ts', ['util']), glyph('stableId', 'function', 'src/util/stableId.ts', ['util'])],
  'util:tags': [glyph('parsePharoKey', 'function', 'src/util/pharo.ts', ['util', 'pharo'])],
};

export const fileChanges: FileChange[] = [
  {
    path: 'src/tags/applyTag.ts',
    status: 'modified',
    additions: 12,
    deletions: 4,
    lines: [
      { kind: 'hunk', text: '@@ -1,7 +1,8 @@' },
      { kind: 'ctx', old: 1, new: 1, text: "import { tagAssignmentSchema } from '@fluid-coding/contracts';" },
      { kind: 'ctx', old: 2, new: 2, text: '' },
      { kind: 'ctx', old: 3, new: 3, text: 'export function applyTag(input: unknown) {' },
      { kind: 'ctx', old: 4, new: 4, text: '  const tag = tagAssignmentSchema.parse(input);' },
      { kind: 'del', old: 5, text: '  if (!tag.target) return tag;' },
      { kind: 'add', new: 5, text: "  if (!tag.target.key) throw new Error('A tag needs a stable key');" },
      { kind: 'add', new: 6, text: "  if (tag.status === 'rejected') return tag;" },
      { kind: 'ctx', old: 6, new: 7, text: "  return { ...tag, status: 'accepted' as const };" },
      { kind: 'ctx', old: 7, new: 8, text: '}' },
    ],
  },
  {
    path: 'src/tags/orphans.ts',
    status: 'added',
    additions: 18,
    deletions: 0,
    lines: [
      { kind: 'hunk', text: '@@ -0,0 +1,18 @@' },
      { kind: 'add', new: 1, text: "import type { TagAssignment } from '@fluid-coding/contracts';" },
      { kind: 'add', new: 2, text: '' },
      { kind: 'add', new: 3, text: '/** Tags whose stable key no longer resolves after a refactor. */' },
      { kind: 'add', new: 4, text: 'export function findOrphans(tags: TagAssignment[], keys: string[]) {' },
      { kind: 'add', new: 5, text: '  const known = new Set(keys);' },
      { kind: 'add', new: 6, text: '  return tags.filter((tag) => !known.has(tag.target.key));' },
      { kind: 'add', new: 7, text: '}' },
      { kind: 'add', new: 8, text: '' },
      { kind: 'add', new: 9, text: 'export function describeOrphans(orphans: TagAssignment[]) {' },
      { kind: 'add', new: 10, text: '  return orphans.map((tag) => `${tag.target.name} (${tag.id})`);' },
      { kind: 'add', new: 11, text: '}' },
    ],
  },
  {
    path: 'src/codegraph/SymbolLinker.ts',
    status: 'modified',
    additions: 12,
    deletions: 13,
    lines: [
      { kind: 'hunk', text: '@@ -8,9 +8,10 @@' },
      { kind: 'ctx', old: 8, new: 8, text: 'export class SymbolLinker {' },
      { kind: 'ctx', old: 9, new: 9, text: '  link(modelKey: string, structureKey: string) {' },
      { kind: 'del', old: 10, text: '    return modelKey === structureKey;' },
      { kind: 'add', new: 10, text: '    const byScip = this.byScip.get(modelKey);' },
      { kind: 'add', new: 11, text: '    if (byScip) return byScip;' },
      { kind: 'add', new: 12, text: '    return this.byFileAndName.get(structureKey) ?? null;' },
      { kind: 'ctx', old: 11, new: 13, text: '  }' },
      { kind: 'ctx', old: 12, new: 14, text: '}' },
    ],
  },
];

export const fileTree: FileTreeNode[] = [
  {
    path: 'src',
    label: 'src/',
    kind: 'folder',
    additions: 42,
    deletions: 17,
    files: 3,
    children: [
      {
        path: 'src/codegraph',
        label: 'codegraph/',
        kind: 'folder',
        additions: 12,
        deletions: 13,
        files: 1,
        children: [
          {
            path: 'src/codegraph/SymbolLinker.ts',
            label: 'SymbolLinker.ts',
            kind: 'file',
            status: 'modified',
            additions: 12,
            deletions: 13,
            files: 1,
            children: [],
          },
        ],
      },
      {
        path: 'src/tags',
        label: 'tags/',
        kind: 'folder',
        additions: 30,
        deletions: 4,
        files: 2,
        children: [
          {
            path: 'src/tags/applyTag.ts',
            label: 'applyTag.ts',
            kind: 'file',
            status: 'modified',
            additions: 12,
            deletions: 4,
            files: 1,
            children: [],
          },
          {
            path: 'src/tags/orphans.ts',
            label: 'orphans.ts',
            kind: 'file',
            status: 'added',
            additions: 18,
            deletions: 0,
            files: 1,
            children: [],
          },
        ],
      },
    ],
  },
];

export const tags: TagRow[] = [
  {
    id: 'tagstore-a1b2c3',
    target: 'TagStore',
    kind: 'class',
    file: 'src/tags/TagStore.ts',
    tags: { layer: 'business', domain: 'tags', concern: ['core'] },
    note: 'Owns tag persistence; must not call entry points.',
    provenance: 'human',
    status: 'accepted',
  },
  {
    id: 'symbollinker-d4e5f6',
    target: 'SymbolLinker',
    kind: 'class',
    file: 'src/codegraph/SymbolLinker.ts',
    tags: { layer: 'business', domain: 'codegraph', concern: ['core'] },
    note: 'SCIP key first; file+name fallback with a confidence badge.',
    provenance: 'human',
    status: 'accepted',
  },
  {
    id: 'codegraphservice-0a1b2c',
    target: 'CodeGraphService',
    kind: 'class',
    file: 'src/codegraph/CodeGraphService.ts',
    tags: { layer: 'business', domain: 'codegraph', concern: ['core'] },
    provenance: 'human',
    status: 'accepted',
  },
  {
    id: 'graphcache-3d4e5f',
    target: 'GraphCache',
    kind: 'class',
    file: 'src/store/GraphCache.ts',
    tags: { layer: 'persistence', domain: 'codegraph', concern: ['performance'] },
    note: 'Disposable; rebuilt from the generation id.',
    provenance: 'human',
    status: 'accepted',
  },
  {
    id: 'changebriefbuilder-6a7b8c',
    target: 'ChangeBriefBuilder',
    kind: 'class',
    file: 'src/review/ChangeBriefBuilder.ts',
    tags: { layer: 'business', domain: 'review', concern: ['core'] },
    provenance: 'human',
    status: 'accepted',
  },
  {
    id: 'tagassignment-9d0e1f',
    target: 'TagAssignment',
    kind: 'type',
    file: 'packages/contracts/src/tags.ts',
    tags: { layer: 'model', domain: 'tags', concern: ['contract'] },
    provenance: 'human',
    status: 'accepted',
  },
  {
    id: 'impactanalyzer-2a3b4c',
    target: 'ImpactAnalyzer',
    kind: 'class',
    file: 'src/review/ImpactAnalyzer.ts',
    tags: { layer: 'business', domain: 'review', concern: ['core'] },
    note: 'Agent proposal: computes distance-weighted impact from the call graph.',
    provenance: 'agent',
    status: 'proposed',
    confidence: 0.82,
  },
  {
    id: 'workspacewatcher-5d6e7f',
    target: 'WorkspaceWatcher',
    kind: 'class',
    file: 'src/server/WorkspaceWatcher.ts',
    tags: { layer: 'entry', domain: 'workspace', concern: ['performance'] },
    note: 'Agent proposal: debounce file events before re-indexing.',
    provenance: 'agent',
    status: 'proposed',
    confidence: 0.71,
  },
  {
    id: 'orphandetector-8a9b0c',
    target: 'OrphanDetector',
    kind: 'class',
    file: 'src/tags/OrphanDetector.ts',
    tags: { layer: 'business', domain: 'tags', concern: ['core'] },
    note: 'Agent proposal: created by the orphan-detection session.',
    provenance: 'agent',
    status: 'proposed',
    confidence: 0.88,
  },
  {
    id: 'old-cartstore-1f2e3d',
    target: 'CartStore',
    kind: 'class',
    file: 'src/legacy/CartStore.ts',
    tags: { layer: 'business', domain: 'tags', concern: ['legacy'] },
    note: 'Target key no longer resolves after the rename to TagStore.',
    provenance: 'human',
    status: 'orphaned',
  },
  {
    id: 'old-watcher-4c5b6a',
    target: 'FileWatcher',
    kind: 'class',
    file: 'src/server/FileWatcher.ts',
    tags: { layer: 'entry', domain: 'workspace', concern: ['performance'] },
    note: 'Moved to WorkspaceWatcher; key changed.',
    provenance: 'human',
    status: 'orphaned',
  },
];

export const checks: CheckResult[] = [
  {
    id: 'layer/business-tags-entry',
    label: 'Layer rule',
    status: 'fail',
    message: 'business/tags must not depend on entry/workspace',
    evidence: ['TagStore imports WorkspaceServer', 'src/tags/TagStore.ts:12'],
  },
  {
    id: 'cycle/codegraph-review',
    label: 'Domain cycle',
    status: 'warn',
    message: 'business/codegraph ↔ business/review',
    evidence: ['CodeGraphService → ChangeBriefBuilder', 'ChangeBriefBuilder → ImpactAnalyzer'],
  },
  {
    id: 'tag/orphans',
    label: 'Orphaned tags',
    status: 'warn',
    message: '2 tags no longer resolve',
    evidence: ['CartStore', 'FileWatcher'],
  },
  {
    id: 'tests/typecheck',
    label: 'Typecheck',
    status: 'pass',
    message: 'pnpm -r typecheck',
    evidence: [],
  },
];

export const sessions: Session[] = [
  {
    id: 's1',
    provider: 'claude-code',
    model: 'sonnet',
    title: 'Add tag orphan detection',
    status: 'review',
    files: 3,
    additions: 42,
    deletions: 17,
    note: 'Ready for review · 1 new check',
  },
  {
    id: 's2',
    provider: 'opencode',
    model: 'deepseek',
    title: 'Structure impact overlay',
    status: 'applied',
    files: 4,
    additions: 120,
    deletions: 31,
    note: 'Applied · 2 checks failing',
  },
  {
    id: 's3',
    provider: 'external',
    model: 'working tree',
    title: 'Unattributed changes',
    status: 'watching',
    files: 1,
    additions: 3,
    deletions: 1,
    note: 'No session registered · ask for a review',
  },
];

export const agentMessages = [
  { role: 'user' as const, text: 'Add orphan detection for tags after a refactor.' },
  {
    role: 'assistant' as const,
    text: "I'll add an orphan detector and wire it into the tag store. It compares each tag target key with the current graph and reports the ones that no longer resolve.",
  },
  { role: 'tool' as const, text: 'fluid.get_relations · TagStore · 3 callers' },
  { role: 'tool' as const, text: 'structure.impact · working tree · 2 cells changed, 5 impacted' },
  { role: 'proposal' as const, text: 'Add tag orphan detection' },
  {
    role: 'assistant' as const,
    text: 'Ready for review. business/tags and persistence/tags change; entry/workspace is impacted at distance 2.',
  },
];

export const languages = [
  { id: 'typescript', label: 'TypeScript', mode: 'static', status: 'indexed', detail: 'Model + Structure' },
  { id: 'java', label: 'Java', mode: 'static', status: 'available', detail: 'SCIP on demand' },
  { id: 'pharo', label: 'Pharo', mode: 'live', status: 'not-running', detail: 'PLexus · local' },
];
