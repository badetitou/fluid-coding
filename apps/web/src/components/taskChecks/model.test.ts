import { describe, expect, it } from 'vitest';
import { taskCheckFixtures } from './fixtures';
import {
  initialTaskChecksState,
  reduceTaskChecks,
  taskCheckPresentation,
} from './model';

describe('taskCheckPresentation', () => {
  it('maps each aggregated state to its glyph and label', () => {
    expect(taskCheckPresentation(taskCheckFixtures['github:o/r#1'])).toEqual({
      glyph: 'check',
      tone: 'good',
      label: 'CI checks passed',
    });
    expect(taskCheckPresentation(taskCheckFixtures['github:o/r#2'])).toEqual({
      glyph: 'cross',
      tone: 'bad',
      label: 'CI checks failed',
    });
    expect(taskCheckPresentation(taskCheckFixtures['github:o/r#3'])).toEqual({
      glyph: 'spinner',
      tone: 'pending',
      label: 'CI checks running',
    });
  });

  it('shows no green icon for no checks, no linked request or an unknown state', () => {
    expect(taskCheckPresentation(taskCheckFixtures['github:o/r#4'])).toBeNull();
    expect(taskCheckPresentation(taskCheckFixtures['github:o/r#5'])).toBeNull();
    expect(taskCheckPresentation(undefined)).toBeNull();
    expect(taskCheckPresentation('green' as never)).toBeNull();
  });
});

describe('reduceTaskChecks', () => {
  it('never turns a failed read into a successful empty map', () => {
    const failed = reduceTaskChecks(initialTaskChecksState, {
      type: 'failed',
      message: 'forge request failed',
    });
    expect(failed).toEqual({ status: 'error', message: 'forge request failed' });
    expect(reduceTaskChecks(failed, { type: 'started' })).toEqual({ status: 'loading' });
    expect(
      reduceTaskChecks(failed, { type: 'succeeded', checks: taskCheckFixtures }),
    ).toEqual({ status: 'ready', checks: taskCheckFixtures });
  });

  it('falls back to a readable message when a rejection has no message', () => {
    expect(reduceTaskChecks(initialTaskChecksState, { type: 'failed', message: '  ' })).toEqual({
      status: 'error',
      message: 'the forge could not be read',
    });
  });
});
