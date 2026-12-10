import { Button } from '@/components/ui/button';
import { useId, useState } from 'react';
import { Link } from 'react-router-dom';
import type { Verdict } from '@fluid-coding/contracts';
import { cn } from '@/lib/utils';
import { DISABLED, FOCUS, NOTE } from '../styles';
import { Pill } from '../../../components/Pill';
import { FeedbackButtons } from './FeedbackButtons';
import { FindingReason } from './FindingReason';
import { StateBadge } from './StateBadge';
import { clean, diffLink, messageOf, ruleTitle, verdictLabel, type Finding, type Shown } from './model';

const ANCHOR = 'font-mono text-sm text-primary [overflow-wrap:anywhere] hover:underline';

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
      className={cn(
        'flex min-w-0 flex-col gap-1.5 rounded-lg border border-l-[3px] bg-card px-3 py-2.5 transition-opacity motion-reduce:transition-none',
        FOCUS,
        shown.state === 'verified' && 'border-l-success',
        shown.state === 'grounded' && 'border-l-primary',
        shown.state === 'unverified' && 'border-l-warning border-l-dashed',
        dim && 'opacity-55',
      )}
      data-finding={finding.id}
      data-state={shown.state}
      data-dim={dim || undefined}
      tabIndex={0}
      aria-label={`${shown.state} finding: ${message.short}`}
    >
      <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
        <StateBadge state={shown.state} />
        {finding.approximate ? <Pill tone="warn">approximate</Pill> : null}
        <span className="font-mono text-sm text-muted-foreground [overflow-wrap:anywhere]" title={clean(ruleTitle(finding.rule, finding.ruleSummary))}>{clean(finding.rule)}</span>
        <Link className={cn(ANCHOR, 'sm:ml-auto sm:text-right', FOCUS)} to={diffLink(finding)} title="Open the diff at this line (key O)">
          {clean(finding.path)}:{finding.line}
          {finding.side === 'old' ? ' (old side)' : ''}
        </Link>
      </div>
      <p className="m-0 leading-normal text-foreground [overflow-wrap:anywhere] data-[more]:max-h-[14em] data-[more]:overflow-y-auto" data-more={more || undefined}>{more ? message.full : message.short}</p>
      {message.clipped ? (
        <Button type="button" variant="outline" size="xs" className="self-start" aria-expanded={more} onClick={() => setMore(!more)}>
          {more ? 'Show less' : 'Show more'}
        </Button>
      ) : null}
      {repeats.length > 0 ? (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <Button type="button" variant="outline" size="xs" aria-expanded={repeatsOpen} aria-controls={repeatsId} onClick={() => setRepeatsOpen(!repeatsOpen)}>
            x {repeats.length + 1} repeats
          </Button>
          {repeatsOpen ? (
            <ul id={repeatsId} className="m-0 flex list-none flex-col gap-0.5 p-0" aria-label="Other places with the same repeat key">
              {repeats.map((r) => (
                <li key={r.id}>
                  <Link className={ANCHOR} to={diffLink(r)}>{clean(r.path)}:{r.line}</Link>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
        <FeedbackButtons verdict={verdict} onVerdict={onVerdict} />
        <Button
          type="button"
          variant="outline" size="xs"
          aria-disabled={verify !== 'idle'}
          className={DISABLED}
          aria-keyshortcuts="V"
          title="Write and run a test for this finding (key V). Only from this computer."
          onClick={() => verify === 'idle' && onVerify()}
        >
          {verify === 'running' ? 'Verifying…' : shown.attempted ? 'Verify again' : 'Verify'}
          <kbd className="ml-1 rounded-sm border px-1 font-mono text-xs text-muted-foreground max-sm:hidden" aria-hidden="true">V</kbd>
        </Button>
        <Button type="button" variant="outline" size="xs" aria-expanded={open} aria-controls={reasonId} onClick={() => setOpen(!open)}>
          {open ? 'Hide why' : `Why ${shown.state}?`}
        </Button>
      </div>
      {verdict ? <p className={NOTE}>Marked: {verdictLabel(verdict).toLowerCase()}{repeats.length > 0 ? ' (all repeats)' : ''}</p> : null}
      {shown.error ? <p className="m-0 text-sm text-destructive [overflow-wrap:anywhere]" role="note">Test attempt failed: {shown.error}</p> : null}
      {open ? <FindingReason id={reasonId} finding={finding} shown={shown} /> : null}
    </li>
  );
}
