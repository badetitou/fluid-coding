import type { PluginFindings, PluginResult } from '@fluid-coding/contracts';
import { ApiRequestError } from '../api/client';
import { fault } from './faults';

// Mock-mode stand-in for the on-demand AI review (#319): idle until "Run AI review" is clicked, then the
// answer the server would give, anchored on the mock diffs, through the same findings panel. The real
// checks (taxonomy, grounding, dedupe) are Rust; this only carries the wire shape. Drive the other
// states with `?fault=` (timeout, busy, loopback, none, slow).

const PATH = '/analysis/ai-review/findings';
const CORRECTNESS = 'The code does not do what it appears meant to do';
const ERRORS = 'A failure is ignored, swallowed or reported without context';
const TESTS = 'Changed behaviour has no test that would catch a regression';

const idle = {
  agent: 'Claude Code',
  notice: 'This sends the diff of the changed files (secret-looking files are left out) to Claude Code. The agent runs in an empty directory with a reduced environment, but its own tools can still read files you can read and your own agent allow-rules apply.',
  limits: [
    { label: 'Files', value: '30' },
    { label: 'Diff', value: '200 KiB' },
    { label: 'Timeout', value: '300 s' },
    { label: 'Findings', value: '40' },
  ],
};

type Finding = PluginFindings['findings'][number];

const finding = (n: number, path: string, line: number, rule: string, ruleSummary: string, label: string, detail?: string): Finding => ({
  id: `ai-review:mock-${n}`,
  path,
  side: 'new',
  line,
  kind: 'chip',
  label,
  ...(detail ? { detail } : {}),
  confidence: n % 2 === 0 ? 'low' : 'likely',
  approximate: false,
  source: 'ai-review',
  rule: `ai-review.${rule}`,
  ruleSummary,
  state: n === 1 ? 'grounded' : 'unverified',
  repeatKey: `ai-review.${rule}:mock-key-${n}`,
});

const answer: PluginFindings = {
  view: 'findings',
  scope:
    'AI review of 5 changed files: 1 secret-looking file left out. 5 of 7 findings listed. Dropped: 3 ungrounded, 1 unknown rule, 2 duplicates, 0 malformed. A model’s reading of the diff: not exhaustive, not a proof.',
  findings: [
    finding(1, 'src/tags/applyTag.ts', 5, 'correctness', CORRECTNESS, 'Applying a tag twice keeps the first assignment', 'The change says the latest tag wins, but applyTag returns early when the key exists, so the second call is ignored.'),
    finding(2, 'src/tags/applyTag.ts', 7, 'error-handling', ERRORS, 'An empty tag name is accepted without an error'),
    finding(3, 'src/tags/orphans.ts', 12, 'correctness', CORRECTNESS, 'The sweep treats a tag with a trailing space as an orphan'),
    finding(4, 'src/codegraph/SymbolLinker.ts', 9, 'tests-missing', TESTS, 'The new linking branch has no test'),
    finding(5, 'src/auth/login.ts', 40, 'correctness', CORRECTNESS, 'An expired session is rotated, not rejected'),
  ],
  shown: 5,
  total: 7,
  rules: [
    { rule: 'ai-review.correctness', shown: 3, total: 4 },
    { rule: 'ai-review.error-handling', shown: 1, total: 2 },
    { rule: 'ai-review.tests-missing', shown: 1, total: 1 },
  ],
  dropped: { ungrounded: 3, unknownRule: 1, duplicates: 2, malformed: 0 },
};

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

let finished = false;
let running = false;
let stop: (() => void) | null = null;

export const isMockOnDemand = (path: string): boolean => path === PATH;

/** The `GET` of the on-demand result: its last answer, else idle (or running while a run is going). */
export function mockAiReviewResult(): PluginResult {
  if (running) return { state: 'running', data: idle };
  return finished ? { state: 'ready', data: fault() === 'none' ? { ...answer, findings: [], shown: 0, total: 0, rules: [] } : answer } : { state: 'idle', data: idle };
}

export async function mockAiReviewStart(): Promise<PluginResult> {
  if (fault() === 'loopback') throw new ApiRequestError(`${PATH}/run failed: an on-demand analysis can only be started or stopped from this computer`, 'loopback_only');
  if (fault() === 'busy' || running) throw new ApiRequestError(`${PATH}/run failed: an AI review is already running for this project`, 'analysis_busy');
  running = true;
  const canceled = new Promise<'canceled'>((resolve) => {
    stop = () => resolve('canceled');
  });
  const outcome = await Promise.race([wait(fault() === 'slow' ? 60_000 : 1800).then(() => 'done' as const), canceled]);
  running = false;
  stop = null;
  if (outcome === 'canceled') return { state: 'failed', data: { code: 'canceled', message: 'The review was stopped.' } };
  if (fault() === 'timeout') return { state: 'failed', data: { code: 'timeout', message: 'The agent did not answer within 300 seconds.' } };
  finished = true;
  return mockAiReviewResult();
}

export function mockAiReviewCancel(): { canceled: boolean } {
  const wasRunning = stop !== null;
  stop?.();
  return { canceled: wasRunning };
}
