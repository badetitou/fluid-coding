// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/react';
import type { Task } from '@fluid-coding/contracts';
import { afterEach, describe, expect, it } from 'vitest';
import { ChainProgress } from './ChainProgress';

afterEach(cleanup);

const withChildren = {
  childCounts: { total: 5, done: 2, inProgress: 1 },
  childItems: [{ key: 'T-2', number: 7, title: 'Second step', status: 'in_progress' }],
} as unknown as Pick<Task, 'childCounts' | 'childItems'>;

describe('ChainProgress in a DOM', () => {
  it('renders the progress line with an accessible name', () => {
    render(<ChainProgress task={withChildren} />);
    const line = screen.getByLabelText(/^Sub-task chain: 2 of 5 done/);
    expect(line.textContent).toContain('2 of 5 done · 1 in progress');
    expect(line.textContent).toContain('Now: #7 Second step');
  });

  it('renders nothing without children', () => {
    const { container } = render(<ChainProgress task={{ childCounts: undefined, childItems: [] } as unknown as Pick<Task, 'childCounts' | 'childItems'>} />);
    expect(container.innerHTML).toBe('');
  });
});
