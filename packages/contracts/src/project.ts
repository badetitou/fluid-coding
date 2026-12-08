import { z } from 'zod';
import { trustModeSchema } from './trust';

// Mirrors `fluid_core::projects` and `fluid_server::projects` (ADR-0014, ADR-0052).
// Rust owns the domain; zod validates the untrusted web/CLI boundary.

const ID_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$/;
const REPO_KEY_PATTERN = /^[a-z0-9][a-z0-9._-]{0,63}$/;
const NAMESPACED_KEY_PATTERN = /^[a-z0-9][a-z0-9._-]{0,63}::\S+$/;

const isRelativePath = (value: string, allowRootDot: boolean): boolean => {
  if (value.length === 0 || value.trim() !== value) return false;
  if (value.startsWith('/') || value.includes('\\')) return false;
  if (/^[A-Za-z]:/.test(value)) return false;
  const segments = value.split('/');
  if (segments.some((segment) => segment === '' || segment === '..')) return false;
  if (segments.some((segment) => segment === '.')) return allowRootDot && segments.length === 1;
  return true;
};

const isHost = (value: string): boolean => {
  const host = value.split(':')[0] ?? '';
  return host.length > 0 && host.length <= 255 && !host.includes('/') && !host.includes('@');
};

/** Lexical mirror of `fluid_core::validate_remote_repo_url`: no DNS, network or filesystem. */
const isRemoteRepoUrl = (value: string): boolean => {
  const remote = value.trim();
  if (!remote || remote.length > 512 || /\s/.test(remote)) return false;
  let path: string;
  if (remote.startsWith('git@')) {
    const separator = remote.indexOf(':', 4);
    if (separator < 0 || !isHost(remote.slice(4, separator))) return false;
    path = remote.slice(separator + 1);
  } else {
    const schemeEnd = remote.indexOf('://');
    if (schemeEnd < 0) return false;
    if (!['http', 'https', 'ssh', 'git'].includes(remote.slice(0, schemeEnd).toLowerCase())) {
      return false;
    }
    const rest = remote.slice(schemeEnd + 3);
    const slash = rest.indexOf('/');
    if (slash < 0 || !isHost((rest.slice(0, slash).split('@').pop() ?? ''))) return false;
    path = rest.slice(slash + 1);
  }
  if (/[?#]/.test(path)) return false;
  const segments = path.replace(/\/+$/, '').replace(/\.git$/, '').split('/');
  return (
    segments.length >= 2 &&
    segments.every(
      (segment) =>
        segment.length > 0 && segment !== '.' && segment !== '..' && !segment.includes('@'),
    )
  );
};

export const projectIdSchema = z.string().regex(ID_PATTERN, 'invalid project id');
export type ProjectId = z.infer<typeof projectIdSchema>;

export const repoKeySchema = z.string().regex(REPO_KEY_PATTERN, 'invalid repoKey');
export type RepoKey = z.infer<typeof repoKeySchema>;

export const namespacedKeySchema = z.string().regex(NAMESPACED_KEY_PATTERN, 'invalid namespaced key');
export type NamespacedKey = z.infer<typeof namespacedKeySchema>;

export const projectTrustSchema = trustModeSchema;
export type ProjectTrust = z.infer<typeof projectTrustSchema>;

export const projectKindSchema = z.enum(['local', 'pharo']).default('local');
export type ProjectKind = z.infer<typeof projectKindSchema>;

export const filePathSchema = z
  .string()
  .refine((value) => isRelativePath(value, false), 'path must be relative and stay inside the repo');
export type FilePath = z.infer<typeof filePathSchema>;

export const repoPathSchema = z
  .string()
  .refine(
    (value) => isRelativePath(value, true),
    'repo path must be relative; only `.` denotes the workspace root',
  );
export type RepoPath = z.infer<typeof repoPathSchema>;

export const remoteRepoUrlSchema = z
  .string()
  .refine(isRemoteRepoUrl, 'repo URL must name a remote git repository');
export type RemoteRepoUrl = z.infer<typeof remoteRepoUrlSchema>;

export const DEFAULT_PHARO_PROJECT = '.';
export const DEFAULT_PHARO_COMMAND = [
  'npx',
  '--yes',
  '@evref-bl/plexus',
  'mcp',
  '--project',
  DEFAULT_PHARO_PROJECT,
] as const;

const nonBlank = z.string().refine((value) => value.trim().length > 0, 'must not be blank');

/** Pure PLexus declaration. Upper layers own the process and MCP implementation. */
export const projectPharoConfigSchema = z.object({
  mode: z.literal('plexus'),
  command: z.array(nonBlank).default([...DEFAULT_PHARO_COMMAND]),
  project: nonBlank.default(DEFAULT_PHARO_PROJECT),
});
export type ProjectPharoConfig = z.infer<typeof projectPharoConfigSchema>;

export const repoSchema = z.object({
  key: repoKeySchema,
  path: repoPathSchema.nullish(),
  remoteUrl: remoteRepoUrlSchema.nullish(),
  defaultBranch: nonBlank.nullish(),
  languages: z.array(nonBlank).default([]),
  trust: projectTrustSchema.nullish(),
  trusted: z.boolean().default(true),
});
export type Repo = z.infer<typeof repoSchema>;

// Finding verification (#296): the test command and the budget live in the project config only.
// Bounds mirror fluid_core::verification (`MAX_*`); the server clamps again.
export const verificationSettingsSchema = z.object({
  testCommand: z.array(nonBlank).default([]),
  agent: nonBlank.optional(),
  maxFindings: z.number().int().min(1).max(25).optional(),
  findingTimeoutSecs: z.number().int().min(1).max(1800).optional(),
  totalTimeoutSecs: z.number().int().min(1).max(3600).optional(),
});
export type VerificationSettings = z.infer<typeof verificationSettingsSchema>;

// AI review (#319): the budget of one run, in the project config only (loopback edits). Bounds mirror
// fluid_core::ai_review (`MAX_*`); the server clamps again.
export const aiReviewSettingsSchema = z.object({
  maxFiles: z.number().int().min(1).max(200).optional(),
  maxDiffBytes: z.number().int().min(1024).max(2097152).optional(),
  timeoutSecs: z.number().int().min(1).max(1800).optional(),
  maxFindings: z.number().int().min(1).max(200).optional(),
});
export type AiReviewSettings = z.infer<typeof aiReviewSettingsSchema>;

export const projectSettingsSchema = z.object({
  defaultTrust: projectTrustSchema.default('task'),
  plugins: z.array(nonBlank).default([]),
  tags: z.array(nonBlank).default([]),
  taskProviders: z.array(nonBlank).default([]),
  verification: verificationSettingsSchema.optional(),
  aiReview: aiReviewSettingsSchema.optional(),
});
export type ProjectSettings = z.infer<typeof projectSettingsSchema>;

// Typed extension point only: no cross-repo edge is inferred by this slice.
export const repoRelationKindSchema = z.enum(['dependency', 'import', 'unknown']);
export type RepoRelationKind = z.infer<typeof repoRelationKindSchema>;

export const repoRelationSchema = z.object({
  fromRepo: repoKeySchema,
  toRepo: repoKeySchema,
  kind: repoRelationKindSchema,
  target: nonBlank,
  evidence: nonBlank,
});
export type RepoRelation = z.infer<typeof repoRelationSchema>;

type ProjectMembers = {
  repos: Repo[];
  relations?: RepoRelation[] | null;
  kind?: ProjectKind | null;
  pharoConfig?: ProjectPharoConfig | null;
};

const checkMembers = <T extends ProjectMembers>(value: T): boolean => {
  const keys = value.repos.map((repo) => repo.key);
  const paths = value.repos.flatMap((repo) => (repo.path == null ? [] : [repo.path]));
  const pharo = value.kind === 'pharo';
  return (
    keys.length > 0 &&
    new Set(keys).size === keys.length &&
    new Set(paths).size === paths.length &&
    value.repos.every((repo) => (pharo ? repo.remoteUrl != null : repo.path != null)) &&
    (value.relations ?? []).every(
      (relation) => keys.includes(relation.fromRepo) && keys.includes(relation.toRepo),
    )
  );
};

export const projectManifestSchema = z
  .object({
    version: z.number().int().default(1),
    id: projectIdSchema,
    name: nonBlank,
    kind: projectKindSchema,
    pharoConfig: projectPharoConfigSchema.nullish(),
    repos: z.array(repoSchema).min(1),
    settings: projectSettingsSchema.default(() => ({
      defaultTrust: 'task' as const,
      plugins: [],
      tags: [],
      taskProviders: [],
    })),
    relations: z.array(repoRelationSchema).default([]),
  })
  .refine(
    checkMembers,
    'repo keys and paths must be unique; local repos need a path and pharo repos need a remote URL',
  );
export type ProjectManifest = z.infer<typeof projectManifestSchema>;

export const projectSchema = z
  .object({
    version: z.number().int().default(1),
    id: projectIdSchema,
    name: nonBlank,
    kind: projectKindSchema,
    pharoConfig: projectPharoConfigSchema.nullish(),
    workspaceRoot: nonBlank,
    repos: z.array(repoSchema).min(1),
    activeRepo: repoKeySchema,
    settings: projectSettingsSchema.default(() => ({
      defaultTrust: 'task' as const,
      plugins: [],
      tags: [],
      taskProviders: [],
    })),
    relations: z.array(repoRelationSchema).default([]),
  })
  .refine(
    (value) => checkMembers(value) && value.repos.some((repo) => repo.key === value.activeRepo),
    'activeRepo must name a member repo; local repos need a path and pharo repos need a remote URL',
  );
export type Project = z.infer<typeof projectSchema>;

export const projectRefSchema = z.object({
  id: projectIdSchema,
  name: nonBlank,
  root: nonBlank,
  activeRepo: repoKeySchema.nullish(),
});
export type ProjectRef = z.infer<typeof projectRefSchema>;

export const projectIndexSchema = z
  .object({
    version: z.number().int().default(1),
    projects: z.array(projectRefSchema).default([]),
    activeId: projectIdSchema.nullish(),
  })
  .refine(
    (value) => {
      const ids = value.projects.map((entry) => entry.id);
      return new Set(ids).size === ids.length && (!value.activeId || ids.includes(value.activeId));
    },
    'project ids must be unique and activeId must be indexed',
  );
export type ProjectIndex = z.infer<typeof projectIndexSchema>;

export const createProjectRequestSchema = z
  .object({
    id: projectIdSchema,
    name: nonBlank,
    root: nonBlank,
    kind: projectKindSchema,
    pharoConfig: projectPharoConfigSchema.nullish(),
    repos: z.array(repoSchema).min(1),
    settings: projectSettingsSchema.default(() => ({
      defaultTrust: 'task' as const,
      plugins: [],
      tags: [],
      taskProviders: [],
    })),
    relations: z.array(repoRelationSchema).default([]),
    activeRepo: repoKeySchema.nullish(),
  })
  .refine(checkMembers, 'invalid project manifest');
export type CreateProjectRequest = z.infer<typeof createProjectRequestSchema>;

/** Mirrors `fluid_server::projects::ProjectPatch`: absent fields are left untouched by Rust. */
export const projectPatchSchema = z
  .object({
    name: nonBlank.optional(),
    kind: z.enum(['local', 'pharo']).optional(),
    pharoConfig: projectPharoConfigSchema.nullish(),
    activeRepo: repoKeySchema.nullish(),
    repos: z.array(repoSchema).min(1).optional(),
    settings: projectSettingsSchema.optional(),
    relations: z.array(repoRelationSchema).optional(),
  })
  .refine(
    (value) => !value.repos || checkMembers({ repos: value.repos, kind: value.kind ?? 'local' }),
    'invalid project repos',
  );
export type ProjectPatch = z.infer<typeof projectPatchSchema>;

export const projectListSchema = z.array(projectSchema);
export type ProjectList = z.infer<typeof projectListSchema>;

export const repoListSchema = z.array(repoSchema);
export type RepoList = z.infer<typeof repoListSchema>;

/** Stable key derivation shared with `fluid_core::projects::repo_key_from_path`. */
export const repoKeyFromPath = (path: string): string => {
  const key = path
    .trim()
    .replace(/^[/\\]+|[/\\]+$/g, '')
    .replace(/[^A-Za-z0-9]/g, '-')
    .toLowerCase()
    .replace(/-{2,}/g, '-')
    .replace(/^-+|-+$/g, '');
  return key || 'repo';
};

/** Prefix a provider-local key with its repo, as `fluid_core::namespaced_key` does. */
export const makeNamespacedKey = (repoKey: string, localKey: string): string => {
  if (localKey.includes('::')) {
    throw new Error('provider-local key must not contain `::`');
  }
  const key = `${repoKeySchema.parse(repoKey)}::${nonBlank.parse(localKey)}`;
  return namespacedKeySchema.parse(key);
};

/** Split a namespaced key, or return null when it is not a valid project-level key. */
export const splitNamespacedKey = (key: string): { repoKey: string; localKey: string } | null => {
  const parsed = namespacedKeySchema.safeParse(key);
  if (!parsed.success) return null;
  const separator = key.indexOf('::');
  return {
    repoKey: key.slice(0, separator),
    localKey: key.slice(separator + 2),
  };
};
