import type { Finding, Shown } from './model';
import { STATE_WORDS, clean } from './model';

interface FindingReasonProps {
  id: string;
  finding: Finding;
  shown: Shown;
}

/** What stands behind the state: the definition, the reason a verification gave, the plugin's detail and certainty. */
export function FindingReason({ id, finding, shown }: FindingReasonProps) {
  return (
    <div className="fl-reason" id={id}>
      <p>
        <strong>{shown.state}.</strong> {STATE_WORDS[shown.state]}
      </p>
      {shown.reason ? <p>Verification: {clean(shown.reason)}</p> : <p className="pr-meta">Not verified in this session. Use Verify to run the check.</p>}
      {finding.detail ? <p>{clean(finding.detail)}</p> : null}
      <p className="pr-meta">
        Source {clean(finding.source)}, confidence {finding.confidence}
        {finding.approximate ? ', approximate' : ''}. Repeat key <code>{clean(finding.repeatKey)}</code>.
      </p>
    </div>
  );
}
