import { describe, expect, it } from 'vitest';
import { redeemFailure, tokenFromHash } from './redeemModel';

describe('tokenFromHash', () => {
  it('reads the fragment', () => expect(tokenFromHash('#abc_-123')).toBe('abc_-123'));
  it('is null when empty', () => {
    expect(tokenFromHash('')).toBeNull();
    expect(tokenFromHash('#')).toBeNull();
  });
});

describe('redeemFailure', () => {
  it('explains used, expired and unreachable', () => {
    expect(redeemFailure(401)).toMatch(/already used/);
    expect(redeemFailure(410)).toMatch(/expired/);
    expect(redeemFailure(null)).toMatch(/Wi-Fi/);
    expect(redeemFailure(500)).toMatch(/500/);
  });
});
