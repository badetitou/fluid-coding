import {
  forgeResponseSchema,
  githubDevicePollSchema,
  githubDeviceStartSchema,
  gitlabDevicePollSchema,
  gitlabDeviceStartSchema,
  type ForgeAccountResponse,
  type ForgeKind,
  type GitHubDevicePoll,
  type GitHubDeviceStart,
} from '@fluid-coding/contracts';
import { apiMode, sendJson } from './client';

const needsServer = 'Connecting a forge needs the server: run with VITE_API_MODE=server.';

/** Forge accounts and the GitHub device sign-in. Tokens never reach this client. */
export const forgeApi = {
  async accounts(): Promise<ForgeAccountResponse[]> {
    if (apiMode === 'mock') return [];
    const value = await sendJson<unknown>('/forge', 'POST', { kind: 'listAccounts' });
    const parsed = forgeResponseSchema.parse(value);
    if (parsed.kind !== 'accounts') throw new Error('unexpected forge response');
    return parsed.accounts;
  },

  startDevice(kind: ForgeKind): Promise<GitHubDeviceStart> {
    if (apiMode === 'mock') return Promise.reject(new Error(needsServer));
    const schema = kind === 'github' ? githubDeviceStartSchema : gitlabDeviceStartSchema;
    return sendJson<unknown>(`/forge/${kind}/device`, 'POST', {}).then((value) => schema.parse(value));
  },

  pollDevice(kind: ForgeKind, id: string): Promise<GitHubDevicePoll> {
    if (apiMode === 'mock') return Promise.reject(new Error(needsServer));
    const schema = kind === 'github' ? githubDevicePollSchema : gitlabDevicePollSchema;
    return sendJson<unknown>(`/forge/${kind}/device/${encodeURIComponent(id)}`, 'POST', {}).then(
      (value) => schema.parse(value),
    );
  },
};
