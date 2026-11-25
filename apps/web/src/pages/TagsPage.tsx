import { useMemo, useState } from 'react';
import { Link } from 'react-router-dom';
import { EmptyState } from '../components/EmptyState';
import { Metric } from '../components/Metric';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { TagTable } from '../components/TagTable';
import { TaxonomySummary } from '../components/TaxonomySummary';
import {
  buildTagViews,
  filterTags,
  tagCounts,
  taxonomySummary,
  type TagDecision,
  type TagFilter,
} from '../lib/tags';
import { useWorkspace } from '../app/WorkspaceDataProvider';

const filters: { id: TagFilter; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'accepted', label: 'Accepted' },
  { id: 'proposed', label: 'Proposed' },
  { id: 'orphaned', label: 'Orphaned' },
  { id: 'rejected', label: 'Rejected' },
];

export function TagsPage() {
  const { tags } = useWorkspace();
  const taxonomy = taxonomySummary(tags);
  const [filter, setFilter] = useState<TagFilter>('all');
  const [query, setQuery] = useState('');
  const [decisions, setDecisions] = useState<Record<string, TagDecision>>({});

  const views = useMemo(() => buildTagViews(tags, decisions), [tags, decisions]);
  const counts = useMemo(() => tagCounts(views), [views]);
  const rows = useMemo(() => filterTags(views, filter, query), [views, filter, query]);

  const decide = (id: string, decision: TagDecision) => {
    setDecisions((current) => ({ ...current, [id]: decision }));
  };
  const restore = (id: string) => {
    setDecisions((current) => {
      const next = { ...current };
      delete next[id];
      return next;
    });
  };
  const reset = () => {
    setFilter('all');
    setQuery('');
  };

  return (
    <div className="page">
      <PageHeader
        eyebrow=".fluid/tags · durable annotations"
        title="Tag queue"
        description="Tags are files in the repository, keyed by a provider-stable symbol key. Agent proposals are distinct and stay local until a human accepts them."
        actions={
          <div className="header-pills">
            <Pill tone="violet" dot>
              {counts.proposed} proposed
            </Pill>
            <Link className="btn btn-small" to="/agents">
              Propose via MCP
            </Link>
          </div>
        }
      />

      <div className="metric-strip">
        <Metric label="accepted" value={counts.accepted} detail="durable in .fluid/tags" tone="good" />
        <Metric label="proposed" value={counts.proposed} detail="agent or rule" tone="warn" />
        <Metric label="orphaned" value={counts.orphaned} detail="stable key lost" tone="danger" />
        <Metric label="local decisions" value={Object.keys(decisions).length} detail="this session only" />
      </div>

      <div className="tags-layout">
        <div className="tags-main">
          <Panel
            title="Tags"
            subtitle={`${rows.length} shown · ${counts.all} total`}
            flush
            actions={
              <input
                className="search-input"
                type="search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Filter target, file, note…"
                aria-label="Filter tags"
              />
            }
          >
            <div className="tag-toolbar" role="group" aria-label="Filter tags by status">
              {filters.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  className="filter-btn"
                  aria-pressed={filter === item.id}
                  onClick={() => setFilter(item.id)}
                >
                  {item.label}
                  <span>{counts[item.id]}</span>
                </button>
              ))}
            </div>
            {rows.length > 0 ? (
              <TagTable
                rows={rows}
                onAccept={(id) => decide(id, 'accepted')}
                onReject={(id) => decide(id, 'rejected')}
                onRestore={restore}
              />
            ) : (
              <EmptyState
                title="No tags match"
                detail="Try another status or a shorter query."
                action={
                  <button type="button" className="btn btn-small" onClick={reset}>
                    Clear filters
                  </button>
                }
              />
            )}
          </Panel>
        </div>

        <aside className="tags-side">
          <Panel title="Taxonomy" subtitle=".fluid/taxonomy.json" flush>
            <TaxonomySummary groups={taxonomy} />
          </Panel>
          <Panel title="Rules" subtitle="local decisions">
            <ul className="rule-list">
              <li>Accepting here is a local prototype decision; it is not written to disk.</li>
              <li>Agent proposals carry a confidence score and stay visually distinct.</li>
              <li>Orphaned tags need a re-key against the new graph before review.</li>
            </ul>
          </Panel>
        </aside>
      </div>
    </div>
  );
}
