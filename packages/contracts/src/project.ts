import { z } from 'zod';

// Mirrors `fluid_core::projects` and `fluid_server::projects` (ADR-0014).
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

export const projectIdSchema = z.string().regex(ID_PATTERN, 'invalid project id');
export type ProjectId = z.infer<typeof projectIdSchema>;

export const repoKeySchema = z.string().regex(REPO_KEY_PATTERN, 'invalid repoKey');
export type RepoKey = z.infer<typeof repoKeySchema>;

export const namespacedKeySchema = z.string().regex(NAMESPACED_KEY_PATTERN, 'invalid namespaced key');
export type NamespacedKey = z.infer<typeof namespacedKeySchema>;

export const projectTrustSchema = z.enum(['propose', 'edit', 'auto']);
export type ProjectTrust = z.infer<typeof projectTrustSchema>;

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

const nonBlank = z.string().refine((value) => value.trim().length > 0, 'must not be blank');

export const repoSchema = z.object({
  key: repoKeySchema,
  path: repoPathSchema,
  remoteUrl: nonBlank.optional(),
  defaultBranch: nonBlank.optional(),
  languages: z.array(nonBlank).default([]),
  trust: projectTrustSchema.optional(),
  trusted: z.boolean().default(true),
});
export type Repo = z.infer<typeof repoSchema>;

export const projectSettingsSchema = z.object({
  defaultTrust: projectTrustSchema.default('propose'),
  plugins: z.array(nonBlank).default([]),
  tags: z.array(nonBlank).default([]),
  taskProviders: z.array(nonBlank).default([]),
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

const checkMembers = <T extends { repos: Repo[]; relations?: RepoRelation[] }>(value: T) => {
  const keys = value.repos.map((repo) => repo.key);
  const paths = value.repos.map((repo) => repo.path);
  return (
    keys.length > 0 &&
    new Set(keys).size === keys.length &&
    new Set(paths).size === paths.length &&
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
    repos: z.array(repoSchema).min(1),
    settings: projectSettingsSchema.default(() => ({
      defaultTrust: 'propose' as const,
      plugins: [],
      tags: [],
      taskProviders: [],
    })),
    relations: z.array(repoRelationSchema).default([]),
  })
  .refine(checkMembers, 'repo keys and paths must be unique; relations must reference repos');
export type ProjectManifest = z.infer<typeof projectManifestSchema>;

export const projectSchema = z
  .object({
    version: z.number().int().default(1),
    id: projectIdSchema,
    name: nonBlank,
    workspaceRoot: nonBlank,
    repos: z.array(repoSchema).min(1),
    activeRepo: repoKeySchema,
    settings: projectSettingsSchema.default(() => ({
      defaultTrust: 'propose' as const,
      plugins: [],
      tags: [],
      taskProviders: [],
    })),
    relations: z.array(repoRelationSchema).default([]),
  })
  .refine(
    (value) => checkMembers(value) && value.repos.some((repo) => repo.key === value.activeRepo),
    'activeRepo must name a member repo; keys and paths must be unique',
  );
export type Project = z.infer<typeof projectSchema>;

export const projectRefSchema = z.object({
  id: projectIdSchema,
  name: nonBlank,
  root: nonBlank,
  activeRepo: repoKeySchema.optional(),
});
export type ProjectRef = z.infer<typeof projectRefSchema>;

export const projectIndexSchema = z
  .object({
    version: z.number().int().default(1),
    projects: z.array(projectRefSchema).default([]),
    activeId: projectIdSchema.optional(),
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
    repos: z.array(repoSchema).min(1),
    settings: projectSettingsSchema.default(() => ({
      defaultTrust: 'propose' as const,
      plugins: [],
      tags: [],
      taskProviders: [],
    })),
    relations: z.array(repoRelationSchema).default([]),
    activeRepo: repoKeySchema.optional(),
  })
  .refine(checkMembers, 'invalid project manifest');
export type CreateProjectRequest = z.infer<typeof createProjectRequestSchema>;

/** Mirrors `fluid_server::projects::ProjectPatch`: absent fields are left untouched by Rust. */
export const projectPatchSchema = z.object({
  name: nonBlank.optional(),
  activeRepo: repoKeySchema.optional(),
  repos: z.array(repoSchema).min(1).optional(),
  settings: projectSettingsSchema.optional(),
  relations: z.array(repoRelationSchema).optional(),
});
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
