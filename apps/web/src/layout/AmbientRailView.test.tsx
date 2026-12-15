import { renderToStaticMarkup } from 'react-dom/server';
import type { NeedsYouItem, Now } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { AmbientRailView } from './AmbientRailView';

const q: NeedsYouItem = { kind: 'question', sessionId: 's1', taskKey: 't', title: 'T', question: 'Which database should we use for the cache layer?', unblocks: 1, since: null };
const agent = (runState: string) => ({ sessionId: 's', taskKey: 't', title: 'x', model: 'm', runState, questionPending: false, lastActivityAt: '' });
function nowOf(running: number, items: NeedsYouItem[], count = items.length): Now {
  return { fleet: { count: running, items: Array.from({ length: running }, () => agent('running')) }, needsYou: { count, items } } as unknown as Now;
}
const html = (now: Now | null, loading = false, error: string | null = null) =>
  renderToStaticMarkup(<AmbientRailView now={now} loading={loading} error={error} onAction={() => undefined} onRetry={() => undefined} />);

describe('ambient rail', () => {
  it('stays calm with no agents', () => {
    const out = html(nowOf(0, []));
    expect(out).not.toContain('running');
    expect(out).not.toContain('button');
    expect(out).toContain('aria-live="polite"');
  });
  it('reserves space while loading', () => {
    const out = html(null, true);
    expect(out).toContain('data-status="loading"');
    expect(out).not.toContain('Retry');
  });
  it('shows counts, the first item with one action and a pulse that respects reduced motion', () => {
    const out = html(nowOf(2, [q], 3));
    expect(out).toContain('2 agents running');
    expect(out).toContain('3 waiting on you');
    expect(out).toContain('title="Which database should we use for the cache layer?"');
    expect(out).toContain('Answer: Which database');
    expect(out).toContain('motion-safe:animate-pulse');
    expect(out.match(/<button/g)).toHaveLength(1);
  });
  it('says an agent needs you while a question waits, and clears when none does', () => {
    expect(html(nowOf(1, [q]))).toContain('an agent needs you');
    const patchOnly: NeedsYouItem = { kind: 'patch', patchId: 'p', taskKey: 't', summary: 'Edit 2 files', fileCount: 2, unblocks: 0, since: null };
    const out = html(nowOf(0, [patchOnly]));
    expect(out).not.toContain('an agent needs you');
    expect(out).toContain('1 waiting on you');
    expect(html(nowOf(0, []))).not.toContain('an agent needs you');
  });
  it('caps big counts', () => {
    expect(html(nowOf(150, []))).toContain('99+ agents running');
  });
  it('ellipsises long titles but keeps the full text in title', () => {
    const long = 'x'.repeat(200);
    const out = html(nowOf(0, [{ ...q, question: long }]));
    expect(out).toContain(`title="${long}"`);
    expect(out).toContain('…');
  });
  it('flags stale data and keeps it, with retry', () => {
    const out = html(nowOf(1, [q]), false, 'boom');
    expect(out).toContain('Agent status is stale');
    expect(out).toContain('1 agent running');
    expect(out).toContain('Retry');
  });
  it('says unavailable with no data', () => {
    const out = html(null, false, 'boom');
    expect(out).toContain('Agent status unavailable');
    expect(out).toContain('Retry');
  });
  it('never overlaps its neighbours at narrow width', () => {
    const out = html(nowOf(1, [q]));
    // Counts and the action never shrink (the bar scrolls under 720px); only the title hides under 480px.
    expect(out).toContain('whitespace-nowrap');
    expect(out).toContain('max-[720px]:shrink-0');
    expect(out).toContain('max-[480px]:hidden');
    expect(out).toMatch(/<button[^>]*shrink-0[^>]*aria-label="Answer: Which database/);
  });
});
