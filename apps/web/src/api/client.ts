// Typed seam between the web shell and the Rust workspace server.
// The prototype is mock-first: `VITE_API_MODE=server` flips these calls to /api.

export type ApiMode = 'mock' | 'server';

export const generation = 'g-0128';
export const apiBase = '/api';

// Production bundles (the local .app and release builds) always talk to the Rust server; mock mode
// is only reachable from `pnpm dev` without VITE_API_MODE=server.
export const apiMode: ApiMode = import.meta.env.PROD
  ? 'server'
  : import.meta.env['VITE_API_MODE'] === 'server'
    ? 'server'
    : 'mock';

async function readError(response: Response, path: string): Promise<Error> {
  let detail = `${response.status} ${response.statusText}`;
  try {
    const body = await response.json();
    if (body && typeof body === 'object' && 'error' in body && typeof body.error === 'string') {
      detail = body.error;
    }
  } catch {
    // Keep the status text when the body is not JSON.
  }
  return new Error(`${path} failed: ${detail}`);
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
