import { describe, expect, it } from 'vitest';
import { isLoopbackHost, redeemFailure, tokenFromHash } from './redeemModel';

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

describe('hostile fragments and hosts', () => {
  it('treats a malformed escape as no code instead of throwing', () => {
    expect(tokenFromHash('#%E0%A4%A')).toBeNull();
  });

  it('shows the pair button only on the computer itself', () => {
    for (const host of ['localhost', '127.0.0.1', '[::1]']) expect(isLoopbackHost(host)).toBe(true);
    for (const host of ['192.168.1.24', 'evil.example', '127.0.0.1.evil.example']) {
      expect(isLoopbackHost(host)).toBe(false);
    }
  });
});
