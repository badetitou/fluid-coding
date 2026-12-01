import type { AgentTrustMode } from '@fluid-coding/contracts';
import { hunkRows, type ApplicablePatch } from '../../lib/patches';
import { Pill } from '../Pill';

interface PatchProposalCardProps {
  patch: ApplicablePatch;
  trust: AgentTrustMode;
  applied: boolean;
  onApply(): void;
}

export function PatchProposalCard({ patch, trust, applied, onApply }: PatchProposalCardProps) {
  const canApply = trust !== 'propose' && !applied;
  return (
    <article className="patch-card" data-applied={applied}>
      <header className="patch-head">
        <div>
          <code className="patch-id">{patch.id}</code>
          <p className="patch-summary">{patch.summary}</p>
        </div>
        {applied ? <Pill tone="good">applied</Pill> : <Pill tone="violet">proposed</Pill>}
      </header>
      {patch.files.map((file) => (
        <div key={file.path} className="patch-file">
          <code className="patch-path">{file.path}</code>
          <div className="patch-lines">
            {hunkRows(file).map((row) => (
              <div key={row.key} className={`patch-line is-${row.kind}`}>
                <span className="patch-num">{row.oldLine ?? row.newLine ?? ''}</span>
                <code>{row.text}</code>
              </div>
            ))}
          </div>
        </div>
      ))}
      <button
        type="button"
        className="btn btn-small patch-apply"
        disabled={!canApply}
        onClick={onApply}
        title={trust === 'propose' ? 'Switch the mode to Ask or auto to apply' : undefined}
      >
        Apply patch
      </button>
    </article>
  );
}
