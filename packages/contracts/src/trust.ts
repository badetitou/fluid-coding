import { z } from 'zod';

// Mirrors fluid_core::plugins::trust::TrustMode (ADR-0058). One enum for agent runs, the project
// default and per-repo overrides. Legacy `propose` and `edit` are refused, never mapped.

export const TRUST_MODE_VALUES = ['task', 'ask', 'auto'] as const;

export const trustModeSchema = z.enum(TRUST_MODE_VALUES, {
  error: (issue) =>
    `unknown trust mode \`${String(issue.input)}\`; accepted values: ${TRUST_MODE_VALUES.join(', ')}`,
});
export type TrustMode = z.infer<typeof trustModeSchema>;
