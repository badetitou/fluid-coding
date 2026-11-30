import { describe, expect, it } from 'vitest';
import { startQuery } from './tasks';

const none = { filesToRead: [], commands: [], rules: [] };

describe('startQuery', () => {
  it('leaves the team to the server when none is picked', () => {
    expect(startQuery(none)).toBe('');
    expect(startQuery({ ...none, rules: ['one issue'] })).toBe('?rules=one+issue');
  });

  it('asks for the single agent with an empty team', () => {
    expect(startQuery(none, '')).toBe('?team=');
  });

  it('names the chosen team next to the brief context', () => {
    expect(startQuery({ ...none, filesToRead: ['AGENTS.md'] }, 'core')).toBe('?files=AGENTS.md&team=core');
  });
});
