import { repoCountLabel } from '../../lib/setupFolder';
import { Pill } from '../Pill';

interface FoundCardProps {
  name: string;
  repoCount: number;
  languages: readonly string[];
}

export function FoundCard({ name, repoCount, languages }: FoundCardProps) {
  return (
    <section className="panel setup-found" aria-label="Project found">
      <div className="panel-body">
        <div className="setup-found-head">
          <strong className="setup-found-name">{name}</strong>
          <Pill tone="good" dot mono={false}>Found</Pill>
        </div>
        <p className="panel-note setup-found-meta">
          {repoCountLabel(repoCount)}
          {languages.length ? ` · ${languages.join(', ')}` : ' · no language detected'}
        </p>
      </div>
    </section>
  );
}
