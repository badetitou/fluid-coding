import { describe, expect, it } from 'vitest';
import { setupUnavailableStatus, shouldOpenSetup } from './firstRun';

describe('first-run gate', () => {
  it('sends an unconfigured project to setup, without looping on /setup', () => {
    expect(shouldOpenSetup('/', { needsSetup: true })).toBe(true);
    expect(shouldOpenSetup('/tasks', { needsSetup: true })).toBe(true);
    expect(shouldOpenSetup('/setup', { needsSetup: true })).toBe(false);
  });

  it('waits for the status before redirecting and never redirects when configured', () => {
    expect(shouldOpenSetup('/', null)).toBe(false);
    expect(shouldOpenSetup('/', { needsSetup: false })).toBe(false);
    expect(shouldOpenSetup('/', setupUnavailableStatus)).toBe(false);
  });
});
