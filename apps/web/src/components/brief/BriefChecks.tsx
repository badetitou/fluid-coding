import type { BriefFacts } from '../../lib/brief';
import { Pill } from '../Pill';

interface BriefChecksProps {
  facts: BriefFacts;
  compact: boolean;
}

export function BriefChecks({ facts, compact }: BriefChecksProps) {
  const failing = facts.checks.filter((check) => check.status !== 'pass');
  return (
    <section className="brief-section">
      <h3>
        checks <span>{facts.checks.length}</span>
      </h3>
      <div className="brief-checks">
        <Pill tone="danger">{facts.checkCounts.fail} fail</Pill>
        <Pill tone="warn">{facts.checkCounts.warn} warn</Pill>
        <Pill tone="good">{facts.checkCounts.pass} pass</Pill>
      </div>
      {!compact ? (
        <ul className="brief-failures">
          {failing.map((check) => (
            <li key={check.id}>
              <span>{check.label}</span>
              <p>{check.message}</p>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
