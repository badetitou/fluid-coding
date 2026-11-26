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

/** Mock mode has no server checkpoint list, so mirror the applied one locally. */
export function withAppliedCheckpoint(
  existing: readonly CheckpointSummary[],
  patchId: string,
  checkpointId: string,
  files: CheckpointSummary['files'],
  createdAt: string,
): CheckpointSummary[] {
  if (existing.some((checkpoint) => checkpoint.id === checkpointId)) return [...existing];
  const summary = checkpointSummarySchema.parse({
    id: checkpointId,
    label: `before ${patchId}`,
    createdAt,
    files,
  });
  return [summary, ...existing];
}
