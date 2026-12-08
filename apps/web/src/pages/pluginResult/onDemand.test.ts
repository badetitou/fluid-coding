import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { pluginResultSchema, type OnDemandIdle } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { ApiRequestError } from '../../api/client';
import { canRun, failureTitle, interpret, limitsLine, noticeOf, refusal } from './onDemand';

// The shared fixture of the Rust tests (`fluid-core` `ai_review/fixture_tests.rs`).
const fixture = JSON.parse(
  readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../../fixtures/contracts/ai-review.json'), 'utf8'),
) as Record<string, any>;
const result = (name: string) => pluginResultSchema.parse(fixture[name]);

describe('interpret', () => {
  it('shows idle with the notice the server worded, and running with the same data', () => {
    const idle = interpret(result('idle'));
    expect(idle).toMatchObject({ phase: 'idle' });
    expect(noticeOf(idle.phase === 'idle' ? idle.idle : null)).toBe('This sends the diff of the changed files (secret-looking files are left out) to Claude Code. The agent runs in an empty directory with a reduced environment, but its own tools can still read files you can read and your own agent allow-rules apply.');
    expect(interpret(result('running')).phase).toBe('running');
  });

  it('hands a ready answer to the shared body untouched', () => {
    expect(interpret({ state: 'ready', data: { view: 'findings' } })).toEqual({ phase: 'ready', data: { view: 'findings' } });
  });

  it('turns each typed failure into a heading of its own and keeps the message', () => {
    for (const data of fixture['failures'] as { code: string; message: string }[]) {
      const view = interpret({ state: 'failed', data });
      expect(view).toMatchObject({ phase: 'failed', code: data.code, message: data.message });
      expect(failureTitle(data.code)).not.toBe('The review failed');
    }
    expect(failureTitle('something_new')).toBe('The review failed');
  });

  it('says so when a failure has no message, and keeps unsupported readable', () => {
    expect(interpret({ state: 'failed', data: null })).toMatchObject({ phase: 'failed', message: expect.stringContaining('no message') });
    expect(interpret({ state: 'unsupported', data: { message: 'no Rust here' } })).toEqual({ phase: 'unsupported', message: 'no Rust here' });
  });

  it('survives idle data it cannot read', () => {
    expect(interpret({ state: 'idle', data: 'nope' })).toEqual({ phase: 'idle', idle: null });
  });
});

describe('what the idle state tells the reviewer', () => {
  const idle = (agent: string | null): OnDemandIdle => ({ agent, notice: 'n', limits: [{ label: 'Files', value: '30' }, { label: 'Diff', value: '200 KiB' }] });

  it('lists the bounds of a run and never claims a run is possible without an agent', () => {
    expect(limitsLine(idle('Claude Code'))).toBe('Files 30 · Diff 200 KiB');
    expect(limitsLine(null)).toBe('');
    expect(canRun(idle('Claude Code'))).toBe(true);
    expect(canRun(idle(null))).toBe(false);
    expect(canRun(null)).toBe(true);
  });

  it('falls back on a generic privacy sentence', () => {
    expect(noticeOf(null)).toContain('secret-looking files are left out');
  });
});

describe('refusal', () => {
  it('reads a busy refusal as a run that is going', () => {
    expect(refusal(new ApiRequestError('busy', 'analysis_busy'))).toEqual({ phase: 'running', idle: null });
  });

  it('names a loopback refusal and any other failure', () => {
    expect(refusal(new ApiRequestError('only here', 'loopback_only'))).toMatchObject({ phase: 'failed', title: 'Only this computer can run it' });
    expect(refusal(new Error('network down'))).toMatchObject({ phase: 'failed', message: 'network down' });
  });
});
