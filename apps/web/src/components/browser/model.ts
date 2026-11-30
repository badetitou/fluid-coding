import type { BrowserPage } from '@fluid-coding/contracts';

/** The panel's URL state. The server owns the page; this only tracks what the field and the view show. */
export interface BrowserPanelState {
  /** The address field: what the user typed, or the final URL of the page last loaded. */
  address: string;
  /** The page the server holds; `null` until one is opened. */
  page: BrowserPage | null;
  loading: boolean;
  /** The last refusal or failed load. The previous page stays visible under it. */
  error: string | null;
}

export const initialBrowserPanel: BrowserPanelState = {
  address: '',
  page: null,
  loading: false,
  error: null,
};

export function typeAddress(state: BrowserPanelState, address: string): BrowserPanelState {
  return { ...state, address, error: null };
}

/** Starts an open. An empty address is refused here, without a request. */
export function startOpen(state: BrowserPanelState): { state: BrowserPanelState; url: string | null } {
  const url = state.address.trim();
  if (url === '') {
    return { state: { ...state, error: 'Type an address to open.' }, url: null };
  }
  return { state: { ...state, address: url, loading: true, error: null }, url };
}

export function openSucceeded(state: BrowserPanelState, page: BrowserPage): BrowserPanelState {
  return { ...state, page, address: page.url, loading: false, error: null };
}

export function openFailed(state: BrowserPanelState, message: string): BrowserPanelState {
  return { ...state, loading: false, error: message };
}

/**
 * Takes the server's current page, for example one an agent opened while the dock was closed. An
 * open already in flight is not overwritten; its own result arrives next.
 */
export function syncPage(state: BrowserPanelState, page: BrowserPage | null): BrowserPanelState {
  if (state.loading || page === null) return state;
  return { ...state, page, address: page.url, error: null };
}

/** The one line under the address field: what is happening, or what to do next. */
export function statusLine(state: BrowserPanelState): string {
  if (state.error) return state.error;
  if (state.loading) return 'Loading the page…';
  if (state.page === null) return 'No page open. Type an address, or let an agent open one.';
  const cut = state.page.textTruncated ? ', cut at the limit' : '';
  return `${state.page.text.length.toLocaleString('en-US')} characters of visible text${cut}.`;
}
