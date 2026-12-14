// Typed seam between the web shell and the Rust workspace server.
// The prototype is mock-first: `VITE_API_MODE=server` flips these calls to /api.

export type ApiMode = 'mock' | 'server';

export const apiBase = '/api';

// Production bundles (the local .app and release builds) always talk to the Rust server; mock mode
// is only reachable from `pnpm dev` without VITE_API_MODE=server.
export const apiMode: ApiMode = import.meta.env.PROD
  ? 'server'
  : import.meta.env['VITE_API_MODE'] === 'server'
    ? 'server'
    : 'mock';

/** A refused request; `code` and `files` are set when the server typed the refusal (for example `main_dirty`). */
export class ApiRequestError extends Error {
  constructor(
    message: string,
    readonly code: string | null = null,
    readonly files: string[] = [],
    readonly status: number | null = null,
  ) {
    super(message);
  }
}

async function readError(response: Response, path: string): Promise<Error> {
  let detail = `${response.status} ${response.statusText}`;
  let code: string | null = null;
  let files: string[] = [];
  try {
    const body: unknown = await response.json();
    if (body && typeof body === 'object') {
      const fields = body as Record<string, unknown>;
      if (typeof fields['error'] === 'string') detail = fields['error'];
      if (typeof fields['code'] === 'string') code = fields['code'];
      if (Array.isArray(fields['files'])) files = fields['files'].filter((file): file is string => typeof file === 'string');
    }
  } catch {
    // Keep the status text when the body is not JSON.
  }
  return new ApiRequestError(`${path} failed: ${detail}`, code, files, response.status);
}

export async function sendJson<T>(
  path: string,
  method: 'POST' | 'PATCH' | 'PUT',
  body: unknown,
): Promise<T> {
  const response = await fetch(`${apiBase}${path}`, {
    method,
    headers: { accept: 'application/json', 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!response.ok) {
    throw await readError(response, path);
  }
  return (await response.json()) as T;
}

export async function getJson<T>(path: string): Promise<T> {
  const response = await fetch(`${apiBase}${path}`, {
    headers: { accept: 'application/json' },
  });
  if (!response.ok) {
    throw await readError(response, path);
  }
  return (await response.json()) as T;
}

export async function deleteJson<T>(path: string): Promise<T> {
  const response = await fetch(`${apiBase}${path}`, {
    method: 'DELETE',
    headers: { accept: 'application/json' },
  });
  if (!response.ok) throw await readError(response, path);
  return (await response.json()) as T;
}
