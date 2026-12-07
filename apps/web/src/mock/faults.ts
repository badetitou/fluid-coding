/**
 * Mock-only switches for the states a server shows rarely, read from the page URL (`?fault=conflict`), so
 * every state of the findings panel can be driven without a server. Absent outside mock mode.
 */
export type Fault = 'ledger-error' | 'conflict' | 'loopback' | 'busy' | 'timeout' | 'none' | 'slow';

export function fault(): Fault | null {
  if (typeof window === 'undefined') return null;
  const value = new URLSearchParams(window.location.search).get('fault');
  return value === 'ledger-error' || value === 'conflict' || value === 'loopback' || value === 'busy' || value === 'timeout' || value === 'none' || value === 'slow' ? value : null;
}
