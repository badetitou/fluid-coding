import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { resetFirstAction } from './now/firstAction';

const state = { now: null as unknown, loading: true };
vi.mock('./now/useNow', () => ({ useNow: () => ({ ...state, error: null, refreshing: false, refetch: () => undefined }) }));

import { HomeRedirect } from './HomeRedirect';

const render = () => renderToStaticMarkup(<MemoryRouter><HomeRedirect /></MemoryRouter>);

describe('HomeRedirect', () => {
  beforeEach(() => { resetFirstAction(); state.now = null; state.loading = true; });

  it('waits with an accessible status while loading', () => {
    expect(render()).toContain('Finding what to do first');
  });

  it('does not stay blank when the request failed', () => {
    state.loading = false;
    expect(render()).not.toContain('Finding what to do first');
  });
});
