import { z } from 'zod';
import { pluginKindSchema, pluginManifestSchema } from './agents';

// Mirrors fluid_core::plugins::registry::{PluginRegistryView, PortListing, PluginEntry,
// PluginRefusal} (ADR-0064). Rust owns the wire shape; zod validates it at the web boundary.

export const pluginSourceSchema = z.enum(['builtin', 'installed']);
export type PluginSource = z.infer<typeof pluginSourceSchema>;

export const pluginRefusalCodeSchema = z.enum([
  'unreadable',
  'invalidJson',
  'invalidManifest',
  'duplicateId',
  'runtimeNotAccepted',
  'unknownPlugin',
  'handleMismatch',
]);

/** `bound` is false when the plugin is valid and listed but its port cannot execute it yet. */
export const registryPluginSchema = z.object({
  manifest: pluginManifestSchema,
  source: pluginSourceSchema,
  bound: z.boolean(),
  /** Why an unbound plugin could not be bound, when the server knows. */
  unboundReason: z.string().optional(),
});
export type RegistryPlugin = z.infer<typeof registryPluginSchema>;

export const portListingSchema = z.object({
  kind: pluginKindSchema,
  runtimes: z.array(z.enum(['web', 'wasm', 'native', 'process'])),
  plugins: z.array(registryPluginSchema),
});
export type PortListing = z.infer<typeof portListingSchema>;

export const pluginRefusalSchema = z.object({
  path: z.string(),
  code: pluginRefusalCodeSchema,
  message: z.string(),
});
export type PluginRefusal = z.infer<typeof pluginRefusalSchema>;

// Mirrors fluid_core::{ToolServersView, ToolServerEntry}.
export const toolServerEntrySchema = z.object({
  pluginId: z.string(),
  name: z.string(),
  /** The program and its arguments as declared, not resolved on PATH. */
  command: z.string(),
});

/** `GET /api/tool-servers`: what a run in the active project declares, and the refusal it would get. */
export const toolServersViewSchema = z.object({
  servers: z.array(toolServerEntrySchema),
  refusal: z.string().optional(),
});
export type ToolServersView = z.infer<typeof toolServersViewSchema>;

/** `GET /api/plugins`. */
export const pluginRegistryViewSchema = z.object({
  ports: z.array(portListingSchema),
  refused: z.array(pluginRefusalSchema).default([]),
});
export type PluginRegistryView = z.infer<typeof pluginRegistryViewSchema>;
