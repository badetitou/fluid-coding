import '../../styles/structure.css';
import type { CSSProperties } from 'react';
import { Pill, type PillTone } from '../../components/Pill';
import { VirtualList } from '../structure/VirtualList';
import type { FindingsDisplay } from './shapes';
import { NOTE, VROWS } from './styles';

const ROW = 64;
const VISIBLE = 8;
const TONES: Record<string, PillTone> = { verified: 'good', grounded: 'accent', unverified: 'warn' };

/**
 * The `findings` shape. Every row says its state ("unverified" is never softened) and the rule it
 * claims, so the reader knows what is being asserted. Same findings of one rule are one row with a count.
 */
export function FindingsView({ display }: { display: FindingsDisplay }) {
  if (display.empty) {
    return <p className={NOTE}>Findings: {display.empty}.</p>;
  }
  const style = { '--pr-h': `${Math.min(display.rows.length, VISIBLE) * ROW + 2}px` } as CSSProperties;
  return (
    <div className="flex min-w-0 flex-col gap-2.5" style={style}>
      <p className={NOTE}>
        Scope: {display.scope}.
        {display.rules.length > 0 ? ` Per rule: ${display.rules.map((rule) => `${rule.rule} ${rule.text}`).join(', ')}.` : ''}
      </p>
      <VirtualList
        className={VROWS}
        items={display.rows}
        rowHeight={ROW}
        label={`${display.rows.length} findings`}
        renderRow={(row) => (
          <div className="flex min-w-0 flex-auto flex-col justify-center gap-0.5 overflow-hidden [&>*]:truncate" title={row.detail}>
            <span className="flex min-w-0 items-center gap-2">
              <Pill tone={TONES[row.state] ?? 'neutral'}>{row.state}</Pill>
              {row.approximate ? <Pill tone="warn">approximate</Pill> : null}
              <span>{row.label}</span>
              {row.repeats > 1 ? <span className="text-muted-foreground">x {row.repeats} repeats</span> : null}
            </span>
            <span className="text-muted-foreground">
              {row.rule}: {row.ruleSummary}
            </span>
            <span className="text-muted-foreground">
              {row.path} {row.where} (source {row.source})
            </span>
          </div>
        )}
      />
      {display.note ? <p className={NOTE}>{display.note}</p> : null}
    </div>
  );
}
