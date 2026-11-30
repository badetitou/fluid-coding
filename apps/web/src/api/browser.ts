import {
  browserErrorBodySchema,
  browserPageSchema,
  browserPageStateSchema,
  type BrowserErrorCode,
  type BrowserPage,
} from '@fluid-coding/contracts';
import { apiBase, apiMode } from './client';

/** A browser request the server refused or failed, with its typed code when the body had one. */
export class BrowserRequestError extends Error {
  readonly code: BrowserErrorCode | 'unknown';

  constructor(message: string, code: BrowserErrorCode | 'unknown') {
    super(message);
    this.name = 'BrowserRequestError';
    this.code = code;
  }
}

const mockMessage = 'The agent browser needs the local server; it is not available in mock mode.';

/** The page the agent browser holds, or `null` when none is open. */
export async function fetchBrowserPage(): Promise<BrowserPage | null> {
  if (apiMode === 'mock') return null;
  const response = await fetch(`${apiBase}/browser/page`, { headers: { accept: 'application/json' } });
  if (!response.ok) throw await browserError(response);
  return browserPageStateSchema.parse(await response.json());
}

/** Opens `url` in the agent browser; a refusal or failed load rejects with a typed error. */
export async function openBrowserPage(url: string): Promise<BrowserPage> {
  if (apiMode === 'mock') throw new BrowserRequestError(mockMessage, 'unknown');
  const response = await fetch(`${apiBase}/browser/open`, {
    method: 'POST',
    headers: { accept: 'application/json', 'content-type': 'application/json' },
    body: JSON.stringify({ url }),
  });
  if (!response.ok) throw await browserError(response);
  return browserPageSchema.parse(await response.json());
}

async function browserError(response: Response): Promise<BrowserRequestError> {
  try {
    const body = browserErrorBodySchema.parse(await response.json());
    return new BrowserRequestError(body.error, body.code);
  } catch {
    return new BrowserRequestError(`The browser request failed (${response.status}).`, 'unknown');
  }
}
