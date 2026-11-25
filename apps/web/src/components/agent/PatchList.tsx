import type { AgentTrustMode } from '@fluid-coding/contracts';
import type { ApplicablePatch } from '../../lib/patches';
import { Pill } from '../Pill';
import { PatchProposalCard } from './PatchProposalCard';

interface PatchListProps {
  patches: ApplicablePatch[];
  trust: AgentTrustMode;
  applied: string[];
  onApply(patch: ApplicablePatch): void;
}

export function PatchList({ patches, trust, applied, onApply }: PatchListProps) {
  return (
    <section className="dock-section" aria-label="Patch proposals">
      <div className="dock-section-head">
        <span className="dock-eyebrow">patches · review before write</span>
        <Pill tone="muted">{patches.length}</Pill>
      </div>
      {patches.length === 0 ? (
        <p className="panel-note">No patch proposal yet. Run an agent to get one.</p>
      ) : (
        <div className="patch-list">
          {patches.map((patch) => (
            <PatchProposalCard
              key={patch.id}
              patch={patch}
              trust={trust}
              applied={applied.includes(patch.id)}
              onApply={() => onApply(patch)}
            />
          ))}
        </div>
      )}
    </section>
  );
}
