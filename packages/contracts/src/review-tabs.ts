import { z } from 'zod';

// Wire shape owned by `fluid-core` (`plugins/review_tab/`); validated at the web boundary.

/** The renderer a review tab uses; the web keeps one renderer per kind. */
export const reviewTabKindSchema = z.enum([
  'changes',
  'session-analysis',
  'structure-matrix',
  'structure-graph',
]);
export type ReviewTabKind = z.infer<typeof reviewTabKindSchema>;

export const reviewTabCapabilitySchema = z.enum(['diff:read', 'sessions:read', 'structure:read']);
export type ReviewTabCapability = z.infer<typeof reviewTabCapabilitySchema>;

export const reviewTabSchema = z.object({
  id: z.string().regex(/^[a-z0-9][a-z0-9-]{0,39}$/),
  version: z.string().min(1),
  title: z.string().min(1),
  kind: reviewTabKindSchema,
  capabilities: z.array(reviewTabCapabilitySchema).default([]),
  source: z.enum(['builtin', 'project']),
});
export type ReviewTabEntry = z.infer<typeof reviewTabSchema>;

export const reviewTabErrorCodeSchema = z.enum([
  'unreadable',
  'invalidJson',
  'blankField',
  'invalidId',
  'invalidVersion',
  'titleTooLong',
  'duplicateCapability',
  'missingCapability',
  'duplicateId',
]);

/** A refused plugin, with the manifest path relative to the workspace root. */
export const reviewTabPluginErrorSchema = z.object({
  path: z.string(),
  code: reviewTabErrorCodeSchema,
  message: z.string(),
});
export type ReviewTabPluginError = z.infer<typeof reviewTabPluginErrorSchema>;

/** `GET /api/review/tabs`: built-in tabs first, then the project's `.fluid/plugins/`. */
export const reviewTabCatalogSchema = z.object({
  tabs: z.array(reviewTabSchema),
  errors: z.array(reviewTabPluginErrorSchema).default([]),
});
export type ReviewTabCatalog = z.infer<typeof reviewTabCatalogSchema>;
