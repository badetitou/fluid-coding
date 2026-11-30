import {
  setupGuidedInputSchema,
  setupRequestSchema,
  type SetupGuidedInput,
  type SetupRequest,
} from '@fluid-coding/contracts';
import { parseChat, type SetupMode } from './setupCore';
import { remoteGuidedInput } from './setupRemote';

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
    if (guided.kind === 'pharo') {
      const remote = guided.repos.find((repo) => repo.remoteUrl?.trim());
      if (!remote) {
        return { ok: false, message: 'Enter a GitHub repository URL before proposing.' };
      }
      return { ok: true, request: setupRequestSchema.parse({ mode: 'guided', guided }) };
    }
    if (!guided.name.trim() || !guided.root.trim()) {
      return { ok: false, message: 'Enter a project name and root path before proposing.' };
    }
    return { ok: true, request: setupRequestSchema.parse({ mode: 'guided', guided }) };
  }
  if (!chatText.trim()) return { ok: false, message: 'Describe the project you want to set up.' };
  const hints = parseChat(chatText);
  if (hints.invalidRemoteUrl) {
    return { ok: false, message: `Invalid repository URL: ${hints.invalidRemoteUrl}` };
  }
  const chatGuided = hints.remoteUrl
    ? remoteGuidedInput(hints.remoteUrl, hints.name)
    : setupGuidedInputSchema.parse({
        name: guided.name,
        root: guided.root,
        kind: 'local',
        trust: guided.trust,
        taskProvider: guided.taskProvider,
      });
  return {
    ok: true,
    request: setupRequestSchema.parse({
      mode: 'chat',
      text: chatText,
      guided: chatGuided,
    }),
  };
}
