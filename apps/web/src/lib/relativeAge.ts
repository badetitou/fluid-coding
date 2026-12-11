/** "now", "42s ago", "2m ago", "3h ago", "2d ago": how long before `now` (ms) the ISO time `at` was. Empty when unreadable. */
export function relativeAge(now: number, at: string): string {
  const time = Date.parse(at);
  if (Number.isNaN(time)) return '';
  const seconds = Math.floor(Math.max(0, now - time) / 1000);
  if (seconds < 10) return 'now';
  if (seconds < 60) return `${seconds}s ago`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.floor(hours / 24)}d ago`;
}
