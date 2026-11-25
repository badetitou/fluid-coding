export function formatCount(value: number): string {
  return value.toLocaleString('en-US');
}

export function formatPercent(value: number): string {
  return `${Math.round(value * 100)}%`;
}

export function formatSigned(value: number): string {
  return value >= 0 ? `+${formatCount(value)}` : `−${formatCount(Math.abs(value))}`;
}

export function plural(count: number, singular: string, pluralForm?: string): string {
  const word = count === 1 ? singular : (pluralForm ?? `${singular}s`);
  return `${count} ${word}`;
}
