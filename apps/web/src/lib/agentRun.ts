import { checkpointSummarySchema, type CheckpointSummary, type GeneralSettingsView } from '@fluid-coding/contracts';

/** User-facing pre-flight for a run; null means the run may start. */
export function runPreflightError(prompt: string, settings: GeneralSettingsView | null): string | null {
  if (!prompt.trim()) return 'Describe what you want the agent to do.';
  if (settings && !settings.selected) {
    return 'Choose an LLM provider in Settings → General before sending a message.';
  }
  return null;
}

export function newConversationId(now: number = Date.now(), random: number = Math.random()): string {
  return `chat-${now.toString(36)}-${random.toString(36).slice(2, 10)}`;
}

/** Mock mode has no server checkpoint list, so mirror the applied one locally; null when already present. */
export function withAppliedCheckpoint(
  existing: readonly CheckpointSummary[],
  patchId: string,
  checkpointId: string,
  files: CheckpointSummary['files'],
  createdAt: string,
): CheckpointSummary[] | null {
  const summary = checkpointSummarySchema.parse({
    id: checkpointId,
    label: `before ${patchId}`,
    createdAt,
    files,
  });
  if (existing.some((checkpoint) => checkpoint.id === summary.id)) return null;
  return [summary, ...existing];
}
