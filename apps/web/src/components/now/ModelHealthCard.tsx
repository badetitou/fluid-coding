import { useState, type ReactNode, type SyntheticEvent } from 'react';
import { Link } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { NAME_RESOLVED_NOTE } from '../../lib/modelAnalysis';
import {
  cycleLabel,
  modelHealthSummary,
  modelHealthTone,
  modelHealthWarningCount,
} from '../../pages/now/model';
import { defaultStorage, readOpen, writeOpen, type HealthStorage } from '../../pages/now/healthPref';
import { Pill } from '../Pill';
import { Icon } from '../Icon';

interface ModelHealthCardProps {
  warnings: Now['warnings'];
  /** Compact Model analysis from `/api/now`; null when that source failed. */
  health: Now['modelHealth'];
  /** The `modelHealth` section error, when the source failed. */
  error: string | null;
  /** Tests only. Defaults to window.localStorage, resolved defensively. */
  storage?: HealthStorage;
}

function More({ count, shown }: { count: number; shown: number }): ReactNode {
  return count > shown ? <li className="now-more">+{count - shown} more</li> : null;
}

function WarningList({ items, count }: { items: string[]; count: number }): ReactNode {
  if (items.length === 0) {
    return <p className="now-health-note">No warnings.</p>;
  }
  return (
    <ul className="now-warnings">
      {items.map((warning, index) => (
        <li className="now-warning" key={index}>
          {warning}
        </li>
      ))}
      <More count={count} shown={items.length} />
    </ul>
  );
}

export function ModelHealthCard({ warnings, health, error, storage }: ModelHealthCardProps) {
  const store = storage ?? defaultStorage();
  const [open, setOpen] = useState(() => readOpen(store));
  const warningCount = modelHealthWarningCount(warnings, health);

  function handleToggle(event: SyntheticEvent<HTMLDetailsElement>) {
    const next = event.currentTarget.open;
    setOpen(next);
    writeOpen(store, next);
  }

  return (
    <details className="panel now-health" open={open} onToggle={handleToggle}>
      <summary className="now-health-summary">
        <span className="panel-title">
          <span className="now-marker" aria-hidden="true">
            6
          </span>
          Model health
        </span>
        <Pill tone={modelHealthTone(health, warningCount)}>
          {modelHealthSummary(health, warningCount)}
        </Pill>
      </summary>
      <div className="panel-body now-health-body">
        {health === null ? (
          <p className="now-health-note" role="alert">
            Model analysis unavailable: {error ?? 'no response'}
          </p>
        ) : (
          <>
            <p className="now-health-group">cycles ({health.cycles.count})</p>
            {health.cycles.items.length === 0 ? (
              <p className="now-health-note">No cycles detected.</p>
            ) : (
              <ul className="now-health-items">
                {health.cycles.items.map((cycle, index) => (
                  <li className="now-health-item" key={index}>
                    {cycleLabel(cycle.entities)}
                  </li>
                ))}
                <More count={health.cycles.count} shown={health.cycles.items.length} />
              </ul>
            )}
            {health.cycles.count > 0 ? (
              <p className="now-health-note">{NAME_RESOLVED_NOTE}</p>
            ) : null}
            <p className="now-health-group">impacted cells ({health.impactedCells.count})</p>
            {health.impactedCells.items.length === 0 ? (
              <p className="now-health-note">No impacted cells.</p>
            ) : (
              <ul className="now-health-items">
                {health.impactedCells.items.map((cell, index) => (
                  <li className="now-health-item" key={index}>
                    {cell.id} · distance {cell.distance}
                  </li>
                ))}
                <More count={health.impactedCells.count} shown={health.impactedCells.items.length} />
              </ul>
            )}
            {health.warnings.count > 0 ? (
              <>
                <p className="now-health-group">model warnings ({health.warnings.count})</p>
                <WarningList items={health.warnings.items} count={health.warnings.count} />
              </>
            ) : null}
          </>
        )}
        <p className="now-health-group">indexing &amp; task warnings ({warnings.count})</p>
        <WarningList items={warnings.items} count={warnings.count} />
        <Link className="text-link" to="/structure">
          Full analysis <Icon name="arrow-right" size={12} />
        </Link>
      </div>
    </details>
  );
}
