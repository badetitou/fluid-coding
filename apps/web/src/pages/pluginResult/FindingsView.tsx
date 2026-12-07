import '../../styles/structure.css';
import type { CSSProperties } from 'react';
import { Pill, type PillTone } from '../../components/Pill';
import { VirtualList } from '../structure/VirtualList';
import type { FindingsDisplay } from './shapes';

const ROW = 64;
const VISIBLE = 8;
const TONES: Record<string, PillTone> = { verified: 'good', grounded: 'accent', unverified: 'warn' };

/**
 * The `findings` shape. Every row says its state ("unverified" is never softened) and the rule it
 * claims, so the reader knows what is being asserted. Same findings of one rule are one row with a count.
 */
export function FindingsView({ display }: { display: FindingsDisplay }) {
  if (display.empty) {
    return <p className="pr-note">Findings: {display.empty}.</p>;
  }
  const style = { '--pr-h': `${Math.min(display.rows.length, VISIBLE) * ROW + 2}px` } as CSSProperties;
  return (
    <div className="pr-rows" style={style}>
      <p className="pr-note">
        Scope: {display.scope}.
        {display.rules.length > 0 ? ` Per rule: ${display.rules.map((rule) => `${rule.rule} ${rule.text}`).join(', ')}.` : ''}
      </p>
      <VirtualList
        items={display.rows}
        rowHeight={ROW}
        label={`${display.rows.length} findings`}
        renderRow={(row) => (
          <div className="pr-finding" title={row.detail}>
            <span className="pr-finding-top">
              <Pill tone={TONES[row.state] ?? 'neutral'}>{row.state}</Pill>
              {row.approximate ? <Pill tone="warn">approximate</Pill> : null}
              <span className="pr-value">{row.label}</span>
              {row.repeats > 1 ? <span className="pr-meta">x {row.repeats} repeats</span> : null}
            </span>
            <span className="pr-meta">
              {row.rule}: {row.ruleSummary}
            </span>
            <span className="pr-meta">
              {row.path} {row.where} (source {row.source})
            </span>
          </div>
        )}
      />
      {display.note ? <p className="pr-note">{display.note}</p> : null}
    </div>
  );
}
