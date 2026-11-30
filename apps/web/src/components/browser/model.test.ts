import type { BrowserPage } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  initialBrowserPanel,
  openFailed,
  openSucceeded,
  startOpen,
  statusLine,
  syncPage,
  typeAddress,
} from './model';

const page: BrowserPage = {
  url: 'https://example.com/docs',
  title: 'Docs',
  text: 'Hello world',
  textTruncated: false,
};

describe('browser panel URL state', () => {
  it('refuses an empty address without starting a request', () => {
    const typed = typeAddress(initialBrowserPanel, '   ');
    const { state, url } = startOpen(typed);
    expect(url).toBeNull();
    expect(state.loading).toBe(false);
    expect(state.error).toBe('Type an address to open.');
  });

  it('trims the typed address and marks the open as loading', () => {
    const { state, url } = startOpen(typeAddress(initialBrowserPanel, '  example.com/docs '));
    expect(url).toBe('example.com/docs');
    expect(state.address).toBe('example.com/docs');
    expect(state.loading).toBe(true);
    expect(statusLine(state)).toBe('Loading the page…');
  });

  it('shows the final URL after a successful open, not the typed one', () => {
    const { state } = startOpen(typeAddress(initialBrowserPanel, 'example.com/old'));
    const opened = openSucceeded(state, page);
    expect(opened.address).toBe('https://example.com/docs');
    expect(opened.page).toEqual(page);
    expect(opened.loading).toBe(false);
    expect(statusLine(opened)).toBe('11 characters of visible text.');
  });

  it('keeps the previous page and the typed address when an open fails', () => {
    const shown = openSucceeded(initialBrowserPanel, page);
    const { state } = startOpen(typeAddress(shown, 'http://127.0.0.1/'));
    const failed = openFailed(state, 'host 127.0.0.1 is blocked');
    expect(failed.page).toEqual(page);
    expect(failed.address).toBe('http://127.0.0.1/');
    expect(failed.loading).toBe(false);
    expect(statusLine(failed)).toBe('host 127.0.0.1 is blocked');
  });

  it('clears the error when the user types again', () => {
    const failed = openFailed(initialBrowserPanel, 'timeout');
    expect(typeAddress(failed, 'x').error).toBeNull();
  });

  it('follows the page an agent opened, but not over an open in flight', () => {
    const synced = syncPage(initialBrowserPanel, page);
    expect(synced.address).toBe('https://example.com/docs');
    expect(syncPage(initialBrowserPanel, null)).toBe(initialBrowserPanel);

    const { state: inFlight } = startOpen(typeAddress(initialBrowserPanel, 'example.com/new'));
    expect(syncPage(inFlight, page)).toBe(inFlight);
  });

  it('says what to do when no page is open and flags truncated text', () => {
    expect(statusLine(initialBrowserPanel)).toBe(
      'No page open. Type an address, or let an agent open one.',
    );
    const cut = openSucceeded(initialBrowserPanel, { ...page, textTruncated: true });
    expect(statusLine(cut)).toContain('cut at the limit');
  });
});
