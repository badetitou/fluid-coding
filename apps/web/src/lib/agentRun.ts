import type { GeneralSettingsView } from '@fluid-coding/contracts';

/** User-facing pre-flight for a run; null means the run may start. */
export function runPreflightError(prompt: string, settings: GeneralSettingsView | null): string | null {
  if (!prompt.trim()) return 'Describe what you want the agent to do.';
  if (settings && !settings.defaultAgent) {
    return 'Choose an agent above before sending a message.';
  }
  return null;
}

export function newConversationId(now: number = Date.now(), random: number = Math.random()): string {
  return `chat-${now.toString(36)}-${random.toString(36).slice(2, 10)}`;
}
