import { z } from 'zod';
import {
  contractVersionSchema,
  pluginEntrySchema,
  pluginHostSchema,
  pluginPermissionsSchema,
  pluginRuntimeSchema,
  pluginSlotsSchema,
} from './agents';
import { codeEntitySchema, codeRelationSchema } from './code-graph';
import { DEFAULT_PHARO_COMMAND, DEFAULT_PHARO_PROJECT } from './project';

// A LanguageProvider is the plugin seam for code intelligence. The serializable
// manifest is enough for the UI and the plugin host; the runtime functions are
// implemented by the provider module.

export const providerCapabilitiesSchema = z
  .object({
    symbols: z.boolean(),
    relations: z.boolean(),
    impact: z.boolean(),
    tests: z.boolean(),
    eval: z.boolean(),
    refactor: z.boolean(),
    history: z.boolean(),
    images: z.boolean(),
    writes: z.boolean(),
  })
  .partial()
  .default({});
export type ProviderCapabilities = z.infer<typeof providerCapabilitiesSchema>;

export const imageInfoSchema = z.object({
  id: z.string().min(1),
  name: z.string().min(1),
  status: z.enum(['stopped', 'starting', 'running', 'error']),
  pharoVersion: z.string().optional(),
  project: z.string().optional(),
});
export type ImageInfo = z.infer<typeof imageInfoSchema>;

export const languageProviderSchema = z.object({
  id: z.string().min(1),
  label: z.string().min(1),
  languages: z.array(z.string().min(1)).min(1),
  mode: z.enum(['static', 'live']),
  capabilities: providerCapabilitiesSchema,
  /** Provider-specific settings, e.g. a PLexus command or an MCP URL. */
  config: z.record(z.string(), z.unknown()).optional(),
  /** Additive delivery-tier metadata; the same fields as the generic plugin manifest. */
  runtime: pluginRuntimeSchema,
  host: pluginHostSchema,
  entry: pluginEntrySchema,
  permissions: pluginPermissionsSchema.default([]),
  slots: pluginSlotsSchema.default([]),
  contractVersion: contractVersionSchema,
});
export type LanguageProvider = z.infer<typeof languageProviderSchema>;

/** How fluid-coding reaches a live Pharo toolchain. */
export const pharoConfigSchema = z.discriminatedUnion('mode', [
  z.object({
    mode: z.literal('plexus'),
    command: z.array(z.string().min(1)).default([...DEFAULT_PHARO_COMMAND]),
    project: z.string().default(DEFAULT_PHARO_PROJECT),
  }),
  z.object({
    mode: z.literal('http'),
    url: z.string().url().default('http://127.0.0.1:4000'),
  }),
]);
export type PharoConfig = z.infer<typeof pharoConfigSchema>;

/** Serialized manifests exposed by the plugin host to the UI. */
export const languageProviderManifestsSchema = z.array(languageProviderSchema).default([]);
export type LanguageProviderManifests = z.infer<typeof languageProviderManifestsSchema>;

/**
 * A pure code-intelligence query: the host reads `path`/`source` and returns graph facts.
 * Language ids, extensions and project markers come from `badetitou/model` (`model-detect`);
 * fluid is only the shared UI/contract layer. The built-in static provider is a deterministic
 * fallback, while full SCIP-backed Rust semantics come from `model-lang-rust` through a future
 * typed adapter.
 */
export const languageQuerySchema = z.object({
  path: z.string().min(1),
  source: z.string(),
  language: z.enum(['typescript', 'javascript', 'java', 'pharo', 'rust']).optional(),
  symbols: z.boolean().default(true),
  relations: z.boolean().default(true),
});
export type LanguageQuery = z.input<typeof languageQuerySchema>;
export type ResolvedLanguageQuery = z.output<typeof languageQuerySchema>;

export const languageQuery = (input: LanguageQuery): ResolvedLanguageQuery =>
  languageQuerySchema.parse(input);

export const languageQueryResultSchema = z.object({
  providerId: z.string().min(1),
  symbols: z.array(codeEntitySchema).default([]),
  relations: z.array(codeRelationSchema).default([]),
});
export type LanguageQueryResult = z.infer<typeof languageQueryResultSchema>;
