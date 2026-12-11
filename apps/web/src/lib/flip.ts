export interface Point {
  x: number;
  y: number;
}

/** The move each card made since the last layout: only the ones that actually moved. */
export function flipDeltas(before: Map<string, Point>, after: Map<string, Point>): Map<string, Point> {
  const deltas = new Map<string, Point>();
  for (const [key, now] of after) {
    const was = before.get(key);
    if (!was) continue;
    const dx = was.x - now.x;
    const dy = was.y - now.y;
    if (Math.abs(dx) >= 1 || Math.abs(dy) >= 1) deltas.set(key, { x: dx, y: dy });
  }
  return deltas;
}

/** Cards that appeared since the last layout fade in; they have no previous position. */
export function enteringKeys(before: Map<string, Point>, after: Map<string, Point>): string[] {
  return [...after.keys()].filter((key) => before.size > 0 && !before.has(key));
}
