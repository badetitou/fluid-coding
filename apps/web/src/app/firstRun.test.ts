import { describe, expect, it } from 'vitest';
import gateSource from './FirstRunGate.tsx?raw';
import { setupUnavailableStatus, shouldOpenSetup, shouldOpenWelcome } from './firstRun';

describe('first-run gate', () => {
  it('keeps the cached status across panel navigation', () => {
    expect(gateSource).not.toContain('location.key');
    expect(gateSource).not.toContain('setStatus(null)');
  });

  it('sends an unconfigured project to setup, without looping on /setup', () => {
    expect(shouldOpenSetup('/', { needsSetup: true, requiresProjectSelection: false })).toBe(true);
    expect(shouldOpenSetup('/tasks', { needsSetup: true, requiresProjectSelection: false })).toBe(true);
    expect(shouldOpenSetup('/setup', { needsSetup: true, requiresProjectSelection: false })).toBe(false);
  });

  it('waits for the status before redirecting and never redirects when configured', () => {
    expect(shouldOpenSetup('/', null)).toBe(false);
    expect(shouldOpenSetup('/', { needsSetup: false, requiresProjectSelection: false })).toBe(false);
    expect(shouldOpenSetup('/', setupUnavailableStatus)).toBe(false);
  });

  it('opens the welcome window when the app launched without a workspace', () => {
    const status = { requiresProjectSelection: true };
    expect(shouldOpenWelcome('/', status)).toBe(true);
    expect(shouldOpenWelcome('/tasks', status)).toBe(true);
    expect(shouldOpenWelcome('/welcome', status)).toBe(false);
    expect(shouldOpenWelcome('/setup', status)).toBe(false);
  });
});
