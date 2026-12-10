import type { BriefFacts } from '../../lib/brief';
import { Pill } from '../Pill';

interface BriefChecksProps {
  facts: BriefFacts;
  compact: boolean;
}

export function BriefChecks({ facts, compact }: BriefChecksProps) {
  const failing = facts.checks.filter((check) => check.status !== 'pass');
  return (
    <section className="grid min-w-0 gap-2 border-t border-line-soft pt-3">
      <h3 className="text-sm font-semibold">
        checks <span className="font-normal text-muted-foreground">{facts.checks.length}</span>
      </h3>
      <div className="flex flex-wrap items-center gap-2">
        <Pill tone="danger">{facts.checkCounts.fail} fail</Pill>
        <Pill tone="warn">{facts.checkCounts.warn} warn</Pill>
        <Pill tone="good">{facts.checkCounts.pass} pass</Pill>
      </div>
      {!compact ? (
        <ul className="grid list-disc gap-1 pl-3.5 text-sm text-muted-foreground">
          {failing.map((check) => (
            <li key={check.id} className="[overflow-wrap:anywhere]">
              <span>{check.label}</span>
              <p>{check.message}</p>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
