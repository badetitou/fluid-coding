/** The one-time token from `#<token>`; null when the fragment is empty. */
export function tokenFromHash(hash: string): string | null {
  const token = decodeURIComponent(hash.replace(/^#/, '')).trim();
  return token === '' ? null : token;
}

/** What to tell the person holding the phone for each way redeeming can fail. */
export function redeemFailure(status: number | null): string {
  if (status === null) return 'Could not reach the computer. Check that both devices are on the same Wi-Fi.';
  if (status === 401) return 'This code was already used. Ask for a new one on the computer.';
  if (status === 410) return 'This code expired. Ask for a new one on the computer.';
  return `The computer refused the code (error ${status}).`;
}
