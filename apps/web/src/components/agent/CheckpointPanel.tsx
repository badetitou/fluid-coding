import type { CheckpointSummary } from '@fluid-coding/contracts';
import { Pill } from '../Pill';

interface CheckpointPanelProps {
  checkpoints: CheckpointSummary[];
  onRestore(checkpoint: CheckpointSummary): void;
}

export function CheckpointPanel({ checkpoints, onRestore }: CheckpointPanelProps) {
  return (
    <section className="dock-section" aria-label="Checkpoints">
      <div className="dock-section-head">
        <span className="dock-eyebrow">checkpoints · reversible</span>
        <Pill tone="muted">{checkpoints.length}</Pill>
      </div>
      {checkpoints.length === 0 ? (
        <p className="panel-note">No checkout snapshot recorded yet.</p>
      ) : (
        <ul className="checkpoint-list">
          {checkpoints.map((checkpoint) => (
            <li key={checkpoint.id} className="checkpoint-row">
              <div className="checkpoint-main">
                <code>{checkpoint.id}</code>
                <span>{checkpoint.label}</span>
                <small>
                  {checkpoint.files.length} file(s) · {checkpoint.createdAt.slice(0, 16)}
                </small>
              </div>
              <button
                type="button"
                className="btn btn-small"
                onClick={() => onRestore(checkpoint)}
              >
                Restore
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
