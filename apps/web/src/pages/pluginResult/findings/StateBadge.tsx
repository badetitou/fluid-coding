import { Pill, type PillTone } from '../../../components/Pill';
import type { Finding } from './model';

const TONES: Record<Finding['state'], PillTone> = { verified: 'good', grounded: 'accent', unverified: 'warn' };
/** A glyph per state next to the word, so no state is told by colour alone. */
const GLYPHS: Record<Finding['state'], string> = { verified: '✓', grounded: '◆', unverified: '?' };

/** The verification state of a finding: always the word, never softened. */
export function StateBadge({ state }: { state: Finding['state'] }) {
  return (
    <Pill tone={TONES[state]} title={`State: ${state}`}>
      <span aria-hidden="true">{GLYPHS[state]} </span>
      {state}
    </Pill>
  );
}
