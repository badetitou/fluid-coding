import { onDemandIdleSchema, type OnDemandIdle, type PluginResult } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../api/client';
import { problemOf } from './model';

// Pure logic of the on-demand tab (#319): an analysis that runs only when the reviewer asks answers
// `idle` until then. The server decides every state; this only turns an answer into what the tab shows.

export type OnDemandView =
  | { phase: 'loading' }
  | { phase: 'idle'; idle: OnDemandIdle | null }
  | { phase: 'running'; idle: OnDemandIdle | null }
  | { phase: 'ready'; data: unknown }
  | { phase: 'failed'; code: string; title: string; message: string }
  | { phase: 'unsupported'; message: string };

/** What each typed error of the AI review says, in a heading. */
const TITLES: Record<string, string> = {
  agent_unavailable: 'The agent could not run',
  timeout: 'The review timed out',
  no_changes: 'There is nothing to review',
  unparseable_answer: 'The agent’s answer could not be read',
  budget_exceeded: 'The change is too large for the budget',
  canceled: 'The review was stopped',
  agent_not_confinable: 'This agent cannot be confined for review',
  loopback_only: 'Only this computer can run it',
};

export function failureTitle(code: string): string {
  return TITLES[code] ?? 'The review failed';
}

const idleOf = (data: unknown): OnDemandIdle | null => {
  const parsed = onDemandIdleSchema.safeParse(data);
  return parsed.success ? parsed.data : null;
};

/** The state of one answer: `ready` data goes to the shared result body, the rest to this tab's states. */
export function interpret(result: PluginResult): OnDemandView {
  switch (result.state) {
    case 'idle':
      return { phase: 'idle', idle: idleOf(result.data) };
    case 'running':
      return { phase: 'running', idle: idleOf(result.data) };
    case 'ready':
      return { phase: 'ready', data: result.data };
    case 'failed': {
      const problem = problemOf(result.data);
      const code = problem?.code ?? '';
      return { phase: 'failed', code, title: failureTitle(code), message: problem?.message ?? 'The analysis reported a failure and gave no message.' };
    }
    case 'unsupported':
      return { phase: 'unsupported', message: problemOf(result.data)?.message ?? 'The analysis does not support this project.' };
    case 'indexing':
      return { phase: 'failed', code: '', title: 'The project is still being indexed', message: 'Try again in a moment.' };
  }
}

/** A request the server refused or that did not arrive: busy means another run is going, anything else is a failure. */
export function refusal(error: unknown): OnDemandView {
  if (error instanceof ApiRequestError && error.code === 'analysis_busy') return { phase: 'running', idle: null };
  const code = error instanceof ApiRequestError ? (error.code ?? '') : '';
  return { phase: 'failed', code, title: failureTitle(code), message: error instanceof Error ? error.message : String(error) };
}

/** "Files 30 · Diff 200 KiB · Timeout 300 s": the bounds of a run, as the server states them. */
export function limitsLine(idle: OnDemandIdle | null): string {
  return idle ? idle.limits.map((limit) => `${limit.label} ${limit.value}`).join(' · ') : '';
}

/** The sentence under the heading: where the diff goes, as the server worded it. */
export function noticeOf(idle: OnDemandIdle | null): string {
  return idle?.notice ?? 'Running sends the diff of the changed files (secret-looking files are left out) to your default agent.';
}

/** Whether the agent can run at all: without one the Run action would only fail. */
export function canRun(idle: OnDemandIdle | null): boolean {
  return idle === null || idle.agent !== null;
}
