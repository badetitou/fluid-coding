import { z } from 'zod';
import type {
  RulePreview,
  Tag,
  TagCatalog,
  TagConcept,
  TagDefinitions,
  TagInvalid,
  TagReport,
  TagResolveResponse,
} from './generated';

// Mirrors /api/tags/* (crates/fluid-core/src/tags, ADR-0070). The TypeScript types are generated; these
// schemas validate what the server sends and must stay assignable to them.
export const tagKindSchema = z.enum(['crate', 'module', 'type', 'function']);
export const tagModeSchema = z.enum(['exclusive', 'multi']);
export const tagOriginSchema = z.enum(['own', 'inherited', 'rule', 'provided']);
export const tagErrorCodeSchema = z.enum([
  'empty_pattern',
  'invalid_glob',
  'invalid_regex',
  'empty_target',
  'empty_name',
  'empty_scope',
  'invalid_id',
  'duplicate_id',
  'unknown_concept',
  'unknown_tag',
  'invalid_color',
  'invalid_pattern',
  'read_only',
  'invalid_provided',
]);
export const tagErrorSchema = z.object({
  code: tagErrorCodeSchema,
  message: z.string(),
  subject: z.string().optional(),
});

export const tagRuleSpecSchema = z.discriminatedUnion('type', [
  z.object({ type: z.literal('crate'), pattern: z.string() }),
  z.object({ type: z.literal('path'), pattern: z.string() }),
  z.object({ type: z.literal('name'), pattern: z.string() }),
  z.object({ type: z.literal('kind'), kind: tagKindSchema }),
  z.object({
    type: z.literal('relation'),
    relation: z.enum(['dependsOn', 'calledBy']),
    target: z.string(),
  }),
]);

export const tagSchema = z.object({
  id: z.string(),
  conceptId: z.string(),
  name: z.string(),
  color: z.string(),
  pattern: z.number().int().min(0).max(5),
  description: z.string(),
  rules: z.array(z.object({ id: z.string(), enabled: z.boolean(), spec: tagRuleSpecSchema })),
  source: z.string().optional(),
  generated: z.boolean(),
}) satisfies z.ZodType<Tag>;

export const tagConceptSchema = z.object({
  id: z.string(),
  name: z.string(),
  description: z.string(),
  scope: z.array(tagKindSchema),
  mode: tagModeSchema,
  generator: z.object({ template: z.string() }).optional(),
  source: z.string().optional(),
}) satisfies z.ZodType<TagConcept>;

const assignmentSchema = z.object({ tagId: z.string(), entity: z.string() });

export const tagDefinitionsSchema = z.object({
  version: z.number().int(),
  concepts: z.array(tagConceptSchema),
  tags: z.array(tagSchema),
  assignments: z.array(assignmentSchema),
  exclusions: z.array(assignmentSchema),
  providers: z.array(z.object({ id: z.string(), enabled: z.boolean() })),
}) satisfies z.ZodType<TagDefinitions>;

export const tagProviderStatusSchema = z.object({
  id: z.string(),
  label: z.string(),
  enabled: z.boolean(),
  state: z.enum(['ok', 'failed', 'disabled', 'idle']),
  computedAt: z.number().nullable(),
  error: z.string().nullable(),
  entityCount: z.number().int().nonnegative(),
});

export const tagCatalogSchema = z.object({
  definitions: tagDefinitionsSchema,
  generatedTags: z.array(tagSchema),
  providedConcepts: z.array(tagConceptSchema),
  providedTags: z.array(tagSchema),
  providers: z.array(tagProviderStatusSchema),
  consumers: z.array(z.object({ id: z.string(), label: z.string(), enabled: z.boolean() })),
  crates: z.array(z.string()),
}) satisfies z.ZodType<TagCatalog>;

export const tagRefSchema = z.object({
  tagId: z.string(),
  conceptId: z.string(),
  origin: tagOriginSchema,
});

export const tagResolveResponseSchema = z.object({
  generation: z.string(),
  tags: z.record(z.string(), z.array(tagRefSchema)),
}) satisfies z.ZodType<TagResolveResponse>;

export const rulePreviewSchema = z.object({
  count: z.number().int().nonnegative(),
  sample: z.array(
    z.object({
      key: z.string(),
      name: z.string(),
      kind: tagKindSchema,
      file: z.string().nullable(),
    }),
  ),
  warning: z.string().optional(),
  error: tagErrorSchema.optional(),
}) satisfies z.ZodType<RulePreview>;

export const tagReportSchema = z.object({
  concepts: z.array(
    z.object({
      conceptId: z.string(),
      inScope: z.number().int(),
      tags: z.array(
        z.object({
          tagId: z.string(),
          carriers: z.number().int(),
          own: z.number().int(),
          inherited: z.number().int(),
          manual: z.number().int(),
        }),
      ),
      conflicts: z.array(
        z.object({ entity: z.string(), conceptId: z.string(), tagIds: z.array(z.string()) }),
      ),
      unmatched: z.number().int(),
      unmatchedSample: z.array(z.string()),
    }),
  ),
  rules: z.array(
    z.object({
      ruleId: z.string(),
      matches: z.number().int(),
      error: tagErrorSchema.nullable(),
      warning: z.string().nullable(),
    }),
  ),
  orphans: z.array(assignmentSchema),
}) satisfies z.ZodType<TagReport>;

export const tagInvalidSchema = z.object({
  error: z.string(),
  code: z.string(),
  errors: z.array(tagErrorSchema),
}) satisfies z.ZodType<TagInvalid>;

export type {
  ConceptReport,
  PreviewEntity,
  RuleOutcome,
  RulePreview,
  Tag,
  TagAdoptRequest,
  TagAssignment,
  TagAssignmentAction,
  TagAssignmentRequest,
  TagCatalog,
  TagConcept,
  TagConflict,
  TagConsumer,
  TagCount,
  TagDefinitions,
  TagError,
  TagInvalid,
  TagKind,
  TagMode,
  TagOrigin,
  TagPreviewRequest,
  TagProviderState,
  TagProviderStatus,
  TagRef,
  TagRelation,
  TagReport,
  TagResolveRequest,
  TagResolveResponse,
  TagRule,
  TagRuleSpec,
} from './generated';
