import { describe, expect, it } from 'vitest';
import { boardHref, initialTaskRefreshState, parseBoardTask, resolveBoardTask, withoutBoardTask, reduceTaskRefresh, refreshButtonState } from './model';

describe('reduceTaskRefresh', () => {
  it('starts loading on mount so the first load shows the indicator', () => {
    expect(initialTaskRefreshState).toEqual({ loading: true, error: null });
  });

  it('marks a request in flight and clears the previous error', () => {
    const failed = reduceTaskRefresh(initialTaskRefreshState, { type: 'failed', message: 'offline' });
    expect(reduceTaskRefresh(failed, { type: 'started' })).toEqual({ loading: true, error: null });
  });

  it('stops loading without an error on success', () => {
    const loading = reduceTaskRefresh(initialTaskRefreshState, { type: 'started' });
    expect(reduceTaskRefresh(loading, { type: 'succeeded' })).toEqual({ loading: false, error: null });
  });

  it('stops loading and keeps the message on failure', () => {
    const loading = reduceTaskRefresh(initialTaskRefreshState, { type: 'started' });
    expect(reduceTaskRefresh(loading, { type: 'failed', message: 'network down' })).toEqual({
      loading: false,
      error: 'network down',
    });
  });

  it('falls back to a generic message when the failure has none', () => {
    const next = reduceTaskRefresh(initialTaskRefreshState, { type: 'failed', message: '   ' });
    expect(next).toEqual({ loading: false, error: 'failed to load tasks' });
  });
});

describe('refreshButtonState', () => {
  it('is enabled with the Refresh label when idle', () => {
    expect(refreshButtonState({ loading: false, error: null })).toEqual({
      disabled: false,
      busy: false,
      label: 'Refresh',
    });
  });

  it('is disabled and busy while a request is in flight', () => {
    expect(refreshButtonState({ loading: true, error: null })).toEqual({
      disabled: true,
      busy: true,
      label: 'Refreshing…',
    });
  });

  it('is enabled again after a failure so the user can retry', () => {
    const state = reduceTaskRefresh(initialTaskRefreshState, { type: 'failed', message: 'offline' });
    expect(refreshButtonState(state).disabled).toBe(false);
  });
});

describe('board task target', () => {
  it('builds and parses the link', () => {
    expect(boardHref('owner/repo#3')).toBe('/board?task=owner%2Frepo%233');
    expect(parseBoardTask('?task=owner%2Frepo%233')).toBe('owner/repo#3');
  });
  it('treats a missing or blank value as no request', () => {
    expect(parseBoardTask('')).toBeNull();
    expect(parseBoardTask('?task=%20')).toBeNull();
  });
  it('strips only the task parameter', () => {
    expect(withoutBoardTask('?task=a&x=1')).toBe('?x=1');
    expect(withoutBoardTask('?task=a')).toBe('');
  });
  it('resolves a key only when the board holds it', () => {
    expect(resolveBoardTask('local:1', [{ key: 'local:1' }])).toBe('local:1');
    expect(resolveBoardTask('nope', [{ key: 'local:1' }])).toBeNull();
    expect(resolveBoardTask('local:1', [])).toBeNull();
  });
});
