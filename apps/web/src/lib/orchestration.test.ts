import { describe, expect, it } from 'vitest';
import { orchestrationError, orchestrationLabel, orchestrationOf, saveOrchestration, toggledOrchestration } from './orchestration';

describe('orchestration', () => {
  it('treats absent as off', () => {
    expect(orchestrationOf(undefined)).toBe('off');
    expect(toggledOrchestration(undefined)).toBe('stacked');
  });
  it('toggles between stacked and off', () => {
    expect(toggledOrchestration('stacked')).toBe('off');
    expect(toggledOrchestration('off')).toBe('stacked');
  });
  it('labels the setting', () => {
    expect(orchestrationLabel('stacked')).toBe('Run sub-tasks one by one');
    expect(orchestrationLabel(undefined)).toContain('off');
  });
  it('names a failure', () => {
    expect(orchestrationError(new Error('boom'))).toBe('Could not save: boom');
    expect(orchestrationError('x')).toBe('Could not save: unknown error');
  });
  it('returns the failure message of a save, or null', async () => {
    expect(await saveOrchestration(() => Promise.resolve())).toBeNull();
    expect(await saveOrchestration(() => Promise.reject(new Error('offline')))).toBe('Could not save: offline');
  });
});
