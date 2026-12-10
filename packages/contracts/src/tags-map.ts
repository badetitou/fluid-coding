import { z } from 'zod';
import type { TagsMapRequest, TagsMapResponse } from './generated';
import { structureStateSchema } from './structure';

// Wire shapes of POST /api/analysis/tags/map (ADR-0081). The Rust structs in fluid-core (tags_map.rs)
// are the source; ts-rs generates the declarations in ./generated, and these schemas validate what the
// server sends and must stay assignable to them.

const count = z.number().int().nonnegative();

export const tagRefSchema = z.object({
  tagId: z.string().min(1),
  conceptId: z.string().min(1),
  origin: z.enum(['own', 'inherited', 'rule', 'provided']),
});

export const tagsMapModeSchema = z.enum(['containment', 'tag']);

const nodeSchema = z.object({
  key: z.string().min(1),
  name: z.string(),
  kind: z.string().min(1),
  parent: z.string().optional(),
  file: z.string().optional(),
  tags: z.array(tagRefSchema),
  expandable: z.boolean(),
  changed: z.boolean(),
  changedCount: count,
  size: count,
});

const mapSchema = z.object({
  mode: tagsMapModeSchema,
  nodes: z.array(nodeSchema),
  edges: z.array(z.object({ from: z.string(), to: z.string(), weight: count })),
  roots: z.array(z.string()),
  changedRoots: z.array(z.string()),
  capped: z.boolean(),
});

export const tagsMapResponseSchema = z.object({
  state: structureStateSchema,
  generation: z.string(),
  modelLanguages: z.array(z.string()),
  rulesSource: z.enum(['file', 'builtin']).optional(),
  problem: z.object({ code: z.string().min(1), message: z.string() }).optional(),
  map: mapSchema.optional(),
}) satisfies z.ZodType<TagsMapResponse>;

export const tagsMapRequestSchema = z.object({
  roots: z.array(z.string()),
  expanded: z.array(z.string()),
  mode: tagsMapModeSchema,
}) satisfies z.ZodType<TagsMapRequest>;

export type {
  TagOrigin,
  TagRef,
  TagsMap,
  TagsMapEdge,
  TagsMapMode,
  TagsMapNode,
  TagsMapRequest,
  TagsMapResponse,
} from './generated';
