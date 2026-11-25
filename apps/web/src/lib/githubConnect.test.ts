import { describe, expect, it } from 'vitest';
import type { ForgeAccountResponse } from '@fluid-coding/contracts';
import { nextPollDelay, oauthAccount } from './githubConnect';

const accounts: ForgeAccountResponse[] = [
  { id: 'gh', kind: 'github', label: 'GitHub', username: 'alice', authMethod: 'oauth_device', scopes: ['repo'] },
  { id: 'gl', kind: 'gitlab', label: 'GitLab', username: 'bob', authMethod: 'oauth_device', scopes: ['read_api'] },
];

describe('forge device flow helpers', () => {
  it('selects the account for the requested forge', () => {
    expect(oauthAccount(accounts, 'github')?.username).toBe('alice');
    expect(oauthAccount(accounts, 'gitlab')?.username).toBe('bob');
  });

  it('honors the server interval with a safe minimum', () => {
    expect(nextPollDelay(5)).toBe(5_000);
    expect(nextPollDelay(null)).toBe(5_000);
    expect(nextPollDelay(0)).toBe(1_000);
  });
});
