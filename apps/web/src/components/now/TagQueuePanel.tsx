import { Link } from 'react-router-dom';
import type { TagRow } from '../../mock/data';
import { formatPercent } from '../../lib/format';
import { Panel } from '../Panel';

interface TagQueuePanelProps {
  proposed: TagRow[];
  orphaned: TagRow[];
}

export function TagQueuePanel({ proposed, orphaned }: TagQueuePanelProps) {
  return (
    <Panel
      title="Tag queue"
      subtitle={`${proposed.length} proposals · ${orphaned.length} orphaned`}
      actions={
        <Link className="text-link" to="/tags">
          Review →
        </Link>
      }
    >
      <ul className="tag-queue">
        {proposed.map((tag) => (
          <li key={tag.id}>
            <span className="tag-queue-target">{tag.target}</span>
            <span className="tag-queue-meta">
              {formatPercent(tag.confidence ?? 0)}
              <span className="confidence-bar" aria-hidden="true">
                <i style={{ width: formatPercent(tag.confidence ?? 0) }} />
              </span>
            </span>
          </li>
        ))}
      </ul>
      <p className="panel-note">
        {orphaned.length} orphaned tags need a re-key. Proposals are local until accepted.
      </p>
    </Panel>
  );
}
