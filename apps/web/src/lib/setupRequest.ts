import {
  setupGuidedInputSchema,
  setupRequestSchema,
  type SetupGuidedInput,
  type SetupRequest,
} from '@fluid-coding/contracts';
import type { SetupMode } from './setupCore';

export type BuildRequestResult =
  | { ok: true; request: SetupRequest }
  | { ok: false; message: string };

/** Pure pre-flight for "Propose": user-facing validation, then the contract parse. */
export function buildSetupRequest(
  mode: SetupMode,
  guided: SetupGuidedInput,
  chatText: string,
): BuildRequestResult {
  if (mode === 'guided') {
    if (!guided.name.trim() || !guided.root.trim()) {
      return { ok: false, message: 'Enter a project name and root path before proposing.' };
    }
    return { ok: true, request: setupRequestSchema.parse({ mode: 'guided', guided }) };
  }
  if (!chatText.trim()) return { ok: false, message: 'Describe the project you want to set up.' };
  return {
    ok: true,
    request: setupRequestSchema.parse({
      mode: 'chat',
      text: chatText,
      // Chat derives repos, languages and plugins from the text and the scan.
      guided: setupGuidedInputSchema.parse({
        name: guided.name,
        root: guided.root,
        trust: guided.trust,
        taskProvider: guided.taskProvider,
      }),
    }),
  };
}
