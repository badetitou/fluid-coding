import type { OnDemandIdle } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { OnDemandStatus } from './OnDemandStatus';
import type { OnDemandView } from './onDemand';

// No DOM environment: static markup covers what each state of the on-demand tab renders.

const noop = () => undefined;
const idle: OnDemandIdle = {
  agent: 'Claude Code',
  notice: 'This sends the changed files to Claude Code.',
  limits: [{ label: 'Files', value: '30' }, { label: 'Timeout', value: '300 s' }],
};
const html = (view: Exclude<OnDemandView, { phase: 'ready' | 'unsupported' }>) =>
  renderToStaticMarkup(<OnDemandStatus view={view} onRun={noop} onCancel={noop} />);

describe('OnDemandStatus', () => {
  it('idle says where the diff goes, lists the bounds and offers the run', () => {
    const out = html({ phase: 'idle', idle });
    expect(out).toContain('This sends the changed files to Claude Code.');
    expect(out).toContain('Files 30 · Timeout 300 s');
    expect(out).toContain('Run AI review');
    expect(out).not.toMatch(/ disabled[ =>]/);
  });

  it('idle disables the run when no agent is configured', () => {
    expect(html({ phase: 'idle', idle: { ...idle, agent: null } })).toContain('disabled');
  });

  it('running announces itself, claims no more than it enforces and offers to cancel', () => {
    const out = html({ phase: 'running', idle });
    expect(out).toContain('role="status"');
    expect(out).not.toContain('Nothing in the project is written');
    expect(out).toContain('Cancel');
    expect(out).not.toContain('Run AI review');
  });

  it('a typed failure is an alert with its message and a retry', () => {
    const out = html({ phase: 'failed', code: 'timeout', title: 'The review timed out', message: 'The agent did not answer within 300 seconds.' });
    expect(out).toContain('role="alert"');
    expect(out).toContain('The review timed out');
    expect(out).toContain('did not answer within 300 seconds');
    expect(out).toContain('Try again');
  });
});
