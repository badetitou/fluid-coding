import { useState, type SyntheticEvent } from 'react';
import type { Now } from '@fluid-coding/contracts';
import { modelHealthSummary, modelHealthTone } from '../../pages/now/model';
import { defaultStorage, readOpen, writeOpen, type HealthStorage } from '../../pages/now/healthPref';
import { Pill } from '../Pill';

interface ModelHealthCardProps {
  warnings: Now['warnings'];
  /** Tests only. Defaults to window.localStorage, resolved defensively. */
  storage?: HealthStorage;
}

export function ModelHealthCard({ warnings, storage }: ModelHealthCardProps) {
  const store = storage ?? defaultStorage();
  const [open, setOpen] = useState(() => readOpen(store));
  const count = warnings.count;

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
        <Pill tone={modelHealthTone(count)}>{modelHealthSummary(count)}</Pill>
      </summary>
      <div className="panel-body now-health-body">
        <p className="now-health-note">cycle analysis not available yet</p>
        {warnings.items.length === 0 ? (
          <p className="now-health-note">No indexing or task-parse warnings.</p>
        ) : (
          <ul className="now-warnings">
            {warnings.items.map((warning, index) => (
              <li className="now-warning" key={index}>
                {warning}
              </li>
            ))}
            {count > warnings.items.length ? (
              <li className="now-more">+{count - warnings.items.length} more</li>
            ) : null}
          </ul>
        )}
      </div>
    </details>
  );
}
