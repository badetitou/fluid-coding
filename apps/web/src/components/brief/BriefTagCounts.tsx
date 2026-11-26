import type { BriefFacts } from '../../lib/brief';

interface BriefTagCountsProps {
  facts: BriefFacts;
}

export function BriefTagCounts({ facts }: BriefTagCountsProps) {
  return (
    <section className="brief-section brief-tags">
      <div className="brief-tag-row">
        <span>touched</span>
        <b>{facts.touchedTags.length}</b>
      </div>
      <div className="brief-tag-row">
        <span>proposed</span>
        <b className="violet">{facts.proposedTags.length}</b>
      </div>
      <div className="brief-tag-row">
        <span>orphaned</span>
        <b className="danger">{facts.orphanedTags.length}</b>
      </div>
    </section>
  );
}
