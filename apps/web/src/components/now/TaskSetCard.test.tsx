import { renderToStaticMarkup } from 'react-dom/server';
import type { TaskIntakeSetItem } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { ProposalCard } from './ProposalCard';
import { TaskSetCard } from './TaskSetCard';

const items: TaskIntakeSetItem[] = [
  { ref: 'p', title: 'Export rows', body: 'Context here\nmore', parent: null, related: [] },
  { ref: 'c', title: 'CSV button', body: '', parent: 'p', related: [] },
  { ref: 'd', title: 'Docs page', body: '', parent: null, related: ['p'] },
];
const noop = () => undefined;

describe('TaskSetCard', () => {
  it('lists every issue of the set, with the parent and related links named', () => {
    const html = renderToStaticMarkup(
      <TaskSetCard items={items} busy={false} onCreate={noop} onDiscard={noop} />,
    );
    expect(html).toContain('aria-label="Proposed issues"');
    expect(html).toContain('3 issues · 1 child issue · 1 linked');
    expect(html).toContain('CSV button');
    expect(html).toContain('child of Export rows');
    expect(html).toContain('related to Export rows');
    expect(html).toContain('Context here');
    expect(html).toContain('Create issues');
    expect(html).toContain('local board');
  });

  it('disables both buttons while the set is being created', () => {
    const html = renderToStaticMarkup(
      <TaskSetCard items={items} busy onCreate={noop} onDiscard={noop} />,
    );
    expect(html.match(/disabled=""/g)?.length).toBe(2);
    expect(html).toContain('Creating…');
  });

  it('is chosen by the proposal wrapper when a set is present, and nothing when empty', () => {
    const withSet = renderToStaticMarkup(
      <ProposalCard draft={null} set={items} busy={false} onCreate={noop} onDiscard={noop} />,
    );
    expect(withSet).toContain('aria-label="Proposed issues"');
    const empty = renderToStaticMarkup(
      <ProposalCard draft={null} set={[]} busy={false} onCreate={noop} onDiscard={noop} />,
    );
    expect(empty).toBe('');
  });
});
