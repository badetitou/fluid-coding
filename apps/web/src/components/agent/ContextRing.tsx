import type { ContextFill } from './contextModel';

const RADIUS = 7;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

/** A small ring that fills with the share of the agent's context in use. Hidden until it is known. */
export function ContextRing({ fill }: { fill: ContextFill | null }) {
  if (!fill) return null;
  return (
    <span className="context-ring" role="img" aria-label={fill.label} title={fill.label}>
      <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true" focusable="false">
        <circle cx="10" cy="10" r={RADIUS} fill="none" stroke="currentColor" strokeOpacity="0.25" strokeWidth="3" />
        <circle cx="10" cy="10" r={RADIUS} fill="none" stroke="currentColor" strokeWidth="3"
          strokeDasharray={CIRCUMFERENCE} strokeDashoffset={CIRCUMFERENCE * (1 - fill.ratio)}
          strokeLinecap="round" transform="rotate(-90 10 10)" />
      </svg>
    </span>
  );
}
