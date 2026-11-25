import type { CheckResult } from '../mock/data';
import type { PillTone } from './Pill';
import { Pill } from './Pill';

const statusTone: Record<CheckResult['status'], PillTone> = {
  pass: 'good',
  warn: 'warn',
  fail: 'danger',
};

const statusMark: Record<CheckResult['status'], string> = {
  pass: 'OK',
  warn: '!',
  fail: 'X',
};

interface ChecksListProps {
  checks: CheckResult[];
  compact?: boolean;
}

export function ChecksList({ checks, compact = false }: ChecksListProps) {
  return (
    <ul className="checks">
      {checks.map((check) => (
        <li key={check.id} className="check" data-status={check.status}>
          <span className="check-mark" aria-hidden="true">
            {statusMark[check.status]}
          </span>
          <div className="check-main">
            <div className="check-title">
              <span>{check.label}</span>
              <Pill tone={statusTone[check.status]}>{check.status}</Pill>
            </div>
            <p className="check-message">{check.message}</p>
            {!compact && check.evidence.length > 0 ? (
              <ul className="check-evidence">
                {check.evidence.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            ) : null}
          </div>
        </li>
      ))}
    </ul>
  );
}
