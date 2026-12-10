import type { ReviewOption } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ReviewOptions } from './ReviewOptions';

const noop = () => undefined;

const option = (overrides: Partial<ReviewOption>): ReviewOption => ({
  branch: 'spike',
  kind: 'branch',
  path: null,
  taskKey: null,
  ahead: null,
  current: false,
  deleteBlocker: null,
  ...overrides,
});

const render = (options: ReviewOption[]) =>
  renderToStaticMarkup(
    <ReviewOptions
      options={options}
      busyBranch={null}
      deleting={null}
      onChoose={noop}
      onDelete={noop}
    />,
  );

describe('ReviewOptions delete action', () => {
  it('offers an enabled delete for a deletable branch', () => {
    const markup = render([option({})]);
    expect(markup).toContain('aria-label="Delete branch spike"');
    expect(markup).not.toMatch(/<button[^>]*aria-label="Delete branch spike"[^>]*disabled/);
    expect(markup).not.toMatch(/<button[^>]*disabled=""[^>]*aria-label="Delete branch spike"/);
    expect(markup).not.toContain('Cannot delete');
  });

  it('disables delete and shows the reason for a blocked branch', () => {
    const markup = render([
      option({
        branch: 'main',
        kind: 'main',
        taskKey: null,
        deleteBlocker: 'checked out in the main checkout',
      }),
    ]);
    expect(markup).toMatch(/<button[^>]*disabled=""[^>]*aria-label="Delete branch main"/);
    expect(markup).toContain('Cannot delete: checked out in the main checkout');
  });
});
