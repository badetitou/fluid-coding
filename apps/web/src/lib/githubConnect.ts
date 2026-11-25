import type { ForgeAccountResponse, ForgeKind } from '@fluid-coding/contracts';

/** The GitHub account signed in through the device flow, if any. */
export function githubOAuthAccount(accounts: ForgeAccountResponse[]): ForgeAccountResponse | null {
  return (
    accounts.find((account) => account.kind === 'github' && account.authMethod === 'oauth_device') ??
    null
  );
}

export function oauthAccount(accounts: ForgeAccountResponse[], kind: ForgeKind): ForgeAccountResponse | null {
  return accounts.find((account) => account.kind === kind && account.authMethod === 'oauth_device') ?? null;
}

/** Milliseconds to wait before the next poll: GitHub's interval, never below one second. */
export function nextPollDelay(intervalSeconds: number | null): number {
  return Math.max(1, intervalSeconds ?? 5) * 1000;
}
