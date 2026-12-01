import type { ReactElement, ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ReviewOption, ReviewState } from '@fluid-coding/contracts';

// The web package has no DOM environment: hooks are stubbed so the component can be called as a function.
let seeded: ReviewState | null = null;
vi.mock('react', async (importOriginal) => {
  const actual = await importOriginal<typeof import('react')>();
  let call = 0;
  return {
    ...actual,
    useEffect: () => undefined,
    useRef: () => ({ current: null }),
    useState: (initial: unknown) => {
      const index = call++ % 3;
      return [index === 0 ? seeded : initial, () => undefined];
    },
  };
});
const navigate = vi.fn();
const select = vi.fn<(branch: string | null) => Promise<ReviewState>>();
vi.mock('../api/review', () => ({ reviewApi: { get: vi.fn(), select: (b: string | null) => select(b) } }));
vi.mock('react-router-dom', () => ({ useNavigate: () => navigate }));
vi.mock('../app/WorkspaceDataProvider', () => ({
  useWorkspace: () => ({ generation: 1, repo: { branch: 'main' } }),
  useReloadWorkspace: () => () => Promise.resolve(),
}));

import { ReviewSelector } from './ReviewSelector';

const option = (branch: string, kind: ReviewOption['kind'], current = false): ReviewOption => ({
  branch, kind, path: null, taskKey: null, ahead: null, current, deleteBlocker: null,
});
const feature = option('feat/x', 'branch');
const main = option('main', 'main');

function walk(node: ReactNode, visit: (element: ReactElement<Record<string, unknown>>) => void): void {
  if (!node || typeof node !== 'object') return;
  if (Array.isArray(node)) return node.forEach((child) => walk(child, visit));
  const element = node as ReactElement<Record<string, unknown>>;
  visit(element);
  walk(element.props?.children as ReactNode, visit);
}
function find(tree: ReactNode, match: (props: Record<string, unknown>) => boolean) {
  let found: Record<string, unknown> | null = null;
  walk(tree, (element) => {
    if (!found && match(element.props ?? {})) found = element.props;
  });
  return found as Record<string, unknown> | null;
}

describe('ReviewSelector', () => {
  beforeEach(() => {
    select.mockReset();
    select.mockResolvedValue({ active: null, options: [] });
  });

  it('renders nothing without options', () => {
    seeded = { active: null, options: [] };
    expect(ReviewSelector()).toBeNull();
  });

  it('offers "Review a branch" and no branch label while reviewing nothing', () => {
    seeded = { active: null, options: [main, feature] };
    const tree = ReviewSelector();
    expect(find(tree, (p) => p.className === 'review-label')?.children).toBe('Review a branch');
    expect(find(tree, (p) => p['data-reviewing'] === false)).not.toBeNull();
  });

  it('shows the reviewed branch as the scope', () => {
    seeded = { active: { branch: 'feat/x', path: '/w', base: 'main', taskKey: null }, options: [main, feature] };
    const tree = ReviewSelector();
    expect(find(tree, (p) => p.className === 'review-label')?.children).toBe('Reviewing feat/x');
    expect(find(tree, (p) => p['data-reviewing'] === true)).not.toBeNull();
  });

  it('selects a branch, and null for the main checkout', () => {
    seeded = { active: null, options: [main, feature] };
    const props = find(ReviewSelector(), (p) => typeof p.onChoose === 'function');
    const onChoose = props?.onChoose as (o: ReviewOption) => void;
    onChoose(feature);
    expect(select).toHaveBeenLastCalledWith('feat/x');
    onChoose(main);
    expect(select).toHaveBeenLastCalledWith(null);
  });
});
