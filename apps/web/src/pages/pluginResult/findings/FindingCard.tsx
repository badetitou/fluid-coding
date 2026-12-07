import { useId, useState } from 'react';
import { Link } from 'react-router-dom';
import type { Verdict } from '@fluid-coding/contracts';
import { Pill } from '../../../components/Pill';
import { FeedbackButtons } from './FeedbackButtons';
import { FindingReason } from './FindingReason';
import { StateBadge } from './StateBadge';
import { clean, diffLink, messageOf, ruleTitle, verdictLabel, type Finding, type Shown } from './model';

interface FindingCardProps {
  finding: Finding;
  /** Other findings of the same rule and repeat key: one verdict covers them all. */
  repeats: Finding[];
  verdict: Verdict | null;
  shown: Shown;
  /** `running`: this one is being verified; `blocked`: another run is going. */
  verify: 'idle' | 'running' | 'blocked';
  onVerdict: (verdict: Verdict) => void;
  onVerify: () => void;
}

/** One finding: its rule, anchor (opens the diff there), message, state with its reason, verdict and Verify. */
export function FindingCard({ finding, repeats, verdict, shown, verify, onVerdict, onVerify }: FindingCardProps) {
  const [open, setOpen] = useState(false);
  const [more, setMore] = useState(false);
  const [repeatsOpen, setRepeatsOpen] = useState(false);
  const reasonId = useId();
  const repeatsId = useId();
  const dim = verdict === 'notUseful' || verdict === 'notAProblem';
  const message = messageOf(finding.label);
  return (
    <li
      className="fl-card"
      data-finding={finding.id}
      data-state={shown.state}
      data-dim={dim || undefined}
      tabIndex={0}
      aria-label={`${shown.state} finding: ${message.short}`}
    >
      <div className="fl-top">
        <StateBadge state={shown.state} />
        {finding.approximate ? <Pill tone="warn">approximate</Pill> : null}
        <span className="fl-rule" title={clean(ruleTitle(finding.rule, finding.ruleSummary))}>{clean(finding.rule)}</span>
        <Link className="fl-anchor" to={diffLink(finding)} title="Open the diff at this line (key O)">
          {clean(finding.path)}:{finding.line}
          {finding.side === 'old' ? ' (old side)' : ''}
        </Link>
      </div>
      <p className="fl-message" data-more={more || undefined}>{more ? message.full : message.short}</p>
      {message.clipped ? (
        <button type="button" className="btn btn-small fl-more" aria-expanded={more} onClick={() => setMore(!more)}>
          {more ? 'Show less' : 'Show more'}
        </button>
      ) : null}
      {repeats.length > 0 ? (
        <div className="fl-repeats">
          <button type="button" className="btn btn-small" aria-expanded={repeatsOpen} aria-controls={repeatsId} onClick={() => setRepeatsOpen(!repeatsOpen)}>
            x {repeats.length + 1} repeats
          </button>
          {repeatsOpen ? (
            <ul id={repeatsId} className="fl-repeat-list" aria-label="Other places with the same repeat key">
              {repeats.map((r) => (
                <li key={r.id}>
                  <Link className="fl-anchor" to={diffLink(r)}>{clean(r.path)}:{r.line}</Link>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}
      <div className="fl-actions">
        <FeedbackButtons verdict={verdict} onVerdict={onVerdict} />
        <button
          type="button"
          className="btn btn-small"
          aria-disabled={verify !== 'idle'}
          aria-keyshortcuts="V"
          title="Write and run a test for this finding (key V). Only from this computer."
          onClick={() => verify === 'idle' && onVerify()}
        >
          {verify === 'running' ? 'Verifying…' : shown.attempted ? 'Verify again' : 'Verify'}
          <kbd className="fl-key" aria-hidden="true">V</kbd>
        </button>
        <button type="button" className="btn btn-small fl-why" aria-expanded={open} aria-controls={reasonId} onClick={() => setOpen(!open)}>
          {open ? 'Hide why' : `Why ${shown.state}?`}
        </button>
      </div>
      {verdict ? <p className="pr-meta fl-marked">Marked: {verdictLabel(verdict).toLowerCase()}{repeats.length > 0 ? ' (all repeats)' : ''}</p> : null}
      {shown.error ? <p className="fl-error-line" role="note">Test attempt failed: {shown.error}</p> : null}
      {open ? <FindingReason id={reasonId} finding={finding} shown={shown} /> : null}
    </li>
  );
}
